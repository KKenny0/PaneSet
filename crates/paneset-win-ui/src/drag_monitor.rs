use std::ffi::c_void;
use std::mem::size_of;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use paneset_core::drag::{DragPlacementCommit, DragPlacementStateMachine, DragZoneView};
use paneset_core::layout::zones;
use paneset_protocol::{DisplayId, Point, PreDragSnapshot, Rect, WindowId};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    MonitorFromWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZESTART, GWL_EXSTYLE, GWL_STYLE,
    GetCursorPos, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, HHOOK, IsWindow, IsZoomed, KBDLLHOOKSTRUCT, KillTimer,
    LLKHF_INJECTED, OBJID_WINDOW, PostMessageW, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WH_MOUSE_LL, WINDOWPLACEMENT, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
    WM_KEYDOWN, WM_LBUTTONUP, WM_RBUTTONUP, WM_SYSKEYDOWN, WS_EX_TOOLWINDOW, WS_THICKFRAME,
};

use crate::d2d::{GraphicsContext, rect_to_protocol};
use crate::drag_overlay::{DragOverlay, DragOverlayFrame};
use crate::hotkeys::logical_primary_button_down;
use crate::layout_box::{DpiScale, compute_drag_thumb_slots};
use crate::settings::DragModifier;
use crate::theme::ThemeMode;

pub const WM_APP_DRAG_START: u32 = 0x8000 + 0x56;
pub const WM_APP_DRAG_END: u32 = 0x8000 + 0x57;
pub const TIMER_DRAG_TICK: usize = 72;

static DRAG_HOST_HWND: AtomicIsize = AtomicIsize::new(0);
static ESCAPE_SEEN: AtomicBool = AtomicBool::new(false);
static PRIMARY_RELEASE_SEEN: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone)]
pub struct DragDropRequest {
    pub window_id: WindowId,
    pub display_id: DisplayId,
    pub commit: DragPlacementCommit,
    pub pre_drag: Option<PreDragSnapshot>,
    pub gap_px: i32,
    pub work_area: Rect,
    pub dpi: u32,
    pub window_title: String,
}

/// Wires `paneset_core::DragPlacementStateMachine` to Win32 `EVENT_SYSTEM_MOVESIZESTART/END`
/// and low-level hooks active strictly during a drag loop (0 idle timer wakeups).
pub struct DragMonitor {
    host_hwnd: HWND,
    event_hook: HWINEVENTHOOK,
    keyboard_hook: Option<HHOOK>,
    mouse_hook: Option<HHOOK>,
    machine: DragPlacementStateMachine,
    overlay: DragOverlay,
    enabled: bool,
    modifier: DragModifier,
    gap_px: i32,
    session_hwnd: Option<HWND>,
    session_pre_drag: Option<PreDragSnapshot>,
    session_title: String,
    view: DragZoneView,
    current_dpi: u32,
}

impl DragMonitor {
    pub fn create(
        host_hwnd: HWND,
        graphics: Rc<GraphicsContext>,
        theme: ThemeMode,
        enabled: bool,
        modifier: DragModifier,
        gap_px: i32,
    ) -> windows::core::Result<Self> {
        let overlay = DragOverlay::create(host_hwnd, graphics, theme)?;
        DRAG_HOST_HWND.store(host_hwnd.0 as isize, Ordering::Release);
        let event_hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_MOVESIZESTART,
                EVENT_SYSTEM_MOVESIZEEND,
                None,
                Some(drag_win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        if event_hook.0.is_null() {
            tracing::warn!("SetWinEventHook(MOVESIZE) failed; drag placement blueprint inactive");
        }
        Ok(Self {
            host_hwnd,
            event_hook,
            keyboard_hook: None,
            mouse_hook: None,
            machine: DragPlacementStateMachine::new(),
            overlay,
            enabled,
            modifier,
            gap_px,
            session_hwnd: None,
            session_pre_drag: None,
            session_title: String::new(),
            view: DragZoneView {
                work_area: Rect::default(),
                zones: Vec::new(),
                slots: Vec::new(),
            },
            current_dpi: 96,
        })
    }

    pub fn overlay(&self) -> &DragOverlay {
        &self.overlay
    }

    pub fn set_theme(&mut self, theme: ThemeMode) {
        self.overlay.set_theme(theme);
    }

    pub fn update_config(&mut self, enabled: bool, modifier: DragModifier, gap_px: i32) {
        self.enabled = enabled;
        self.modifier = modifier;
        self.gap_px = gap_px;
        if !enabled && self.session_hwnd.is_some() {
            let _ = self.on_move_size_end(HWND::default());
        }
    }

    pub fn on_move_size_start(&mut self, hwnd: HWND) {
        if !self.enabled || self.session_hwnd.is_some() || hwnd.0.is_null() {
            return;
        }
        if !is_eligible_drag_window(hwnd) {
            return;
        }
        let Some(bounds) = window_visible_bounds(hwnd) else {
            return;
        };
        let primary_down = logical_primary_button_down();
        let maximized = unsafe { IsZoomed(hwnd).as_bool() };
        let start_mon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };

        self.session_hwnd = Some(hwnd);
        self.session_pre_drag = Some(PreDragSnapshot {
            bounds,
            normal_bounds: window_normal_bounds(hwnd),
            display_id: DisplayId(start_mon.0 as usize as u64),
            maximized,
        });
        self.session_title = read_window_title(hwnd);
        ESCAPE_SEEN.store(false, Ordering::Release);
        PRIMARY_RELEASE_SEEN.store(false, Ordering::Release);
        self.machine.start(primary_down, maximized, bounds);
        self.view = DragZoneView {
            work_area: Rect::default(),
            zones: Vec::new(),
            slots: Vec::new(),
        };

        if primary_down {
            self.install_ll_hooks();
        }
        unsafe {
            let _ = SetTimer(Some(self.host_hwnd), TIMER_DRAG_TICK, 16, None);
        }
    }

    pub fn on_tick(&mut self) {
        let Some(hwnd) = self.session_hwnd else {
            self.stop_timer();
            return;
        };
        if !unsafe { IsWindow(Some(hwnd)).as_bool() } {
            let _ = self.on_move_size_end(HWND::default());
            return;
        }

        if ESCAPE_SEEN.load(Ordering::Acquire) {
            self.machine.observe_cancel(true, false);
        }

        let Some(bounds) = window_visible_bounds(hwnd) else {
            return;
        };
        let mut pt = POINT::default();
        if unsafe { GetCursorPos(&mut pt) }.is_err() {
            return;
        }
        let pointer = Point::new(pt.x, pt.y);
        let (work_area, dpi) = monitor_work_and_dpi(pt);
        self.current_dpi = dpi;
        let scale = DpiScale::from_dpi(dpi);

        if work_area != self.view.work_area {
            let z =
                zones(work_area, self.machine.active_template(), self.gap_px).unwrap_or_default();
            let slots = compute_drag_thumb_slots(work_area, scale);
            self.view = DragZoneView {
                work_area,
                zones: z,
                slots,
            };
        }

        if self.machine.session_engaged()
            && self
                .machine
                .hover_template(pointer, &self.view.slots)
                .is_some()
        {
            self.view.zones = zones(
                self.view.work_area,
                self.machine.active_template(),
                self.gap_px,
            )
            .unwrap_or_default();
        }

        let primary_down = logical_primary_button_down();
        let modifier_held = is_modifier_held(self.modifier);
        self.machine
            .sample(modifier_held, primary_down, pointer, bounds, &self.view);

        if self.machine.session_engaged() {
            self.overlay.show_or_update(DragOverlayFrame {
                work_area: self.view.work_area,
                dpi,
                view: self.view.clone(),
                active_template: self.machine.active_template(),
                hit_zone: self.machine.hit_zone_index(),
                source_title: self.session_title.clone(),
                modifier_label: self.modifier.label().into(),
            });
        } else if self.overlay.is_visible() {
            self.overlay.hide();
        }
    }

    pub fn on_move_size_end(&mut self, hwnd: HWND) -> Option<DragDropRequest> {
        let session_hwnd = self.session_hwnd?;
        if !hwnd.0.is_null() && hwnd != session_hwnd {
            return None;
        }
        self.stop_timer();
        self.remove_ll_hooks();
        self.overlay.hide();

        if ESCAPE_SEEN.load(Ordering::Acquire) {
            self.machine.observe_cancel(true, false);
        }
        let primary_down_now = logical_primary_button_down();
        let release_seen = PRIMARY_RELEASE_SEEN.load(Ordering::Acquire) || !primary_down_now;
        let commit = self
            .machine
            .should_commit(&self.view, release_seen, primary_down_now);

        let title = std::mem::take(&mut self.session_title);
        let pre_drag = self.session_pre_drag.take();
        let gap_px = self.gap_px;
        let dpi = self.current_dpi;
        self.machine.end();
        self.session_hwnd = None;

        commit.map(|c| {
            let center = POINT {
                x: c.work_area.x + c.work_area.width / 2,
                y: c.work_area.y + c.work_area.height / 2,
            };
            let hmon = unsafe { MonitorFromPoint(center, MONITOR_DEFAULTTONEAREST) };
            DragDropRequest {
                window_id: WindowId(session_hwnd.0 as usize as u64),
                display_id: DisplayId(hmon.0 as usize as u64),
                work_area: c.work_area,
                commit: c,
                pre_drag,
                gap_px,
                dpi,
                window_title: title,
            }
        })
    }

    fn install_ll_hooks(&mut self) {
        self.remove_ll_hooks();
        let hmod = unsafe { GetModuleHandleW(None).ok() }.map(Into::into);
        match unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), hmod, 0) } {
            Ok(h) => self.keyboard_hook = Some(h),
            Err(err) => tracing::warn!("WH_KEYBOARD_LL hook failed: {err}"),
        }
        match unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(ll_mouse_proc), hmod, 0) } {
            Ok(h) => self.mouse_hook = Some(h),
            Err(err) => tracing::warn!("WH_MOUSE_LL hook failed: {err}"),
        }
    }

    fn remove_ll_hooks(&mut self) {
        if let Some(h) = self.keyboard_hook.take() {
            unsafe {
                let _ = UnhookWindowsHookEx(h);
            }
        }
        if let Some(h) = self.mouse_hook.take() {
            unsafe {
                let _ = UnhookWindowsHookEx(h);
            }
        }
    }

    fn stop_timer(&self) {
        unsafe {
            let _ = KillTimer(Some(self.host_hwnd), TIMER_DRAG_TICK);
        }
    }
}

impl Drop for DragMonitor {
    fn drop(&mut self) {
        self.stop_timer();
        self.remove_ll_hooks();
        self.overlay.hide();
        DRAG_HOST_HWND.store(0, Ordering::Release);
        if !self.event_hook.0.is_null() {
            unsafe {
                let _ = UnhookWinEvent(self.event_hook);
            }
        }
    }
}

fn is_modifier_held(expected: DragModifier) -> bool {
    let down = |vk: i32| (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0;
    let ctrl = down(VK_CONTROL.0 as i32);
    let alt = down(VK_MENU.0 as i32);
    let shift = down(VK_SHIFT.0 as i32);
    let win = down(VK_LWIN.0 as i32) || down(VK_RWIN.0 as i32);
    expected.matches_exact(ctrl, alt, shift, win)
}

fn is_eligible_drag_window(hwnd: HWND) -> bool {
    if !unsafe { IsWindow(Some(hwnd)).as_bool() } {
        return false;
    }
    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 || pid == std::process::id() {
        return false;
    }
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32;
    let ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    (style & WS_THICKFRAME.0) != 0 && (ex_style & WS_EX_TOOLWINDOW.0) == 0
}

fn window_visible_bounds(hwnd: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut rect as *mut RECT).cast::<c_void>(),
            size_of::<RECT>() as u32,
        )
    };
    if hr.is_ok() {
        return Some(rect_to_protocol(rect));
    }
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok() {
        Some(rect_to_protocol(rect))
    } else {
        None
    }
}

fn window_normal_bounds(hwnd: HWND) -> Option<Rect> {
    let mut wp = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    if unsafe { GetWindowPlacement(hwnd, &mut wp) }.is_ok() {
        Some(rect_to_protocol(wp.rcNormalPosition))
    } else {
        None
    }
}

fn read_window_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if len > 0 {
        String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())])
    } else {
        String::new()
    }
}

fn monitor_work_and_dpi(pt: POINT) -> (Rect, u32) {
    let hmon: HMONITOR = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let work = if unsafe { GetMonitorInfoW(hmon, &mut mi).as_bool() } {
        rect_to_protocol(mi.rcWork)
    } else {
        Rect::new(0, 0, 1920, 1040)
    };
    let mut dpi_x: u32 = 96;
    let mut dpi_y: u32 = 96;
    let dpi = if unsafe { GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }
        .is_ok()
        && dpi_x > 0
    {
        dpi_x
    } else {
        96
    };
    (work, dpi)
}

unsafe extern "system" fn drag_win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if id_object != OBJID_WINDOW.0 || id_child != 0 || hwnd.0.is_null() {
        return;
    }
    let host_raw = DRAG_HOST_HWND.load(Ordering::Acquire);
    if host_raw == 0 {
        return;
    }
    let host = HWND(host_raw as *mut c_void);
    let msg = match event {
        EVENT_SYSTEM_MOVESIZESTART => WM_APP_DRAG_START,
        EVENT_SYSTEM_MOVESIZEEND => WM_APP_DRAG_END,
        _ => return,
    };
    unsafe {
        let _ = PostMessageW(Some(host), msg, WPARAM(hwnd.0 as usize), LPARAM(0));
    }
}

unsafe extern "system" fn ll_keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && (wparam.0 as u32 == WM_KEYDOWN || wparam.0 as u32 == WM_SYSKEYDOWN) {
        let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if (kb.flags.0 & LLKHF_INJECTED.0) == 0 && kb.vkCode == VK_ESCAPE.0 as u32 {
            ESCAPE_SEEN.store(true, Ordering::Release);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn ll_mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = wparam.0 as u32;
        if msg == WM_LBUTTONUP || msg == WM_RBUTTONUP {
            PRIMARY_RELEASE_SEEN.store(true, Ordering::Release);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}
