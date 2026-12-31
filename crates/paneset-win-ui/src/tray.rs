use std::cell::RefCell;
use std::collections::VecDeque;
use std::mem::size_of;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use paneset_protocol::{Command, DisplayId, StagePhase, StageStatus, WindowId};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, GetSystemMetricsForDpi,
    SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, FindWindowW, GWLP_USERDATA, GetCursorPos, GetForegroundWindow,
    GetMessageW, GetWindowLongPtrW, HICON, MF_SEPARATOR, MF_STRING, MSG, PostMessageW,
    PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SM_CXSMICON, SetForegroundWindow,
    SetWindowLongPtrW, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD,
    TrackPopupMenuEx, TranslateMessage, WM_COMMAND, WM_HOTKEY, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP,
    WM_SETTINGCHANGE, WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::w;

use crate::d2d::{
    GraphicsContext, create_tray_icon, query_system_theme, query_taskbar_light_theme,
};
use crate::daemon_host::{
    DEFAULT_SINGLE_INSTANCE_MUTEX, DaemonHost, DaemonHostError, SingleInstanceGuard,
};
use crate::drag_monitor::{
    DragDropRequest, DragMonitor, DragOutcome, TIMER_DRAG_TICK, WM_APP_DRAG_END, WM_APP_DRAG_START,
};
use crate::hotkeys::HotkeyManager;
use crate::hud_overview::{HudAction, OverviewHud, WM_APP_HUD_ACTION};
use crate::ipc_client::IpcError;
use crate::layout_box::drag_zone_label;
use crate::live_group_chrome::{
    LiveGroupAction, LiveGroupChrome, TIMER_LIVEGROUP_LIVENESS, TIMER_LIVEGROUP_PULSE,
    WM_APP_LIVEGROUP_ACTION, WM_APP_LIVEGROUP_SYNC,
};
use crate::settings::{AppSettings, HotkeySlot, default_settings_path, startup};
use crate::settings_window::{SettingsWindow, WM_APP_SETTINGS_CHANGED};
use crate::state::{HudNotice, NoticeSeverity, Surface1State, TrayPopoverState, WindowScope};
use crate::sync_scroll::{
    SyncScrollHook, TIMER_SYNC_SCROLL_FLUSH, WM_APP_SYNC_SCROLL, unpack_wheel_event,
};
use crate::theme::ThemeMode;
use crate::tray_popover::{PopoverCommand, TrayPopover, WM_APP_POPOVER_ACTION, rect_center};
use crate::undo_toast::{UndoToast, WM_APP_TOAST_UNDO};

#[cfg(feature = "panels-preview")]
pub const HOST_WINDOW_CLASS: windows::core::PCWSTR = w!("PaneSetPanelsPreviewHost");
#[cfg(not(feature = "panels-preview"))]
pub const HOST_WINDOW_CLASS: windows::core::PCWSTR = w!("PaneSetAppHostWindow");
const WM_TRAY_CALLBACK: u32 = 0x8000 + 0x50;
pub const WM_APP_SUMMON_HUD: u32 = 0x8000 + 0x51;
pub const WM_APP_QUIT: u32 = 0x8000 + 0x52;
pub const WM_APP_SHOW_POPOVER: u32 = 0x8000 + 0x53;
pub const WM_APP_OPEN_SETTINGS: u32 = 0x8000 + 0x54;

const TRAY_ICON_ID: u32 = 1;

const MENU_SELECT_SCREEN: usize = 1006;
const MENU_OPEN_HUD: usize = 1001;
const MENU_MRU_2: usize = 1002;
const MENU_SCREEN_ALL: usize = 1003;
const MENU_UNDO: usize = 1004;
const MENU_SETTINGS: usize = 1005;
const MENU_QUIT: usize = 1009;

fn append_shortcuts(
    menu: windows::Win32::UI::WindowsAndMessaging::HMENU,
    config: &crate::settings::HotkeyConfig,
    conflicts: &[crate::state::HotkeyConflict],
) {
    for (id, title, slot) in [
        (MENU_OPEN_HUD, "打开窗口总览", HotkeySlot::ToggleHud),
        (MENU_SELECT_SCREEN, "本屏选窗", HotkeySlot::SelectScreen),
        (MENU_MRU_2, "最近两窗并排", HotkeySlot::ArrangeMru2),
        (MENU_SCREEN_ALL, "排布当前屏幕", HotkeySlot::ArrangeScreen),
        (MENU_UNDO, "撤销上次排布", HotkeySlot::Undo),
    ] {
        let shortcut = crate::hotkeys::shortcut_label(config, conflicts, slot);
        let text = windows::core::HSTRING::from(format!("{title}\t{shortcut}"));
        unsafe {
            let _ = AppendMenuW(menu, MF_STRING, id, &text);
        }
    }
}

pub struct AppOptions {
    pub socket_path: Option<PathBuf>,
    pub state_dir: Option<PathBuf>,
    pub mutex_name: Option<String>,
    pub settings_path: Option<PathBuf>,
}

impl Default for AppOptions {
    fn default() -> Self {
        Self {
            socket_path: std::env::var_os("PANESET_IPC_SOCKET")
                .map(PathBuf::from)
                .or_else(|| {
                    cfg!(feature = "paper-preview").then(|| {
                        PathBuf::from(if cfg!(feature = "panels-preview") {
                            r"\\.\pipe\paneset-panels-preview-v1"
                        } else {
                            r"\\.\pipe\paneset-paper-preview-v1"
                        })
                    })
                }),
            state_dir: std::env::var_os("PANESET_STATE_DIR")
                .map(PathBuf::from)
                .or_else(|| {
                    cfg!(feature = "paper-preview")
                        .then(|| crate::settings::preview_directory().join("v2"))
                }),
            mutex_name: std::env::var("PANESET_SINGLE_INSTANCE_MUTEX").ok(),
            settings_path: None,
        }
    }
}

#[cfg(feature = "panels-preview")]
mod preview;

pub fn run_app(options: AppOptions) -> Result<(), String> {
    #[cfg(feature = "panels-preview")]
    let show_on_launch = preview::show_on_launch(&options);
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let mutex_name = options
        .mutex_name
        .as_deref()
        .unwrap_or(DEFAULT_SINGLE_INSTANCE_MUTEX);
    let _single_instance = match SingleInstanceGuard::acquire(mutex_name) {
        Ok(guard) => guard,
        Err(DaemonHostError::AlreadyRunning) => {
            if cfg!(all(
                feature = "paper-preview",
                not(feature = "panels-preview")
            )) {
                use windows::Win32::UI::WindowsAndMessaging::{
                    MB_ICONINFORMATION, MB_OK, MessageBoxW,
                };
                unsafe {
                    MessageBoxW(
                        None,
                        w!(
                            "PaneSet 正在运行。要试用完整预览版，请先从托盘退出当前客户端。也可以直接打开示例预览。"
                        ),
                        w!("PaneSet · 独立预览版"),
                        MB_OK | MB_ICONINFORMATION,
                    );
                }
                return Ok(());
            }
            if let Ok(existing) = unsafe { FindWindowW(HOST_WINDOW_CLASS, None) }
                && !existing.0.is_null()
            {
                unsafe {
                    #[cfg(feature = "panels-preview")]
                    {
                        use windows::Win32::UI::WindowsAndMessaging::{
                            AllowSetForegroundWindow, GetWindowThreadProcessId,
                        };
                        let mut pid = 0;
                        GetWindowThreadProcessId(existing, Some(&mut pid));
                        if pid != 0 {
                            let _ = AllowSetForegroundWindow(pid);
                        }
                    }
                    let _ = PostMessageW(Some(existing), WM_APP_SUMMON_HUD, WPARAM(0), LPARAM(0));
                }
            }
            return Ok(());
        }
        Err(err) => return Err(err.to_string()),
    };

    #[cfg(feature = "panels-preview")]
    let explicit =
        options.settings_path.is_some() || std::env::var_os("PANESET_SETTINGS_PATH").is_some();
    let settings_path = options.settings_path.unwrap_or_else(default_settings_path);
    #[cfg(feature = "panels-preview")]
    let source = crate::settings::preview_settings_source(&settings_path, explicit);
    #[cfg(not(feature = "panels-preview"))]
    let source = &settings_path;
    let (mut settings, settings_warn) = AppSettings::load_or_default(source.as_path());
    if let Some(msg) = &settings_warn {
        tracing::warn!("{msg}");
    }
    settings.launch_at_startup =
        !cfg!(feature = "paper-preview") && startup::is_enabled(startup::DEFAULT_RUN_VALUE);

    let daemon = DaemonHost::connect_or_spawn(options.socket_path, options.state_dir)
        .map_err(|e| e.to_string())?;
    let graphics =
        Rc::new(GraphicsContext::new().map_err(|e| format!("Direct2D init failed: {e}"))?);

    let hinstance = unsafe { GetModuleHandleW(None).map_err(|e| e.to_string())? };
    let wc = WNDCLASSW {
        lpfnWndProc: Some(host_wnd_proc),
        hInstance: hinstance.into(),
        lpszClassName: HOST_WINDOW_CLASS,
        ..Default::default()
    };
    unsafe {
        let _ = RegisterClassW(&wc);
    }

    // Top-level invisible popup (NOT HWND_MESSAGE) so broadcast messages like TaskbarCreated
    // and WM_SETTINGCHANGE are delivered by Explorer.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            HOST_WINDOW_CLASS,
            w!("PaneSet Host"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinstance.into()),
            None,
        )
        .map_err(|e| e.to_string())?
    };

    let taskbar_created_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    let theme = settings.resolved_theme(query_system_theme());
    let tray_icon = build_tray_icon();
    let tray_added = register_tray_icon(hwnd, tray_icon, NIM_ADD);
    #[cfg(not(feature = "panels-preview"))]
    let hotkeys = HotkeyManager::register_from_config(hwnd, &settings.hotkeys);
    #[cfg(feature = "panels-preview")]
    let (hotkeys, first_notice) = preview::initial_keys(hwnd, &mut settings, !source.exists());
    let hud_actions = Rc::new(RefCell::new(VecDeque::new()));
    graphics.set_transparency(settings.transparency);
    let hud = OverviewHud::create(hwnd, Rc::clone(&graphics), Rc::clone(&hud_actions), theme)
        .map_err(|e| format!("OverviewHud init failed: {e}"))?;
    let popover = TrayPopover::create(hwnd, Rc::clone(&graphics), theme)
        .map_err(|e| format!("TrayPopover init failed: {e}"))?;
    let settings_window =
        SettingsWindow::create(hwnd, Rc::clone(&graphics), theme, settings.clone())
            .map_err(|e| format!("SettingsWindow init failed: {e}"))?;
    let drag_monitor = DragMonitor::create(
        hwnd,
        Rc::clone(&graphics),
        theme,
        settings.drag_enabled,
        settings.drag_modifier,
        settings.gap_px,
    )
    .map_err(|e| format!("DragMonitor init failed: {e}"))?;
    let undo_toast = UndoToast::create(hwnd, Rc::clone(&graphics), theme)
        .map_err(|e| format!("UndoToast init failed: {e}"))?;
    let live_group_actions = Rc::new(RefCell::new(VecDeque::new()));
    let live_group_chrome = LiveGroupChrome::create(
        hwnd,
        Rc::clone(&graphics),
        Rc::clone(&live_group_actions),
        theme,
    )
    .map_err(|e| format!("LiveGroupChrome init failed: {e}"))?;
    let sync_scroll = SyncScrollHook::new(hwnd);
    if let Err(err) = hud.warm_up() {
        tracing::debug!("HUD warm-up skipped: {err}");
    }
    graphics.trim();

    tracing::info!(
        "paneset-app started (spawned_daemon={}, hotkeys_registered={}, conflicts={})",
        daemon.spawned_by_us(),
        hotkeys.registered_count(),
        hotkeys.conflicts().len()
    );

    let app_state = Box::new(RefCell::new(HostApp {
        graphics,
        hwnd,
        taskbar_created_msg,
        daemon,
        hotkeys,
        hud,
        hud_actions,
        popover,
        settings_window,
        drag_monitor,
        undo_toast,
        live_group_chrome,
        live_group_actions,
        sync_scroll,
        settings,
        settings_path,
        tray_icon,
        tray_added,
        theme,
        #[cfg(feature = "panels-preview")]
        first_notice: settings_warn
            .as_ref()
            .map(|text| HudNotice {
                severity: NoticeSeverity::Warning,
                text: text.clone(),
            })
            .or(first_notice),
        last_notice: settings_warn.map(|text| HudNotice {
            severity: NoticeSeverity::Warning,
            text,
        }),
        output: None,
    }));
    let state_ptr = (&*app_state as *const RefCell<HostApp>) as isize;
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr);
    }

    #[cfg(feature = "panels-preview")]
    if show_on_launch {
        app_state.borrow_mut().summon_hud(WindowScope::TargetScreen);
    } else {
        let _ = app_state.borrow_mut().route_stage();
    }
    #[cfg(not(feature = "panels-preview"))]
    let _ = app_state.borrow_mut().route_stage();
    paneset_platform::windows::release_startup_memory();
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    {
        let mut host = app_state.borrow_mut();
        host.cleanup();
    }
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let _ = DestroyWindow(hwnd);
    }
    Ok(())
}

struct HostApp {
    graphics: Rc<GraphicsContext>,
    hwnd: HWND,
    taskbar_created_msg: u32,
    daemon: DaemonHost,
    hotkeys: HotkeyManager,
    hud: OverviewHud,
    hud_actions: Rc<RefCell<VecDeque<HudAction>>>,
    popover: TrayPopover,
    settings_window: SettingsWindow,
    drag_monitor: DragMonitor,
    undo_toast: UndoToast,
    live_group_chrome: LiveGroupChrome,
    live_group_actions: Rc<RefCell<VecDeque<LiveGroupAction>>>,
    sync_scroll: SyncScrollHook,
    settings: AppSettings,
    settings_path: PathBuf,
    tray_icon: HICON,
    tray_added: bool,
    theme: ThemeMode,
    #[cfg(feature = "panels-preview")]
    first_notice: Option<HudNotice>,
    last_notice: Option<HudNotice>,
    output: Option<crate::stage_output::Output>,
}

impl HostApp {
    fn call_daemon<T, F>(&mut self, mut op: F) -> Result<T, IpcError>
    where
        F: FnMut(&crate::ipc_client::IpcClient) -> Result<T, IpcError>,
    {
        match op(self.daemon.client()) {
            Ok(val) => Ok(val),
            Err(IpcError::Transport(_)) => {
                if let Err(err) = self.daemon.ensure_running() {
                    return Err(IpcError::Protocol(err.to_string()));
                }
                op(self.daemon.client())
            }
            Err(err) => Err(err),
        }
    }

    fn build_popover_state(&mut self) -> TrayPopoverState {
        let status = self.call_daemon(|c| c.status()).ok();
        let snapshots = self.call_daemon(|c| c.list_snapshots()).unwrap_or_default();
        TrayPopoverState {
            status,
            snapshots,
            hotkeys: self.settings.hotkeys.clone(),
            hotkey_conflicts: self.hotkeys.conflicts().to_vec(),
            last_notice: self.last_notice.clone(),
            hovered: None,
            spawned_daemon: self.daemon.spawned_by_us(),
        }
    }

    fn toggle_hud(&mut self, scope: WindowScope) {
        if self.hud.is_visible() {
            if !self.hud.switch_scope(scope) {
                self.hud.hide();
            }
            return;
        }
        self.summon_hud(scope);
    }

    fn show_or_focus_hud(&mut self) {
        if self.hud.is_visible() {
            self.hud.focus();
            return;
        }
        self.summon_hud(if cfg!(feature = "panels-preview") {
            WindowScope::TargetScreen
        } else {
            WindowScope::AllScreens
        });
    }

    fn stage_status(&mut self) -> Result<StageStatus, IpcError> {
        self.call_daemon(|client| crate::stage::request(client, Command::StageStatus))
    }

    fn route_stage(&mut self) -> ControlFlow<(), Option<StageStatus>> {
        if !crate::daemon_host::stage_enabled() {
            return ControlFlow::Continue(None);
        }
        match self.stage_status() {
            Ok(status) if status.phase == StagePhase::Idle => ControlFlow::Continue(Some(status)),
            Ok(status) => {
                self.show_stage(status, None);
                ControlFlow::Break(())
            }
            Err(error) => {
                tracing::warn!("无法确认演示状态，暂停打开普通面板: {error}");
                if self.hud.stage_controls() {
                    self.hud.update_stage(
                        None,
                        Some(HudNotice {
                            severity: NoticeSeverity::Warning,
                            text: "无法确认演示状态，请暂停共享".into(),
                        }),
                    );
                }
                ControlFlow::Break(())
            }
        }
    }

    fn show_stage(&mut self, status: StageStatus, notice: Option<HudNotice>) {
        if self.settings_window.is_visible() {
            self.settings_window.hide();
        }
        if self.hud.stage_controls() {
            self.hud.update_stage(Some(status), notice);
            self.hud.focus();
            return;
        }
        self.hud.hide();
        self.popover.hide();
        self.undo_toast.hide();
        let _ = self.drag_monitor.on_move_size_end(HWND::default());
        let started = Instant::now();
        let displays = self.daemon.client().list_displays().unwrap_or_default();
        let mut state = Surface1State::new(
            displays,
            vec![],
            None,
            cursor_display_id(),
            vec![],
            self.settings.default_layout,
        );
        state.stage_output_active = self.output.is_some();
        #[cfg(feature = "panels-preview")]
        {
            state.stage_output_paused = self.output.as_ref().is_some_and(|o| o.paused());
        }
        state.stage = Some(status);
        state.notice = notice;
        self.hud.show(state, started);
    }

    fn output_notice(&self, error: Option<&str>) {
        if self.hud.stage_controls() {
            self.hud.set_output_active(
                self.output.is_some(),
                #[cfg(feature = "panels-preview")]
                self.output.as_ref().is_some_and(|o| o.paused()),
                error.map(|text| HudNotice {
                    severity: NoticeSeverity::Warning,
                    text: text.into(),
                }),
            );
        }
    }

    fn toggle_output(&mut self) {
        if self.output.take().is_some() {
            self.output_notice(None);
            return;
        }
        let Ok(status) = self.stage_status() else {
            self.output_notice(Some("无法确认放行列表"));
            return;
        };
        match crate::stage_output::Output::new(self.hwnd, &status) {
            Ok(output) => {
                self.output = Some(output);
                self.output_notice(None);
            }
            Err(e) => {
                tracing::warn!("输出创建失败 {e:?}");
                self.output_notice(Some("无法创建演示输出，请勿共享桌面"));
            }
        }
    }

    #[cfg(feature = "panels-preview")]
    fn pause_output(&mut self) {
        let Some(mut output) = self.output.take() else {
            self.output_notice(None);
            return;
        };
        if output.paused()
            && !self
                .stage_status()
                .is_ok_and(|status| output.sync(&status).is_ok())
        {
            self.output_notice(Some("放行列表已变化，演示输出已关闭"));
            return;
        }
        if output.set_paused(!output.paused()).is_err() {
            self.output_notice(Some("无法切换暂停状态，演示输出已关闭"));
            return;
        }
        self.output = Some(output);
        self.output_notice(None);
    }

    fn render_output(&mut self) {
        let Some(mut output) = self.output.take() else {
            return;
        };
        if !output.visible() {
            self.output_notice(None);
            return;
        }
        if output.checked.elapsed() >= std::time::Duration::from_millis(250)
            && !self.stage_status().is_ok_and(|s| output.sync(&s).is_ok())
        {
            self.output_notice(Some("演示输出已停止，请检查放行列表"));
            return;
        }
        if let Err(e) = output.draw() {
            tracing::warn!("演示输出停止 {e:?}");
            self.output_notice(Some("捕获失败，演示输出已关闭"));
            return;
        }
        self.output = Some(output);
    }

    fn handle_stage(&mut self, command: Command) {
        if command == Command::StageExit && self.output.take().is_some() {
            self.output_notice(None);
        }
        let refresh = command == Command::StageStatus;
        if refresh && !self.hud.stage_controls() {
            return;
        }
        let result = if refresh {
            self.stage_status()
        } else {
            crate::stage::request(self.daemon.client(), command)
        };
        match result {
            Ok(status) if status.phase == StagePhase::Idle => self.hud.hide(),
            Ok(status) if refresh => self.hud.refresh_stage(status),
            Ok(status) if self.hud.stage_controls() => self.hud.update_stage(Some(status), None),
            Ok(status) => self.show_stage(status, None),
            Err(err) => {
                let notice = Some(HudNotice {
                    severity: if refresh {
                        NoticeSeverity::Warning
                    } else {
                        NoticeSeverity::Error
                    },
                    text: err.to_string(),
                });
                if !refresh && let Ok(status) = self.stage_status() {
                    if status.phase != StagePhase::Idle {
                        self.show_stage(status, notice);
                        return;
                    }
                    if self.hud.stage_controls() {
                        self.hud.hide();
                        return;
                    }
                }
                self.hud.update_stage(None, notice);
            }
        }
    }

    fn summon_hud(&mut self, scope: WindowScope) {
        let started = Instant::now();
        self.popover.hide();

        let ControlFlow::Continue(stage) = self.route_stage() else {
            return;
        };
        let fg_hwnd = unsafe { GetForegroundWindow() };
        let lg_hwnds = self.live_group_chrome.owned_hwnds();
        let fg_id = (!fg_hwnd.0.is_null()
            && fg_hwnd != self.hwnd
            && fg_hwnd != self.hud.hwnd()
            && fg_hwnd != self.popover.hwnd()
            && fg_hwnd != self.settings_window.hwnd()
            && fg_hwnd != self.drag_monitor.overlay().hwnd()
            && fg_hwnd != self.undo_toast.hwnd()
            && !lg_hwnds.contains(&fg_hwnd))
        .then_some(WindowId(fg_hwnd.0 as usize as u64));

        let fallback_display = cursor_display_id();
        let paneset_protocol::Overview {
            displays,
            windows,
            snapshots,
        } = match self.call_daemon(|c| c.overview()) {
            Ok(view) => view,
            Err(err) => {
                self.last_notice = Some(HudNotice {
                    severity: NoticeSeverity::Error,
                    text: err.to_string(),
                });
                let anchor = tray_icon_anchor(self.hwnd);
                let state = self.build_popover_state();
                self.popover.show(state, anchor);
                return;
            }
        };

        let mut state = Surface1State::new(
            displays,
            windows,
            fg_id,
            fallback_display,
            snapshots,
            self.settings.default_layout,
        );
        state.set_scope(scope);
        #[cfg(feature = "panels-preview")]
        {
            state.group = self.live_group_chrome.active_group();
            state.notice = self.first_notice.take();
        }
        state.stage = stage;
        state.gap_px = self.settings.gap_px;
        state.create_live_group = self.settings.default_live_group;
        state.undo_shortcut = self.undo_shortcut();
        self.hud.show(state, started);
    }

    fn open_settings(&mut self) {
        if self.route_stage().is_break() {
            return;
        }
        self.hud.hide();
        self.popover.hide();
        self.settings.launch_at_startup =
            !cfg!(feature = "paper-preview") && startup::is_enabled(startup::DEFAULT_RUN_VALUE);
        let status = self.call_daemon(|c| c.status()).ok();
        self.settings_window.show(
            self.settings.clone(),
            self.hotkeys.conflicts().to_vec(),
            status,
        );
    }

    fn apply_settings_from_window(&mut self) {
        let prev = self.settings.clone();
        let mut next = self.settings_window.current_settings();
        let mut feedback = next.sanitize();

        if cfg!(feature = "paper-preview") {
            next.launch_at_startup = false;
        }
        if !cfg!(feature = "paper-preview")
            && next.launch_at_startup != prev.launch_at_startup
            && let Ok(exe) = std::env::current_exe()
        {
            match startup::set_enabled(startup::DEFAULT_RUN_VALUE, &exe, next.launch_at_startup) {
                Ok(()) => {
                    feedback = Some(if next.launch_at_startup {
                        "已开启开机自动启动".into()
                    } else {
                        "已关闭开机自动启动".into()
                    });
                }
                Err(err) => {
                    next.launch_at_startup = prev.launch_at_startup;
                    feedback = Some(err);
                }
            }
        }

        if next.hotkeys != prev.hotkeys {
            self.hotkeys.rebind(&next.hotkeys);
        }

        self.drag_monitor
            .update_config(next.drag_enabled, next.drag_modifier, next.gap_px);

        let resolved_theme = next.resolved_theme(query_system_theme());
        if resolved_theme != self.theme || next.transparency != prev.transparency {
            self.graphics.set_transparency(next.transparency);
            self.refresh_appearance(resolved_theme);
        }

        if let Err(err) = next.save_atomic(&self.settings_path) {
            feedback = Some(format!("保存配置失败: {err}"));
        }

        self.settings = next;
        let status = self.call_daemon(|c| c.status()).ok();
        self.settings_window.sync_runtime_status(
            self.settings.clone(),
            self.hotkeys.conflicts().to_vec(),
            status,
            feedback,
        );
    }

    fn toggle_popover(&mut self) {
        if self.route_stage().is_break() {
            return;
        }
        if self.popover.is_visible() {
            self.popover.hide();
            return;
        }
        self.hud.hide();
        let anchor = tray_icon_anchor(self.hwnd);
        let state = self.build_popover_state();
        self.popover.show(state, anchor);
    }

    fn refresh_popover(&mut self) {
        if self.route_stage().is_break() {
            return;
        }
        let anchor = tray_icon_anchor(self.hwnd);
        let state = self.build_popover_state();
        self.popover.show(state, anchor);
    }

    fn sync_scroll_with_group(&mut self, group: Option<&paneset_protocol::LiveGroupInfo>) {
        if let Some(g) = group.filter(|g| g.sync_scroll && g.sync_scroll_eligible) {
            let wins = self
                .call_daemon(|c| c.list_windows(None, false))
                .unwrap_or_default();
            self.sync_scroll.sync(Some(g), &wins);
        } else {
            self.sync_scroll.deactivate();
        }
    }

    fn sync_live_group_from_daemon(&mut self) {
        match self.call_daemon(|c| c.live_group_get()) {
            Ok(group) => {
                self.sync_scroll_with_group(group.as_ref());
                self.live_group_chrome.sync(group);
                self.live_group_chrome.anchor_above_leader();
            }
            Err(_) => {
                self.sync_scroll.deactivate();
                self.live_group_chrome.hide();
            }
        }
    }

    fn drain_live_group_actions(&mut self) {
        let raw_actions: Vec<LiveGroupAction> =
            self.live_group_actions.borrow_mut().drain(..).collect();
        let mut actions: Vec<LiveGroupAction> = Vec::with_capacity(raw_actions.len());
        for act in raw_actions {
            if let LiveGroupAction::Resize {
                seam_index,
                ratio_bps,
                commit: false,
            } = act
                && let Some(LiveGroupAction::Resize {
                    seam_index: prev_seam,
                    ratio_bps: prev_bps,
                    commit: false,
                }) = actions.last_mut()
                && *prev_seam == seam_index
            {
                *prev_bps = ratio_bps;
                continue;
            }
            actions.push(act);
        }

        for action in actions {
            match action {
                LiveGroupAction::Resize {
                    seam_index,
                    ratio_bps,
                    commit,
                } => match self.call_daemon(|c| c.live_group_resize(seam_index, ratio_bps, commit))
                {
                    Ok((_, group)) => {
                        if !commit && let Some(info) = group {
                            self.live_group_chrome.sync_fast_resize(info);
                        } else {
                            self.live_group_chrome.sync(group);
                        }
                    }
                    Err(err) => {
                        self.last_notice = Some(HudNotice {
                            severity: NoticeSeverity::Warning,
                            text: err.to_string(),
                        });
                        self.sync_live_group_from_daemon();
                    }
                },
                LiveGroupAction::Swap => match self.call_daemon(|c| c.live_group_swap()) {
                    Ok((op, group)) => {
                        self.last_notice = Some(HudNotice {
                            severity: if op.all_succeeded() {
                                NoticeSeverity::Info
                            } else {
                                NoticeSeverity::Warning
                            },
                            text: op.notice,
                        });
                        self.sync_scroll_with_group(group.as_ref());
                        self.live_group_chrome.sync(group);
                    }
                    Err(err) => {
                        self.last_notice = Some(HudNotice {
                            severity: NoticeSeverity::Error,
                            text: err.to_string(),
                        });
                        self.sync_live_group_from_daemon();
                    }
                },
                LiveGroupAction::Dissolve { restore } => {
                    match self.call_daemon(|c| c.live_group_dissolve(restore)) {
                        Ok((op, group)) => {
                            self.last_notice = Some(HudNotice {
                                severity: if op.all_succeeded() || op.outcomes.is_empty() {
                                    NoticeSeverity::Info
                                } else {
                                    NoticeSeverity::Warning
                                },
                                text: op.notice,
                            });
                            self.sync_scroll.deactivate();
                            self.live_group_chrome.sync(group);
                        }
                        Err(err) => {
                            self.last_notice = Some(HudNotice {
                                severity: NoticeSeverity::Error,
                                text: err.to_string(),
                            });
                            self.sync_scroll.deactivate();
                            self.live_group_chrome.hide();
                        }
                    }
                }
                LiveGroupAction::ToggleSyncScroll => {
                    let current = self
                        .live_group_chrome
                        .active_group()
                        .map(|g| g.sync_scroll)
                        .unwrap_or(false);
                    match self.call_daemon(|c| c.live_group_sync_scroll(!current)) {
                        Ok(group) => {
                            self.sync_scroll_with_group(group.as_ref());
                            self.live_group_chrome.sync(group);
                        }
                        Err(err) => {
                            self.last_notice = Some(HudNotice {
                                severity: NoticeSeverity::Warning,
                                text: err.to_string(),
                            });
                        }
                    }
                }
            }
        }
    }

    fn drain_hud_actions(&mut self) {
        let actions: Vec<HudAction> = self.hud_actions.borrow_mut().drain(..).collect();
        for action in actions {
            match action {
                HudAction::Stage(command) => self.handle_stage(command),
                HudAction::ToggleOutput => self.toggle_output(),
                #[cfg(feature = "panels-preview")]
                HudAction::ToggleOutputPause => self.pause_output(),
                #[cfg(feature = "panels-preview")]
                HudAction::Replace {
                    target,
                    work_area,
                    dpi,
                } => self.replace_member(target, None, work_area, dpi),
                HudAction::CommitArrange {
                    window_ids,
                    display_id,
                    kind,
                    gap,
                    create_live_group,
                } => {
                    if create_live_group {
                        match self.call_daemon(|c| {
                            c.live_group_create(window_ids.clone(), Some(display_id), kind, gap)
                        }) {
                            Ok((op, group)) => {
                                self.last_notice = Some(HudNotice {
                                    severity: if op.all_succeeded() {
                                        NoticeSeverity::Info
                                    } else {
                                        NoticeSeverity::Warning
                                    },
                                    text: op.notice,
                                });
                                self.sync_scroll_with_group(group.as_ref());
                                self.live_group_chrome.sync(group);
                            }
                            Err(err) => {
                                self.last_notice = Some(HudNotice {
                                    severity: NoticeSeverity::Error,
                                    text: err.to_string(),
                                });
                            }
                        }
                    } else {
                        match self.call_daemon(|c| {
                            c.arrange(window_ids.clone(), Some(display_id), kind, gap)
                        }) {
                            Ok(op) => {
                                self.last_notice = Some(HudNotice {
                                    severity: if op.all_succeeded() {
                                        NoticeSeverity::Info
                                    } else {
                                        NoticeSeverity::Warning
                                    },
                                    text: op.notice,
                                });
                            }
                            Err(err) => {
                                self.last_notice = Some(HudNotice {
                                    severity: NoticeSeverity::Error,
                                    text: err.to_string(),
                                });
                            }
                        }
                    }
                    #[cfg(feature = "panels-preview")]
                    self.result_toast(Some(display_id), true);
                }
                HudAction::QuickMru {
                    count,
                    display_id,
                    kind,
                    create_live_group,
                } => {
                    if create_live_group {
                        let windows = self
                            .call_daemon(|c| c.list_windows(display_id, false))
                            .unwrap_or_default();
                        let ids: Vec<WindowId> = windows
                            .into_iter()
                            .filter(|w| !w.elevated)
                            .take(count)
                            .map(|w| w.identity.id)
                            .collect();
                        if ids.len() >= 2 {
                            let gap_px = self.settings.gap_px;
                            match self.call_daemon(|c| {
                                c.live_group_create(ids.clone(), display_id, kind, Some(gap_px))
                            }) {
                                Ok((op, group)) => {
                                    self.last_notice = Some(HudNotice {
                                        severity: if op.all_succeeded() {
                                            NoticeSeverity::Info
                                        } else {
                                            NoticeSeverity::Warning
                                        },
                                        text: op.notice,
                                    });
                                    self.sync_scroll_with_group(group.as_ref());
                                    self.live_group_chrome.sync(group);
                                }
                                Err(err) => {
                                    self.last_notice = Some(HudNotice {
                                        severity: NoticeSeverity::Error,
                                        text: err.to_string(),
                                    });
                                }
                            }
                        }
                    } else {
                        let gap = Some(self.settings.gap_px);
                        match self.call_daemon(|c| c.arrange_mru(count, display_id, kind, gap)) {
                            Ok(op) => {
                                self.last_notice = Some(HudNotice {
                                    severity: if op.all_succeeded() {
                                        NoticeSeverity::Info
                                    } else {
                                        NoticeSeverity::Warning
                                    },
                                    text: op.notice,
                                });
                            }
                            Err(err) => {
                                self.last_notice = Some(HudNotice {
                                    severity: NoticeSeverity::Error,
                                    text: err.to_string(),
                                });
                            }
                        }
                    }
                    #[cfg(feature = "panels-preview")]
                    self.result_toast(display_id, true);
                }
                HudAction::SetDefaultLiveGroup(enabled) => {
                    self.settings.default_live_group = enabled;
                    let _ = self.settings.save_atomic(&self.settings_path);
                }
                HudAction::UndoLatest => {
                    self.run_undo(1);
                    #[cfg(feature = "panels-preview")]
                    self.hud.sync_group(self.live_group_chrome.active_group());
                    if self.hud.is_visible()
                        && let Ok(paneset_protocol::Overview {
                            displays,
                            windows,
                            snapshots,
                        }) = self.call_daemon(|c| c.overview())
                    {
                        let notice = self.last_notice.clone().unwrap_or(HudNotice {
                            severity: NoticeSeverity::Info,
                            text: "已恢复上一步".into(),
                        });
                        self.hud
                            .update_after_undo(displays, windows, snapshots, notice);
                    }
                }
                HudAction::OpenSettings => {
                    self.open_settings();
                }
            }
        }
    }

    fn run_mru2(&mut self) {
        let layout = self.settings.default_layout;
        let gap = Some(self.settings.gap_px);
        match self.call_daemon(|c| c.arrange_mru(2, None, layout, gap)) {
            Ok(op) => {
                self.last_notice = Some(HudNotice {
                    severity: if op.all_succeeded() {
                        NoticeSeverity::Info
                    } else {
                        NoticeSeverity::Warning
                    },
                    text: op.notice,
                });
            }
            Err(err) => {
                self.last_notice = Some(HudNotice {
                    severity: NoticeSeverity::Error,
                    text: err.to_string(),
                });
            }
        }
        if self.live_group_chrome.is_active() {
            self.sync_live_group_from_daemon();
        }
        #[cfg(feature = "panels-preview")]
        self.result_toast(None, true);
    }

    fn run_arrange_screen(&mut self) {
        let layout = self.settings.default_layout;
        let gap = Some(self.settings.gap_px);
        let fallback_display = cursor_display_id();
        match self.call_daemon(|c| c.arrange_screen(None, layout, gap, fallback_display)) {
            Ok(op) => {
                self.last_notice = Some(HudNotice {
                    severity: if op.all_succeeded() {
                        NoticeSeverity::Info
                    } else {
                        NoticeSeverity::Warning
                    },
                    text: op.notice,
                });
            }
            Err(err) => {
                self.last_notice = Some(HudNotice {
                    severity: NoticeSeverity::Error,
                    text: err.to_string(),
                });
            }
        }
        if self.live_group_chrome.is_active() {
            self.sync_live_group_from_daemon();
        }
        #[cfg(feature = "panels-preview")]
        self.result_toast(fallback_display, true);
    }

    #[cfg(feature = "panels-preview")]
    fn replace_member(
        &mut self,
        target: crate::replacement::Target,
        before: Option<paneset_protocol::PreDragSnapshot>,
        work_area: paneset_protocol::Rect,
        dpi: u32,
    ) {
        let (severity, text, shortcut) =
            match self.daemon.client().live_group_replace(target, before) {
                Ok(group) => {
                    self.sync_scroll_with_group(Some(&group));
                    self.live_group_chrome.sync(Some(group));
                    self.live_group_chrome.anchor_above_leader();
                    (
                        NoticeSeverity::Info,
                        format!("已替换第 {} 窗，原窗口已归位", target.index + 1),
                        self.undo_shortcut(),
                    )
                }
                Err(err) => {
                    self.sync_live_group_from_daemon();
                    (NoticeSeverity::Warning, err.to_string(), String::new())
                }
            };
        self.show_drag_notice(work_area, dpi, HudNotice { severity, text }, shortcut);
    }

    #[cfg(feature = "panels-preview")]
    fn show_drag_notice(
        &mut self,
        area: paneset_protocol::Rect,
        dpi: u32,
        notice: HudNotice,
        shortcut: String,
    ) {
        self.undo_toast.show_notice(area, dpi, &notice, shortcut);
        self.last_notice = Some(notice);
    }

    fn complete_drag(&mut self, outcome: DragOutcome) {
        match outcome {
            DragOutcome::Submit(request) => self.commit_drag_drop(request),
            #[cfg(feature = "panels-preview")]
            DragOutcome::Blocked {
                reason,
                work_area,
                dpi,
            } => {
                let notice = HudNotice {
                    severity: NoticeSeverity::Warning,
                    text: reason.message().into(),
                };
                self.show_drag_notice(work_area, dpi, notice, String::new());
            }
        }
    }

    fn commit_drag_drop(&mut self, req: DragDropRequest) {
        #[cfg(feature = "panels-preview")]
        if preview::drag_in_use(&self.settings) {
            let notice = HudNotice {
                severity: NoticeSeverity::Warning,
                text: "另一个 PaneSet 正在使用相同的拖动修饰键".into(),
            };
            self.show_drag_notice(req.work_area, req.dpi, notice, String::new());
            return;
        }
        #[cfg(not(feature = "panels-preview"))]
        let crate::drag_monitor::DragDestination::Zone(commit) = req.destination;
        #[cfg(feature = "panels-preview")]
        let commit = match req.destination {
            crate::drag_monitor::DragDestination::Zone(commit) => commit,
            crate::drag_monitor::DragDestination::Replace(target) => {
                self.replace_member(target, req.pre_drag, req.work_area, req.dpi);
                return;
            }
        };
        let zone_label = drag_zone_label(commit.template, commit.zone_index);
        match self.call_daemon(|c| {
            c.place_window(
                req.window_id,
                req.display_id,
                commit.template,
                commit.zone_index,
                Some(req.gap_px),
                req.pre_drag.clone(),
            )
        }) {
            Ok(op) => {
                let success = op.all_succeeded();
                let message = if success {
                    #[cfg(feature = "panels-preview")]
                    {
                        format!("已投放至{zone_label}")
                    }
                    #[cfg(not(feature = "panels-preview"))]
                    if req.window_title.is_empty() {
                        format!("已投放至 {zone_label}")
                    } else {
                        format!("已投放「{}」至 {zone_label}", req.window_title)
                    }
                } else {
                    #[cfg(feature = "panels-preview")]
                    {
                        if op.snapshot_id.is_some() {
                            op.notice.clone()
                        } else {
                            op.outcomes
                                .iter()
                                .find(|o| !o.success && !o.message.is_empty())
                                .map_or_else(|| op.notice.clone(), |o| o.message.clone())
                        }
                    }
                    #[cfg(not(feature = "panels-preview"))]
                    {
                        op.notice.clone()
                    }
                };
                let notice = HudNotice {
                    severity: if success {
                        NoticeSeverity::Info
                    } else {
                        NoticeSeverity::Warning
                    },
                    text: message,
                };
                #[cfg(feature = "panels-preview")]
                {
                    let undo = if op.snapshot_id.is_some() {
                        self.undo_shortcut()
                    } else {
                        String::new()
                    };
                    self.show_drag_notice(req.work_area, req.dpi, notice, undo);
                }
                #[cfg(not(feature = "panels-preview"))]
                {
                    if success {
                        self.undo_toast.show(
                            req.work_area,
                            req.dpi,
                            notice.text.clone(),
                            self.undo_shortcut(),
                        );
                    }
                    self.last_notice = Some(notice);
                }
            }
            Err(err) => {
                #[cfg(feature = "panels-preview")]
                let text = match err {
                    IpcError::Daemon { message, .. } => message,
                    IpcError::Transport(_) => "未连接到窗口服务，未排布".into(),
                    _ => "未收到排布结果，请核对窗口位置".into(),
                };
                #[cfg(not(feature = "panels-preview"))]
                let text = err.to_string();
                let notice = HudNotice {
                    severity: NoticeSeverity::Error,
                    text,
                };
                #[cfg(feature = "panels-preview")]
                self.show_drag_notice(req.work_area, req.dpi, notice, String::new());
                #[cfg(not(feature = "panels-preview"))]
                {
                    self.last_notice = Some(notice);
                }
            }
        }
        if self.live_group_chrome.is_active() {
            self.sync_live_group_from_daemon();
        }
    }

    fn run_undo(&mut self, steps: usize) {
        match self.call_daemon(|c| c.undo(steps)) {
            Ok(op) => {
                self.last_notice = Some(HudNotice {
                    severity: if op.all_succeeded() {
                        NoticeSeverity::Info
                    } else {
                        NoticeSeverity::Warning
                    },
                    text: op.notice,
                });
            }
            Err(err) => {
                self.last_notice = Some(HudNotice {
                    severity: NoticeSeverity::Error,
                    text: err.to_string(),
                });
            }
        }
        if self.live_group_chrome.is_active() {
            self.sync_live_group_from_daemon();
        }
        #[cfg(feature = "panels-preview")]
        if !self.hud.is_visible() {
            self.result_toast(None, false);
        }
    }

    fn undo_shortcut(&self) -> String {
        crate::hotkeys::shortcut_label(
            &self.settings.hotkeys,
            self.hotkeys.conflicts(),
            HotkeySlot::Undo,
        )
    }

    fn show_native_context_menu(&mut self) {
        if self.route_stage().is_break() {
            return;
        }
        self.popover.hide();
        self.hud.hide();
        let Ok(menu) = (unsafe { CreatePopupMenu() }) else {
            return;
        };
        unsafe {
            append_shortcuts(menu, &self.settings.hotkeys, self.hotkeys.conflicts());
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                MENU_SETTINGS,
                w!("快捷键与偏好设置…\tCtrl+,"),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let label = if cfg!(feature = "panels-preview") {
                w!("退出 PaneSet 预览版")
            } else {
                w!("退出 PaneSet")
            };
            let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, label);

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);
            let chosen = TrackPopupMenuEx(
                menu,
                (TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY).0,
                pt.x,
                pt.y,
                self.hwnd,
                None,
            );
            let _ = PostMessageW(Some(self.hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);

            if chosen.0 != 0 {
                let _ = PostMessageW(
                    Some(self.hwnd),
                    WM_COMMAND,
                    WPARAM(chosen.0 as usize),
                    LPARAM(0),
                );
            }
        }
    }

    fn refresh_appearance(&mut self, next_theme: ThemeMode) {
        self.theme = next_theme;
        self.popover.set_theme(next_theme);
        self.hud.set_theme(next_theme);
        self.settings_window.set_theme(next_theme);
        self.drag_monitor.set_theme(next_theme);
        self.undo_toast.set_theme(next_theme);
        self.live_group_chrome.set_theme(next_theme);
    }
    fn on_theme_change(&mut self) {
        let next_theme = self.settings.resolved_theme(query_system_theme());
        self.refresh_appearance(next_theme);
        let next_icon = build_tray_icon();
        if !next_icon.0.is_null() {
            if !self.tray_icon.0.is_null() {
                unsafe {
                    let _ = DestroyIcon(self.tray_icon);
                }
            }
            self.tray_icon = next_icon;
            if self.tray_added {
                let _ = register_tray_icon(self.hwnd, self.tray_icon, NIM_MODIFY);
            }
        }
    }

    fn on_taskbar_created(&mut self) {
        self.tray_added = register_tray_icon(self.hwnd, self.tray_icon, NIM_ADD);
    }

    fn request_quit(&mut self) {
        self.hud.hide();
        self.popover.hide();
        self.settings_window.hide();
        self.undo_toast.hide();
        self.drag_monitor.overlay().hide();
        self.sync_scroll.deactivate();
        self.live_group_chrome.hide();
        unsafe {
            PostQuitMessage(0);
        }
    }

    fn cleanup(&mut self) {
        self.output = None;
        self.hud.hide();
        self.popover.hide();
        self.settings_window.hide();
        self.undo_toast.hide();
        self.drag_monitor.overlay().hide();
        self.sync_scroll.deactivate();
        self.live_group_chrome.hide();
        self.hotkeys.unregister_all();
        if self.tray_added {
            let _ = remove_tray_icon(self.hwnd);
            self.tray_added = false;
        }
        if !self.tray_icon.0.is_null() {
            unsafe {
                let _ = DestroyIcon(self.tray_icon);
            }
            self.tray_icon = HICON::default();
        }
        self.daemon.shutdown();
    }
}

fn cursor_display_id() -> Option<DisplayId> {
    let mut pt = POINT::default();
    if unsafe { GetCursorPos(&mut pt) }.is_err() {
        return None;
    }
    let hmon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    (!hmon.0.is_null()).then_some(DisplayId(hmon.0 as usize as u64))
}

fn build_tray_icon() -> HICON {
    let dpi = unsafe { GetDpiForSystem() }.max(96);
    let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) }.clamp(16, 64);
    create_tray_icon(query_taskbar_light_theme(), size).unwrap_or_default()
}

fn tray_icon_anchor(hwnd: HWND) -> Option<POINT> {
    let id = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        guidItem: Default::default(),
    };
    unsafe { Shell_NotifyIconGetRect(&id) }
        .ok()
        .map(rect_center)
}

fn register_tray_icon(
    hwnd: HWND,
    icon: HICON,
    action: windows::Win32::UI::Shell::NOTIFY_ICON_MESSAGE,
) -> bool {
    let mut tip = [0u16; 128];
    let name = if cfg!(feature = "panels-preview") {
        "PaneSet · 连通面板预览版"
    } else {
        "PaneSet"
    };
    for (dst, src) in tip.iter_mut().zip(name.encode_utf16()) {
        *dst = src;
    }
    let nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_CALLBACK,
        hIcon: icon,
        szTip: tip,
        ..Default::default()
    };
    unsafe { Shell_NotifyIconW(action, &nid).as_bool() }
}

fn remove_tray_icon(hwnd: HWND) -> bool {
    let nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        ..Default::default()
    };
    unsafe { Shell_NotifyIconW(NIM_DELETE, &nid).as_bool() }
}

unsafe extern "system" fn host_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<HostApp>;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let cell = unsafe { &*ptr };

    if let Ok(mut app) = cell.try_borrow_mut() {
        if app.taskbar_created_msg != 0 && msg == app.taskbar_created_msg {
            app.on_taskbar_created();
            return LRESULT(0);
        }

        match msg {
            WM_HOTKEY => {
                let Some(slot) = app.hotkeys.resolve(wparam.0 as i32, lparam.0 as u32) else {
                    return LRESULT(0);
                };
                let combo = app.settings.hotkeys.binding(slot).combo;
                #[cfg(feature = "panels-preview")]
                if preview::drag_hotkey(combo, &app.settings) {
                    return LRESULT(0);
                }
                let quick = matches!(slot, HotkeySlot::ArrangeMru2 | HotkeySlot::ArrangeScreen);
                if app.drag_monitor.has_session()
                    || app.settings_window.capture_hotkey(combo)
                    || app.hud.handle_hotkey(combo, quick)
                {
                    return LRESULT(0);
                }
                match slot {
                    HotkeySlot::ToggleHud => app.toggle_hud(WindowScope::AllScreens),
                    HotkeySlot::SelectScreen => app.toggle_hud(WindowScope::TargetScreen),
                    HotkeySlot::ArrangeMru2 => app.run_mru2(),
                    HotkeySlot::ArrangeScreen => app.run_arrange_screen(),
                    HotkeySlot::Undo => app.run_undo(1),
                }
                return LRESULT(0);
            }
            WM_TRAY_CALLBACK => {
                let mouse_msg = (lparam.0 & 0xFFFF) as u32;
                if mouse_msg == WM_LBUTTONUP {
                    app.toggle_popover();
                } else if mouse_msg == WM_RBUTTONUP {
                    app.show_native_context_menu();
                }
                return LRESULT(0);
            }
            WM_APP_POPOVER_ACTION => {
                let cmd = wparam.0;
                if cmd == PopoverCommand::SummonHud as usize {
                    app.summon_hud(WindowScope::AllScreens);
                } else if cmd == PopoverCommand::SelectScreen as usize {
                    app.summon_hud(WindowScope::TargetScreen);
                } else if cmd == PopoverCommand::Mru2 as usize {
                    app.run_mru2();
                } else if cmd == PopoverCommand::ArrangeScreen as usize {
                    app.run_arrange_screen();
                } else if cmd == PopoverCommand::UndoLatest as usize {
                    app.run_undo(1);
                } else if cmd == PopoverCommand::Refresh as usize {
                    app.refresh_popover();
                } else if cmd == PopoverCommand::OpenSettings as usize {
                    app.open_settings();
                } else if cmd == PopoverCommand::Quit as usize {
                    app.request_quit();
                } else if cmd >= PopoverCommand::RestoreSnapshotBase as usize {
                    let idx = cmd - PopoverCommand::RestoreSnapshotBase as usize;
                    app.run_undo(idx + 1);
                }
                return LRESULT(0);
            }
            WM_APP_HUD_ACTION => {
                app.drain_hud_actions();
                return LRESULT(0);
            }
            WM_APP_SETTINGS_CHANGED => {
                app.apply_settings_from_window();
                return LRESULT(0);
            }
            WM_APP_DRAG_START => {
                #[cfg(feature = "panels-preview")]
                if preview::drag_in_use(&app.settings) {
                    app.drag_monitor.cancel_session();
                    return LRESULT(0);
                }
                if !crate::daemon_host::stage_enabled()
                    || app
                        .stage_status()
                        .is_ok_and(|s| s.phase == StagePhase::Idle)
                {
                    app.drag_monitor
                        .on_move_size_start(HWND(wparam.0 as *mut core::ffi::c_void));
                    #[cfg(feature = "panels-preview")]
                    if app.drag_monitor.has_session()
                        && let Some(group) = app.live_group_chrome.active_group()
                    {
                        let app = &mut *app;
                        match app.daemon.client().live_group_get() {
                            Ok(Some(current)) if current == group => {
                                app.drag_monitor.set_group(group, app.daemon.client());
                            }
                            _ => {
                                app.drag_monitor.cancel_session();
                                app.sync_live_group_from_daemon();
                            }
                        }
                    }
                }
                return LRESULT(0);
            }
            WM_APP_DRAG_END => {
                if let Some(req) = app
                    .drag_monitor
                    .on_move_size_end(HWND(wparam.0 as *mut core::ffi::c_void))
                {
                    app.complete_drag(req);
                }
                return LRESULT(0);
            }
            WM_TIMER => {
                if wparam.0 == crate::stage_output::TIMER {
                    app.render_output();
                    return LRESULT(0);
                }
                if wparam.0 == TIMER_DRAG_TICK {
                    if let Some(outcome) = app.drag_monitor.on_tick() {
                        app.complete_drag(outcome);
                    }
                    #[cfg(feature = "panels-preview")]
                    if app.undo_toast.is_visible() && app.drag_monitor.overlay().is_visible() {
                        app.undo_toast.hide();
                    }
                    return LRESULT(0);
                }
                if wparam.0 == TIMER_LIVEGROUP_LIVENESS {
                    app.sync_live_group_from_daemon();
                    return LRESULT(0);
                }
                if wparam.0 == TIMER_LIVEGROUP_PULSE {
                    app.live_group_chrome.end_sync_pulse();
                    return LRESULT(0);
                }
                if wparam.0 == TIMER_SYNC_SCROLL_FLUSH {
                    if app.sync_scroll.flush() {
                        app.live_group_chrome.trigger_sync_pulse();
                    }
                    return LRESULT(0);
                }
            }
            WM_APP_SYNC_SCROLL => {
                app.sync_scroll.enqueue(unpack_wheel_event(wparam, lparam));
                return LRESULT(0);
            }
            WM_APP_LIVEGROUP_SYNC => {
                app.sync_live_group_from_daemon();
                return LRESULT(0);
            }
            WM_APP_LIVEGROUP_ACTION => {
                app.drain_live_group_actions();
                return LRESULT(0);
            }
            WM_APP_TOAST_UNDO => {
                app.run_undo(1);
                return LRESULT(0);
            }
            WM_COMMAND => {
                match wparam.0 & 0xFFFF {
                    MENU_OPEN_HUD => app.summon_hud(WindowScope::AllScreens),
                    MENU_MRU_2 => app.run_mru2(),
                    MENU_SELECT_SCREEN => app.summon_hud(WindowScope::TargetScreen),
                    MENU_SCREEN_ALL => app.run_arrange_screen(),
                    MENU_UNDO => app.run_undo(1),
                    MENU_SETTINGS => app.open_settings(),
                    MENU_QUIT => app.request_quit(),
                    _ => {}
                }
                return LRESULT(0);
            }
            WM_APP_SUMMON_HUD => {
                app.show_or_focus_hud();
                return LRESULT(0);
            }
            WM_APP_SHOW_POPOVER => {
                app.toggle_popover();
                return LRESULT(0);
            }
            WM_APP_OPEN_SETTINGS => {
                app.open_settings();
                return LRESULT(0);
            }
            WM_APP_QUIT => {
                app.request_quit();
                return LRESULT(0);
            }
            WM_SETTINGCHANGE => {
                app.on_theme_change();
                return LRESULT(0);
            }
            _ => {}
        }
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{HotkeyCombo, HotkeyConfig};
    use windows::Win32::UI::WindowsAndMessaging::{GetMenuStringW, MF_BYCOMMAND};

    #[test]
    fn native_menu_reads_saved_shortcuts_on_each_open() {
        let mut config = HotkeyConfig::default();
        config.summon.combo = HotkeyCombo::ctrl_alt(b'O' as u32);
        config.screen_select.enabled = false;
        config.mru2.combo = HotkeyCombo::ctrl_shift(b'2' as u32);
        config.screen_all.enabled = false;
        config.undo.combo = HotkeyCombo::ctrl_shift(b'Z' as u32);
        for (bindings, expected) in [
            (
                HotkeyConfig::default(),
                [
                    "Ctrl+Alt+Space",
                    if cfg!(feature = "panels-preview") {
                        "Ctrl+Shift+2"
                    } else {
                        "已禁用"
                    },
                    "Ctrl+Alt+2",
                    if cfg!(feature = "panels-preview") {
                        "Ctrl+Shift+1"
                    } else {
                        "Ctrl+Alt+1"
                    },
                    "Ctrl+Alt+Z",
                ],
            ),
            (
                config,
                [
                    "Ctrl+Alt+O",
                    "已禁用",
                    "Ctrl+Shift+2",
                    "已禁用",
                    "Ctrl+Shift+Z",
                ],
            ),
        ] {
            let menu = unsafe { CreatePopupMenu() }.unwrap();
            append_shortcuts(menu, &bindings, &[]);
            let actual = [
                MENU_OPEN_HUD,
                MENU_SELECT_SCREEN,
                MENU_MRU_2,
                MENU_SCREEN_ALL,
                MENU_UNDO,
            ]
            .map(|id| {
                let mut buffer = [0u16; 128];
                let len =
                    unsafe { GetMenuStringW(menu, id as u32, Some(&mut buffer), MF_BYCOMMAND) };
                let title = String::from_utf16(&buffer[..len as usize]).unwrap();
                title.split_once('\t').unwrap().1.to_owned()
            });
            unsafe { DestroyMenu(menu) }.unwrap();
            assert_eq!(actual, expected);
        }
    }
}
