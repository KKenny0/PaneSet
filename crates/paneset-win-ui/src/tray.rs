use std::cell::RefCell;
use std::mem::size_of;
use std::path::PathBuf;
use std::rc::Rc;

use paneset_protocol::ArrangementKind;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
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
    DestroyWindow, DispatchMessageW, FindWindowW, GWLP_USERDATA, GetCursorPos, GetMessageW,
    GetWindowLongPtrW, HICON, MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage,
    RegisterClassW, RegisterWindowMessageW, SM_CXSMICON, SetForegroundWindow, SetWindowLongPtrW,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenuEx,
    TranslateMessage, WM_COMMAND, WM_HOTKEY, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WM_SETTINGCHANGE,
    WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::w;

use crate::d2d::{
    GraphicsContext, create_tray_icon, query_system_theme, query_taskbar_light_theme,
};
use crate::daemon_host::{
    DEFAULT_SINGLE_INSTANCE_MUTEX, DaemonHost, DaemonHostError, SingleInstanceGuard,
};
use crate::hotkeys::{HotkeyAction, HotkeyManager};
use crate::state::{HudNotice, NoticeSeverity, TrayPopoverState};
use crate::theme::ThemeMode;
use crate::tray_popover::{PopoverCommand, TrayPopover, WM_APP_POPOVER_ACTION, rect_center};

pub const HOST_WINDOW_CLASS: windows::core::PCWSTR = w!("PaneSetAppHostWindow");
const WM_TRAY_CALLBACK: u32 = 0x8000 + 0x50;
pub const WM_APP_SUMMON_HUD: u32 = 0x8000 + 0x51;
pub const WM_APP_QUIT: u32 = 0x8000 + 0x52;
pub const WM_APP_SHOW_POPOVER: u32 = 0x8000 + 0x53;

const TRAY_ICON_ID: u32 = 1;

const MENU_OPEN_HUD: usize = 1001;
const MENU_MRU_2: usize = 1002;
const MENU_SCREEN_ALL: usize = 1003;
const MENU_UNDO: usize = 1004;
const MENU_QUIT: usize = 1009;

pub struct AppOptions {
    pub socket_path: Option<PathBuf>,
    pub state_dir: Option<PathBuf>,
    pub mutex_name: Option<String>,
}

impl Default for AppOptions {
    fn default() -> Self {
        Self {
            socket_path: std::env::var_os("PANESET_IPC_SOCKET").map(PathBuf::from),
            state_dir: std::env::var_os("PANESET_STATE_DIR").map(PathBuf::from),
            mutex_name: std::env::var("PANESET_SINGLE_INSTANCE_MUTEX").ok(),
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
    let theme = query_system_theme();
    let tray_icon = build_tray_icon();
    let tray_added = register_tray_icon(hwnd, tray_icon, NIM_ADD);
    let hotkeys = HotkeyManager::register_defaults(hwnd);
    let popover = TrayPopover::create(hwnd, Rc::clone(&graphics), theme)
        .map_err(|e| format!("TrayPopover init failed: {e}"))?;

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
        popover,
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
    popover: TrayPopover,
    tray_icon: HICON,
    tray_added: bool,
    theme: ThemeMode,
    last_notice: Option<HudNotice>,
}

impl HostApp {
    fn build_popover_state(&self) -> TrayPopoverState {
        let client = self.daemon.client();
        let status = client.status().ok();
        let snapshots = client.list_snapshots().unwrap_or_default();
        TrayPopoverState {
            status,
            snapshots,
            hotkey_conflicts: self.hotkeys.conflicts().to_vec(),
            last_notice: self.last_notice.clone(),
            hovered: None,
            spawned_daemon: self.daemon.spawned_by_us(),
        }
    }

    fn toggle_popover(&mut self) {
        if self.popover.is_visible() {
            self.popover.hide();
            return;
        }
        let anchor = tray_icon_anchor(self.hwnd);
        let state = self.build_popover_state();
        self.popover.show(state, anchor);
    }

    fn refresh_popover(&mut self) {
        let anchor = tray_icon_anchor(self.hwnd);
        let state = self.build_popover_state();
        self.popover.show(state, anchor);
    }

    fn run_mru2(&mut self) {
        match self
            .daemon
            .client()
            .arrange_mru(2, None, ArrangementKind::Automatic)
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

    fn run_arrange_screen(&mut self) {
        match self
            .daemon
            .client()
            .arrange_screen(None, ArrangementKind::Automatic)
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

    fn run_undo(&mut self, steps: usize) {
        match self.daemon.client().undo(steps) {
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
        let next_theme = query_system_theme();
        if next_theme != self.theme {
            self.theme = next_theme;
            self.popover.set_theme(next_theme);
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
        self.popover.hide();
        unsafe {
            PostQuitMessage(0);
        }
    }

    fn cleanup(&mut self) {
        self.popover.hide();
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
                match HotkeyAction::from_id(wparam.0 as i32) {
                    Some(HotkeyAction::ToggleHud) => app.toggle_popover(),
                    Some(HotkeyAction::ArrangeMru2) => app.run_mru2(),
                    Some(HotkeyAction::ArrangeScreen) => app.run_arrange_screen(),
                    Some(HotkeyAction::Undo) => app.run_undo(1),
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
                    app.toggle_popover();
                } else if cmd == PopoverCommand::Mru2 as usize {
                    app.run_mru2();
                } else if cmd == PopoverCommand::ArrangeScreen as usize {
                    app.run_arrange_screen();
                } else if cmd == PopoverCommand::UndoLatest as usize {
                    app.run_undo(1);
                } else if cmd == PopoverCommand::Refresh as usize {
                    app.refresh_popover();
                } else if cmd == PopoverCommand::Quit as usize {
                    app.request_quit();
                } else if cmd >= PopoverCommand::RestoreSnapshotBase as usize {
                    let idx = cmd - PopoverCommand::RestoreSnapshotBase as usize;
                    app.run_undo(idx + 1);
                }
                return LRESULT(0);
            }
            WM_COMMAND => {
                match wparam.0 & 0xFFFF {
                    MENU_OPEN_HUD => app.toggle_popover(),
                    MENU_MRU_2 => app.run_mru2(),
                    MENU_SCREEN_ALL => app.run_arrange_screen(),
                    MENU_UNDO => app.run_undo(1),
                    MENU_QUIT => app.request_quit(),
                    _ => {}
                }
                return LRESULT(0);
            }
            WM_APP_SUMMON_HUD | WM_APP_SHOW_POPOVER => {
                app.toggle_popover();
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
