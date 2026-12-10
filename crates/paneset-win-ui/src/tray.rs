use std::cell::RefCell;
use std::collections::VecDeque;
use std::mem::size_of;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use paneset_protocol::{DisplayId, WindowId};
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
    DragDropRequest, DragMonitor, TIMER_DRAG_TICK, WM_APP_DRAG_END, WM_APP_DRAG_START,
};
use crate::hotkeys::HotkeyManager;
use crate::hud_overview::{HudAction, OverviewHud, WM_APP_HUD_ACTION};
use crate::ipc_client::IpcError;
use crate::layout_box::drag_zone_label;
use crate::settings::{AppSettings, HotkeySlot, default_settings_path, startup};
use crate::settings_window::{SettingsWindow, WM_APP_SETTINGS_CHANGED};
use crate::state::{HudNotice, NoticeSeverity, Surface1State, TrayPopoverState};
use crate::theme::ThemeMode;
use crate::tray_popover::{PopoverCommand, TrayPopover, WM_APP_POPOVER_ACTION, rect_center};
use crate::undo_toast::{UndoToast, WM_APP_TOAST_UNDO};

pub const HOST_WINDOW_CLASS: windows::core::PCWSTR = w!("PaneSetAppHostWindow");
const WM_TRAY_CALLBACK: u32 = 0x8000 + 0x50;
pub const WM_APP_SUMMON_HUD: u32 = 0x8000 + 0x51;
pub const WM_APP_QUIT: u32 = 0x8000 + 0x52;
pub const WM_APP_SHOW_POPOVER: u32 = 0x8000 + 0x53;
pub const WM_APP_OPEN_SETTINGS: u32 = 0x8000 + 0x54;

const TRAY_ICON_ID: u32 = 1;

const MENU_OPEN_HUD: usize = 1001;
const MENU_MRU_2: usize = 1002;
const MENU_SCREEN_ALL: usize = 1003;
const MENU_UNDO: usize = 1004;
const MENU_SETTINGS: usize = 1005;
const MENU_QUIT: usize = 1009;

pub struct AppOptions {
    pub socket_path: Option<PathBuf>,
    pub state_dir: Option<PathBuf>,
    pub mutex_name: Option<String>,
    pub settings_path: Option<PathBuf>,
}

impl Default for AppOptions {
    fn default() -> Self {
        Self {
            socket_path: std::env::var_os("PANESET_IPC_SOCKET").map(PathBuf::from),
            state_dir: std::env::var_os("PANESET_STATE_DIR").map(PathBuf::from),
            mutex_name: std::env::var("PANESET_SINGLE_INSTANCE_MUTEX").ok(),
            settings_path: None,
        }
    }
}

pub fn run_app(options: AppOptions) -> Result<(), String> {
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
            if let Ok(existing) = unsafe { FindWindowW(HOST_WINDOW_CLASS, None) }
                && !existing.0.is_null()
            {
                unsafe {
                    let _ = PostMessageW(Some(existing), WM_APP_SUMMON_HUD, WPARAM(0), LPARAM(0));
                }
            }
            return Ok(());
        }
        Err(err) => return Err(err.to_string()),
    };

    let settings_path = options.settings_path.unwrap_or_else(default_settings_path);
    let (mut settings, settings_warn) = AppSettings::load_or_default(&settings_path);
    if let Some(msg) = settings_warn {
        tracing::warn!("{msg}");
    }
    settings.launch_at_startup = startup::is_enabled(startup::DEFAULT_RUN_VALUE);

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
    let theme = settings.theme.resolve(query_system_theme());
    let tray_icon = build_tray_icon();
    let tray_added = register_tray_icon(hwnd, tray_icon, NIM_ADD);
    let hotkeys = HotkeyManager::register_from_config(hwnd, &settings.hotkeys);
    let hud_actions = Rc::new(RefCell::new(VecDeque::new()));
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
    graphics.trim();

    tracing::info!(
        "paneset-app started (spawned_daemon={}, hotkeys_registered={}, conflicts={})",
        daemon.spawned_by_us(),
        hotkeys.registered_count(),
        hotkeys.conflicts().len()
    );

    let app_state = Box::new(RefCell::new(HostApp {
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
        settings,
        settings_path,
        tray_icon,
        tray_added,
        theme,
        last_notice: None,
    }));
    let state_ptr = (&*app_state as *const RefCell<HostApp>) as isize;
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr);
    }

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
    settings: AppSettings,
    settings_path: PathBuf,
    tray_icon: HICON,
    tray_added: bool,
    theme: ThemeMode,
    last_notice: Option<HudNotice>,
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

    fn toggle_hud(&mut self) {
        if self.hud.is_visible() {
            self.hud.hide();
            return;
        }
        self.summon_hud();
    }

    fn show_or_focus_hud(&mut self) {
        if self.hud.is_visible() {
            self.hud.focus();
            return;
        }
        self.summon_hud();
    }

    fn summon_hud(&mut self) {
        let started = Instant::now();
        self.popover.hide();

        let fg_hwnd = unsafe { GetForegroundWindow() };
        let fg_id = (!fg_hwnd.0.is_null()
            && fg_hwnd != self.hwnd
            && fg_hwnd != self.hud.hwnd()
            && fg_hwnd != self.popover.hwnd()
            && fg_hwnd != self.settings_window.hwnd()
            && fg_hwnd != self.drag_monitor.overlay().hwnd()
            && fg_hwnd != self.undo_toast.hwnd())
        .then_some(WindowId(fg_hwnd.0 as usize as u64));

        let fallback_display = cursor_display_id();
        let displays = match self.call_daemon(|c| c.list_displays()) {
            Ok(d) => d,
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
        let windows = match self.call_daemon(|c| c.list_windows(None, true)) {
            Ok(w) => w,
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
        let snapshots = self.call_daemon(|c| c.list_snapshots()).unwrap_or_default();

        let mut state = Surface1State::new(
            displays,
            windows,
            fg_id,
            fallback_display,
            snapshots,
            self.settings.default_layout,
        );
        state.gap_px = self.settings.gap_px;
        state.undo_shortcut = self.settings.hotkeys.undo.display_label();
        self.hud.show(state, started);
    }

    fn open_settings(&mut self) {
        self.hud.hide();
        self.popover.hide();
        self.settings.launch_at_startup = startup::is_enabled(startup::DEFAULT_RUN_VALUE);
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
        next.sanitize();

        let mut feedback: Option<String> = None;

        if next.launch_at_startup != prev.launch_at_startup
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

        let resolved_theme = next.theme.resolve(query_system_theme());
        if resolved_theme != self.theme {
            self.theme = resolved_theme;
            self.popover.set_theme(resolved_theme);
            self.hud.set_theme(resolved_theme);
            self.settings_window.set_theme(resolved_theme);
            self.drag_monitor.set_theme(resolved_theme);
            self.undo_toast.set_theme(resolved_theme);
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
        let anchor = tray_icon_anchor(self.hwnd);
        let state = self.build_popover_state();
        self.popover.show(state, anchor);
    }

    fn drain_hud_actions(&mut self) {
        let actions: Vec<HudAction> = self.hud_actions.borrow_mut().drain(..).collect();
        for action in actions {
            match action {
                HudAction::CommitArrange {
                    window_ids,
                    display_id,
                    kind,
                    gap,
                } => {
                    match self
                        .call_daemon(|c| c.arrange(window_ids.clone(), Some(display_id), kind, gap))
                    {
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
                HudAction::QuickMru {
                    count,
                    display_id,
                    kind,
                } => match self.call_daemon(|c| c.arrange_mru(count, display_id, kind)) {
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
                },
                HudAction::UndoLatest => {
                    self.run_undo(1);
                    if self.hud.is_visible() {
                        let displays = self.call_daemon(|c| c.list_displays()).unwrap_or_default();
                        let windows = self
                            .call_daemon(|c| c.list_windows(None, true))
                            .unwrap_or_default();
                        let snapshots =
                            self.call_daemon(|c| c.list_snapshots()).unwrap_or_default();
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
        match self.call_daemon(|c| c.arrange_mru(2, None, layout)) {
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

    fn run_arrange_screen(&mut self) {
        let layout = self.settings.default_layout;
        match self.call_daemon(|c| c.arrange_screen(None, layout)) {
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

    fn commit_drag_drop(&mut self, req: DragDropRequest) {
        let zone_label = drag_zone_label(req.commit.template, req.commit.zone_index);
        match self.call_daemon(|c| {
            c.place_window(
                req.window_id,
                req.display_id,
                req.commit.template,
                req.commit.zone_index,
                Some(req.gap_px),
                req.pre_drag.clone(),
            )
        }) {
            Ok(op) => {
                let msg = if op.all_succeeded() {
                    if req.window_title.is_empty() {
                        format!("已投放至 {zone_label}")
                    } else {
                        format!("已投放「{}」至 {zone_label}", req.window_title)
                    }
                } else {
                    op.notice.clone()
                };
                self.last_notice = Some(HudNotice {
                    severity: if op.all_succeeded() {
                        NoticeSeverity::Info
                    } else {
                        NoticeSeverity::Warning
                    },
                    text: msg.clone(),
                });
                if op.all_succeeded() {
                    self.undo_toast.show(
                        req.work_area,
                        req.dpi,
                        msg,
                        self.settings.hotkeys.undo.display_label(),
                    );
                }
            }
            Err(err) => {
                self.last_notice = Some(HudNotice {
                    severity: NoticeSeverity::Error,
                    text: err.to_string(),
                });
            }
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
    }

    fn show_native_context_menu(&mut self) {
        self.popover.hide();
        self.hud.hide();
        let Ok(menu) = (unsafe { CreatePopupMenu() }) else {
            return;
        };
        unsafe {
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                MENU_OPEN_HUD,
                w!("打开窗口总览 HUD\tCtrl+Alt+Space"),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                MENU_MRU_2,
                w!("MRU 并排最近 2 窗\tCtrl+Alt+2"),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                MENU_SCREEN_ALL,
                w!("本屏全部排布\tCtrl+Alt+1"),
            );
            let _ = AppendMenuW(menu, MF_STRING, MENU_UNDO, w!("撤销最近一步\tCtrl+Alt+Z"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                MENU_SETTINGS,
                w!("快捷键与偏好设置…\tCtrl+,"),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, w!("退出 PaneSet"));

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

    fn on_theme_change(&mut self) {
        let next_theme = self.settings.theme.resolve(query_system_theme());
        if next_theme != self.theme {
            self.theme = next_theme;
            self.popover.set_theme(next_theme);
            self.hud.set_theme(next_theme);
            self.settings_window.set_theme(next_theme);
            self.drag_monitor.set_theme(next_theme);
            self.undo_toast.set_theme(next_theme);
        }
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
        unsafe {
            PostQuitMessage(0);
        }
    }

    fn cleanup(&mut self) {
        self.hud.hide();
        self.popover.hide();
        self.settings_window.hide();
        self.undo_toast.hide();
        self.drag_monitor.overlay().hide();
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
    for (dst, src) in tip.iter_mut().zip("PaneSet".encode_utf16()) {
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
                match HotkeySlot::from_id(wparam.0 as i32) {
                    Some(HotkeySlot::ToggleHud) => app.toggle_hud(),
                    Some(HotkeySlot::ArrangeMru2) => app.run_mru2(),
                    Some(HotkeySlot::ArrangeScreen) => app.run_arrange_screen(),
                    Some(HotkeySlot::Undo) => app.run_undo(1),
                    None => {}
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
                    app.summon_hud();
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
                app.drag_monitor
                    .on_move_size_start(HWND(wparam.0 as *mut core::ffi::c_void));
                return LRESULT(0);
            }
            WM_APP_DRAG_END => {
                if let Some(req) = app
                    .drag_monitor
                    .on_move_size_end(HWND(wparam.0 as *mut core::ffi::c_void))
                {
                    app.commit_drag_drop(req);
                }
                return LRESULT(0);
            }
            WM_TIMER => {
                if wparam.0 == TIMER_DRAG_TICK {
                    app.drag_monitor.on_tick();
                    return LRESULT(0);
                }
            }
            WM_APP_TOAST_UNDO => {
                app.run_undo(1);
                return LRESULT(0);
            }
            WM_COMMAND => {
                match wparam.0 & 0xFFFF {
                    MENU_OPEN_HUD => app.summon_hud(),
                    MENU_MRU_2 => app.run_mru2(),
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
