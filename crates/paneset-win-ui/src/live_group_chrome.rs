use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use paneset_core::layout::MIN_PANE_WIDTH;
use paneset_core::live_group::{BPS_SCALE, apply_magnetic_detent};
use paneset_protocol::{LiveGroupInfo, LiveGroupSeam, Rect};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea;
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromRect, ValidateRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetCapture, MOD_NOREPEAT, RegisterHotKey, ReleaseCapture, SetCapture,
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, UnregisterHotKey, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, EVENT_OBJECT_DESTROY,
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MOVESIZEEND, GW_HWNDPREV, GWLP_USERDATA, GetCursorPos,
    GetForegroundWindow, GetWindow, GetWindowLongPtrW, HCURSOR, HWND_NOTOPMOST, HWND_TOP,
    HWND_TOPMOST, IDC_ARROW, IDC_SIZEWE, KillTimer, LoadCursorW, OBJID_WINDOW, PostMessageW,
    RegisterClassW, SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, WINEVENT_OUTOFCONTEXT,
    WM_CAPTURECHANGED, WM_CLOSE, WM_ERASEBKGND, WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::w;

#[cfg(not(feature = "panels-preview"))]
use crate::d2d::resolve_backdrop;
use crate::d2d::{DCompSurface, GraphicsContext, TextAlign, TextStyle, apply_window_backdrop};
use crate::layout_box::{DipRect, DpiScale};
use crate::state::{HitMap, HitTarget};
use crate::theme::{BackdropKind, Palette, ThemeMode};

#[cfg(feature = "panels-preview")]
mod panels;
#[cfg(feature = "panels-preview")]
use panels::{preview_seam, readout, render_badge, render_capsule, render_gutters, render_strips};
#[cfg(feature = "panels-preview")]
use windows::Win32::UI::WindowsAndMessaging::{
    HTCLIENT, HTTRANSPARENT, WM_CANCELMODE, WM_NCHITTEST, WS_EX_NOREDIRECTIONBITMAP,
};
const WM_MOUSELEAVE_MSG: u32 = 0x02A3;

pub const WM_APP_LIVEGROUP_SYNC: u32 = 0x8000 + 0x58;
pub const WM_APP_LIVEGROUP_ACTION: u32 = 0x8000 + 0x59;
pub const TIMER_LIVEGROUP_LIVENESS: usize = 73;
pub const TIMER_LIVEGROUP_PULSE: usize = 74;

const PERIMETER_CLASS: windows::core::PCWSTR = w!("PaneSetLiveGroupPerimeter");
const CAPSULE_CLASS: windows::core::PCWSTR = w!("PaneSetLiveGroupCapsule");
const GUTTER_CLASS: windows::core::PCWSTR = w!("PaneSetLiveGroupGutter");
const BADGE_CLASS: windows::core::PCWSTR = w!("PaneSetLiveGroupBadge");

#[cfg(not(feature = "panels-preview"))]
const STRIP_THICKNESS_PX: i32 = 12;
#[cfg(feature = "panels-preview")]
const CAPSULE_H_DIP: f32 = 48.;
#[cfg(not(feature = "panels-preview"))]
const CAPSULE_H_DIP: f32 = 36.0;
const BADGE_H_DIP: f32 = 38.0;
const MAX_GUTTERS: usize = 2;
const MAX_TRACKED_MEMBERS: usize = 8;
const CANCEL_RESIZE: i32 = 1;
const RESIZE_THROTTLE: Duration = Duration::from_millis(16);

static LG_HOST_HWND: AtomicIsize = AtomicIsize::new(0);
static LG_MEMBER_COUNT: AtomicUsize = AtomicUsize::new(0);
static LG_MEMBERS: [AtomicIsize; MAX_TRACKED_MEMBERS] = [
    AtomicIsize::new(0),
    AtomicIsize::new(0),
    AtomicIsize::new(0),
    AtomicIsize::new(0),
    AtomicIsize::new(0),
    AtomicIsize::new(0),
    AtomicIsize::new(0),
    AtomicIsize::new(0),
];

#[derive(Debug, Clone)]
pub enum LiveGroupAction {
    Resize {
        seam_index: usize,
        ratio_bps: u16,
        commit: bool,
    },
    Swap,
    Dissolve {
        restore: bool,
    },
    ToggleSyncScroll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StripSide {
    Top,
    Bottom,
    Left,
    Right,
}

struct StripWindow {
    hwnd: HWND,
    side: StripSide,
    surface: Option<DCompSurface>,
    rect: Rect,
}

struct GutterSlot {
    hwnd: HWND,
    seam_index: usize,
    surface: Option<DCompSurface>,
    rect: Rect,
    hovered: bool,
    dragging: bool,
    tracking_leave: bool,
    drag_start_bps: u16,
    preview_bps: u16,
    last_sent_bps: u16,
    last_sent_at: Option<Instant>,
}

struct ChromeInner {
    host_hwnd: HWND,
    action_queue: Rc<RefCell<VecDeque<LiveGroupAction>>>,
    graphics: Rc<GraphicsContext>,
    theme: ThemeMode,
    backdrop: BackdropKind,
    dpi: u32,
    group: Option<LiveGroupInfo>,
    strips: [StripWindow; 4],
    capsule_hwnd: HWND,
    capsule_surface: Option<DCompSurface>,
    capsule_rect: Rect,
    #[cfg(not(feature = "panels-preview"))]
    capsule_drag: Option<(i32, i32)>,
    #[cfg(feature = "panels-preview")]
    capsule_drag: Option<panels::Gesture>,
    capsule_moved: bool,
    capsule_hovered: Option<HitTarget>,
    capsule_mouse_inside: bool,
    capsule_tracking_leave: bool,
    capsule_hit_map: HitMap,
    gutters: [GutterSlot; MAX_GUTTERS],
    badge_hwnd: HWND,
    badge_surface: Option<DCompSurface>,
    badge_visible: bool,
    badge_rect: Rect,
    badge_text: String,
    badge_detent: Option<String>,
    last_badge_text: String,
    last_badge_detent: Option<String>,
    last_badge_x: i32,
    sync_pulse: bool,
    hook_fg: Option<HWINEVENTHOOK>,
    hook_destroy: Option<HWINEVENTHOOK>,
    hook_movesize: Option<HWINEVENTHOOK>,
}

/// Native Direct2D/DirectComposition Surface 2A (perimeter + capsule) and 2b (Vernier Gutter +
/// tabular pixel readout badge) chrome for an active LiveGroup.
pub struct LiveGroupChrome {
    inner: Box<RefCell<ChromeInner>>,
}

impl LiveGroupChrome {
    pub fn create(
        host_hwnd: HWND,
        graphics: Rc<GraphicsContext>,
        action_queue: Rc<RefCell<VecDeque<LiveGroupAction>>>,
        theme: ThemeMode,
    ) -> windows::core::Result<Self> {
        let hinstance = unsafe { GetModuleHandleW(None)? };
        let arrow = unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() };
        let size_we = unsafe { LoadCursorW(None, IDC_SIZEWE).unwrap_or_default() };

        register_class(hinstance.into(), PERIMETER_CLASS, perimeter_wnd_proc, arrow);
        register_class(hinstance.into(), CAPSULE_CLASS, capsule_wnd_proc, arrow);
        register_class(hinstance.into(), GUTTER_CLASS, gutter_wnd_proc, size_we);
        register_class(hinstance.into(), BADGE_CLASS, badge_wnd_proc, arrow);

        let ex_click_through = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
        let ex_interactive = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;

        #[cfg(feature = "panels-preview")]
        let (ex_click_through, ex_interactive) = (
            ex_click_through | WS_EX_NOREDIRECTIONBITMAP,
            ex_interactive | WS_EX_NOREDIRECTIONBITMAP,
        );

        let make_strip = |side: StripSide| -> windows::core::Result<StripWindow> {
            let hwnd = create_popup(
                hinstance.into(),
                host_hwnd,
                PERIMETER_CLASS,
                ex_click_through,
            )?;
            extend_transparent_frame(hwnd);
            Ok(StripWindow {
                hwnd,
                side,
                surface: None,
                rect: Rect::default(),
            })
        };

        let strips = [
            make_strip(StripSide::Top)?,
            make_strip(StripSide::Bottom)?,
            make_strip(StripSide::Left)?,
            make_strip(StripSide::Right)?,
        ];

        let capsule_hwnd =
            create_popup(hinstance.into(), host_hwnd, CAPSULE_CLASS, ex_interactive)?;
        let backdrop = apply_window_backdrop(capsule_hwnd, theme, resolve_backdrop());

        let gutter0 = create_popup(hinstance.into(), host_hwnd, GUTTER_CLASS, ex_interactive)?;
        extend_transparent_frame(gutter0);
        let gutter1 = create_popup(hinstance.into(), host_hwnd, GUTTER_CLASS, ex_interactive)?;
        extend_transparent_frame(gutter1);

        let badge_hwnd = create_popup(hinstance.into(), host_hwnd, BADGE_CLASS, ex_click_through)?;
        let _ = apply_window_backdrop(badge_hwnd, theme, resolve_backdrop());

        let dpi = unsafe { GetDpiForWindow(capsule_hwnd) }.max(96);
        let inner = Box::new(RefCell::new(ChromeInner {
            host_hwnd,
            action_queue,
            graphics,
            theme,
            backdrop,
            dpi,
            group: None,
            strips,
            capsule_hwnd,
            capsule_surface: None,
            capsule_rect: Rect::default(),
            capsule_drag: None,
            capsule_moved: false,
            capsule_hovered: None,
            capsule_mouse_inside: false,
            capsule_tracking_leave: false,
            capsule_hit_map: HitMap::default(),
            gutters: [
                GutterSlot {
                    hwnd: gutter0,
                    seam_index: 0,
                    surface: None,
                    rect: Rect::default(),
                    hovered: false,
                    dragging: false,
                    tracking_leave: false,
                    drag_start_bps: 5000,
                    preview_bps: 5000,
                    last_sent_bps: 5000,
                    last_sent_at: None,
                },
                GutterSlot {
                    hwnd: gutter1,
                    seam_index: 1,
                    surface: None,
                    rect: Rect::default(),
                    hovered: false,
                    dragging: false,
                    tracking_leave: false,
                    drag_start_bps: 6667,
                    preview_bps: 6667,
                    last_sent_bps: 6667,
                    last_sent_at: None,
                },
            ],
            badge_hwnd,
            badge_surface: None,
            badge_visible: false,
            badge_rect: Rect::default(),
            badge_text: String::new(),
            badge_detent: None,
            last_badge_text: String::new(),
            last_badge_detent: None,
            last_badge_x: 0,
            sync_pulse: false,
            hook_fg: None,
            hook_destroy: None,
            hook_movesize: None,
        }));

        let ptr = (&*inner as *const RefCell<ChromeInner>) as isize;
        {
            let borrowed = inner.borrow();
            for s in &borrowed.strips {
                unsafe { SetWindowLongPtrW(s.hwnd, GWLP_USERDATA, ptr) };
            }
            unsafe { SetWindowLongPtrW(borrowed.capsule_hwnd, GWLP_USERDATA, ptr) };
            for g in &borrowed.gutters {
                unsafe { SetWindowLongPtrW(g.hwnd, GWLP_USERDATA, ptr) };
            }
            unsafe { SetWindowLongPtrW(borrowed.badge_hwnd, GWLP_USERDATA, ptr) };
        }

        LG_HOST_HWND.store(host_hwnd.0 as isize, Ordering::Release);
        Ok(Self { inner })
    }

    pub fn owned_hwnds(&self) -> Vec<HWND> {
        let inner = self.inner.borrow();
        let mut out = Vec::with_capacity(8);
        for s in &inner.strips {
            out.push(s.hwnd);
        }
        out.push(inner.capsule_hwnd);
        for g in &inner.gutters {
            out.push(g.hwnd);
        }
        out.push(inner.badge_hwnd);
        out
    }

    pub fn is_active(&self) -> bool {
        self.inner.borrow().group.is_some()
    }

    pub fn active_group(&self) -> Option<LiveGroupInfo> {
        self.inner.borrow().group.clone()
    }

    pub fn set_theme(&self, theme: ThemeMode) {
        let mut inner = self.inner.borrow_mut();
        inner.theme = theme;
        inner.backdrop = apply_window_backdrop(inner.capsule_hwnd, theme, resolve_backdrop());
        let _ = apply_window_backdrop(inner.badge_hwnd, theme, resolve_backdrop());
        if inner.group.is_some() {
            render_all(&mut inner);
        }
    }

    pub fn sync(&self, group: Option<LiveGroupInfo>) {
        let mut inner = self.inner.borrow_mut();
        match group {
            Some(info) if info.member_ids.len() >= 2 => {
                if inner
                    .group
                    .as_ref()
                    .is_none_or(|g| g.id != info.id || g.work_area != info.work_area)
                {
                    for g in &mut inner.gutters {
                        if std::mem::take(&mut g.dragging) {
                            release_gutter(g.hwnd);
                        }
                    }
                    #[cfg(feature = "panels-preview")]
                    panels::cancel_gesture(&mut inner);
                    inner.capsule_moved = false;
                    inner.capsule_drag = None;
                }
                let was_active = inner.group.is_some();
                update_tracked_members(&info);
                if !was_active {
                    install_active_hooks(&mut inner);
                    unsafe {
                        let _ =
                            SetTimer(Some(inner.host_hwnd), TIMER_LIVEGROUP_LIVENESS, 1000, None);
                    }
                }
                inner.dpi = monitor_dpi_for_rect(info.work_area);
                inner.group = Some(info);
                layout_and_show(&mut inner);
            }
            _ => {
                hide_inner(&mut inner);
            }
        }
    }

    pub fn sync_fast_resize(&self, info: LiveGroupInfo) {
        let mut inner = self.inner.borrow_mut();
        inner.dpi = monitor_dpi_for_rect(info.work_area);
        let scale = DpiScale::from_dpi(inner.dpi);
        #[cfg(feature = "panels-preview")]
        {
            let (x, y) = panels::position(&info, inner.capsule_rect, inner.capsule_moved, scale);
            panels::move_capsule(&mut inner, x, y);
        }
        #[cfg(not(feature = "panels-preview"))]
        {
            let cap_x = compute_capsule_x(&info, inner.capsule_rect.width);
            let cap_y = compute_capsule_y(&info, scale.to_px_i32(CAPSULE_H_DIP));
            if !inner.capsule_moved
                && (cap_x != inner.capsule_rect.x || cap_y != inner.capsule_rect.y)
            {
                inner.capsule_rect.x = cap_x;
                inner.capsule_rect.y = cap_y;
                unsafe {
                    let _ = SetWindowPos(
                        inner.capsule_hwnd,
                        None,
                        cap_x,
                        cap_y,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
        }

        #[cfg(feature = "panels-preview")]
        let hit_w = panels::gutter_width(info.gap, scale);
        #[cfg(not(feature = "panels-preview"))]
        let hit_w = info.gap.max(12);
        for (idx, gutter) in inner.gutters.iter_mut().enumerate() {
            if !gutter.dragging
                && let Some(seam) = info.seams.get(idx)
            {
                let gx = seam.x - hit_w / 2;
                let gy = seam.y;
                if gx != gutter.rect.x || gy != gutter.rect.y {
                    gutter.rect.x = gx;
                    gutter.rect.y = gy;
                    unsafe {
                        let _ = SetWindowPos(
                            gutter.hwnd,
                            None,
                            gx,
                            gy,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                }
            }
        }
        inner.group = Some(info);
        #[cfg(feature = "panels-preview")]
        render_capsule(&mut inner);
    }

    pub fn anchor_above_leader(&self) {
        let inner = self.inner.borrow();
        anchor_z_order(&inner);
    }

    pub fn trigger_sync_pulse(&self) {
        let mut inner = self.inner.borrow_mut();
        let Some(first_seam) = inner.group.as_ref().map(|g| g.seams.first().cloned()) else {
            return;
        };
        #[cfg(feature = "panels-preview")]
        if inner.gutters.iter().any(|slot| slot.dragging) {
            return;
        }
        inner.sync_pulse = true;
        if let Some(seam) = first_seam {
            inner.badge_text = "同步滚动中".into();
            inner.badge_detent = None;
            show_badge_at_seam(&mut inner, &seam);
        }
        render_gutters(&mut inner);
        unsafe {
            let _ = SetTimer(Some(inner.host_hwnd), TIMER_LIVEGROUP_PULSE, 260, None);
        }
    }

    pub fn end_sync_pulse(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.sync_pulse = false;
        unsafe {
            let _ = KillTimer(Some(inner.host_hwnd), TIMER_LIVEGROUP_PULSE);
        }
        let any_dragging = inner.gutters.iter().any(|g| g.dragging);
        if !any_dragging {
            hide_badge(&mut inner);
        }
        if inner.group.is_some() {
            render_gutters(&mut inner);
        }
    }

    pub fn hide(&self) {
        let mut inner = self.inner.borrow_mut();
        hide_inner(&mut inner);
    }
}

impl Drop for LiveGroupChrome {
    fn drop(&mut self) {
        let mut inner = self.inner.borrow_mut();
        hide_inner(&mut inner);
        LG_HOST_HWND.store(0, Ordering::Release);
        for s in &inner.strips {
            unsafe {
                SetWindowLongPtrW(s.hwnd, GWLP_USERDATA, 0);
                let _ = DestroyWindow(s.hwnd);
            }
        }
        unsafe {
            SetWindowLongPtrW(inner.capsule_hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(inner.capsule_hwnd);
        }
        for g in &inner.gutters {
            unsafe {
                SetWindowLongPtrW(g.hwnd, GWLP_USERDATA, 0);
                let _ = DestroyWindow(g.hwnd);
            }
        }
        unsafe {
            SetWindowLongPtrW(inner.badge_hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(inner.badge_hwnd);
        }
    }
}

fn register_class(
    hinstance: windows::Win32::Foundation::HINSTANCE,
    class_name: windows::core::PCWSTR,
    wnd_proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    cursor: HCURSOR,
) {
    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance,
        hCursor: cursor,
        lpszClassName: class_name,
        ..Default::default()
    };
    unsafe {
        let _ = RegisterClassW(&wc);
    }
}

fn create_popup(
    hinstance: windows::Win32::Foundation::HINSTANCE,
    host_hwnd: HWND,
    class_name: windows::core::PCWSTR,
    ex_style: windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE,
) -> windows::core::Result<HWND> {
    unsafe {
        CreateWindowExW(
            ex_style,
            class_name,
            w!("PaneSet LiveGroup"),
            WS_POPUP,
            0,
            0,
            16,
            16,
            Some(host_hwnd),
            None,
            Some(hinstance),
            None,
        )
    }
}

#[cfg(feature = "panels-preview")]
fn resolve_backdrop() -> BackdropKind {
    BackdropKind::SolidFallback
}

fn extend_transparent_frame(hwnd: HWND) {
    let margins = MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    unsafe {
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }
}

fn monitor_dpi_for_rect(rect: Rect) -> u32 {
    let win_rect = windows::Win32::Foundation::RECT {
        left: rect.x,
        top: rect.y,
        right: rect.x + rect.width,
        bottom: rect.y + rect.height,
    };
    let hmon = unsafe { MonitorFromRect(&win_rect, MONITOR_DEFAULTTONEAREST) };
    let mut dpi_x: u32 = 96;
    let mut dpi_y: u32 = 96;
    if unsafe { GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }.is_ok()
        && dpi_x >= 96
    {
        dpi_x
    } else {
        96
    }
}

fn update_tracked_members(info: &LiveGroupInfo) {
    let count = info.member_ids.len().min(MAX_TRACKED_MEMBERS);
    for (idx, slot) in LG_MEMBERS.iter().enumerate() {
        let val = info
            .member_ids
            .get(idx)
            .map(|id| id.0 as usize as isize)
            .unwrap_or(0);
        slot.store(val, Ordering::Release);
    }
    LG_MEMBER_COUNT.store(count, Ordering::Release);
}

fn clear_tracked_members() {
    LG_MEMBER_COUNT.store(0, Ordering::Release);
    for slot in &LG_MEMBERS {
        slot.store(0, Ordering::Release);
    }
}

fn install_active_hooks(inner: &mut ChromeInner) {
    let flags = WINEVENT_OUTOFCONTEXT;
    if inner.hook_fg.is_none() {
        let h = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(live_group_win_event_proc),
                0,
                0,
                flags,
            )
        };
        if !h.0.is_null() {
            inner.hook_fg = Some(h);
        }
    }
    if inner.hook_destroy.is_none() {
        let h = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_DESTROY,
                EVENT_OBJECT_DESTROY,
                None,
                Some(live_group_win_event_proc),
                0,
                0,
                flags,
            )
        };
        if !h.0.is_null() {
            inner.hook_destroy = Some(h);
        }
    }
    if inner.hook_movesize.is_none() {
        let h = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_MOVESIZEEND,
                EVENT_SYSTEM_MOVESIZEEND,
                None,
                Some(live_group_win_event_proc),
                0,
                0,
                flags,
            )
        };
        if !h.0.is_null() {
            inner.hook_movesize = Some(h);
        }
    }
}

fn uninstall_active_hooks(inner: &mut ChromeInner) {
    if let Some(h) = inner.hook_fg.take() {
        unsafe {
            let _ = UnhookWinEvent(h);
        }
    }
    if let Some(h) = inner.hook_destroy.take() {
        unsafe {
            let _ = UnhookWinEvent(h);
        }
    }
    if let Some(h) = inner.hook_movesize.take() {
        unsafe {
            let _ = UnhookWinEvent(h);
        }
    }
}

unsafe extern "system" fn live_group_win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if hwnd.0.is_null() || id_object != OBJID_WINDOW.0 || id_child != 0 {
        return;
    }
    let count = LG_MEMBER_COUNT.load(Ordering::Acquire);
    if count == 0 {
        return;
    }
    let raw = hwnd.0 as isize;
    let is_member = (0..count).any(|i| LG_MEMBERS[i].load(Ordering::Relaxed) == raw);
    if event == EVENT_SYSTEM_FOREGROUND || is_member {
        let host = LG_HOST_HWND.load(Ordering::Acquire);
        if host != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(host as *mut _)),
                    WM_APP_LIVEGROUP_SYNC,
                    WPARAM(event as usize),
                    LPARAM(raw),
                );
            }
        }
    }
}

fn hide_inner(inner: &mut ChromeInner) {
    clear_tracked_members();
    uninstall_active_hooks(inner);
    unsafe {
        let _ = KillTimer(Some(inner.host_hwnd), TIMER_LIVEGROUP_LIVENESS);
        let _ = KillTimer(Some(inner.host_hwnd), TIMER_LIVEGROUP_PULSE);
    }
    #[cfg(feature = "panels-preview")]
    panels::cancel_gesture(inner);
    inner.group = None;
    inner.sync_pulse = false;
    inner.capsule_hovered = None;
    inner.capsule_mouse_inside = false;
    inner.capsule_hit_map.clear();

    for s in &mut inner.strips {
        unsafe {
            let _ = ShowWindow(s.hwnd, SW_HIDE);
        }
        s.surface = None;
    }
    unsafe {
        let _ = ShowWindow(inner.capsule_hwnd, SW_HIDE);
    }
    inner.capsule_surface = None;

    for g in &mut inner.gutters {
        g.hovered = false;
        if std::mem::take(&mut g.dragging) {
            release_gutter(g.hwnd);
        }
        unsafe {
            let _ = ShowWindow(g.hwnd, SW_HIDE);
        }
        g.surface = None;
    }
    hide_badge(inner);
    inner.graphics.trim();
}

fn hide_badge(inner: &mut ChromeInner) {
    if !inner.badge_visible && inner.badge_surface.is_none() {
        return;
    }
    inner.badge_visible = false;
    inner.last_badge_text.clear();
    inner.last_badge_detent = None;
    unsafe {
        let _ = ShowWindow(inner.badge_hwnd, SW_HIDE);
    }
    inner.badge_surface = None;
}

fn ensure_surface(
    slot: &mut Option<DCompSurface>,
    graphics: &GraphicsContext,
    hwnd: HWND,
    w: i32,
    h: i32,
    dpi: u32,
) {
    let wu = w.max(1) as u32;
    let hu = h.max(1) as u32;
    match slot {
        Some(surface) => {
            if surface.resize(wu, hu, dpi).is_err() {
                *slot = DCompSurface::new(graphics, hwnd, wu, hu, dpi).ok();
            }
        }
        None => {
            *slot = DCompSurface::new(graphics, hwnd, wu, hu, dpi).ok();
        }
    }
}

fn layout_and_show(inner: &mut ChromeInner) {
    let Some(group) = inner.group.clone() else {
        return;
    };
    let dpi = inner.dpi;
    let scale = DpiScale::from_dpi(dpi);
    let bbox = group.bounding_box;
    #[cfg(not(feature = "panels-preview"))]
    let (pad, t) = (4, STRIP_THICKNESS_PX);
    #[cfg(feature = "panels-preview")]
    let (pad, t) = (0, scale.to_px_i32(12.));

    let outer_x = bbox.x - pad;
    let outer_y = bbox.y - pad;
    let outer_w = bbox.width + pad * 2;
    let outer_h = bbox.height + pad * 2;

    let strip_rects = [
        Rect::new(outer_x, outer_y, outer_w.max(1), t),
        Rect::new(outer_x, outer_y + outer_h - t, outer_w.max(1), t),
        Rect::new(outer_x, outer_y + t, t, (outer_h - t * 2).max(1)),
        Rect::new(
            outer_x + outer_w - t,
            outer_y + t,
            t,
            (outer_h - t * 2).max(1),
        ),
    ];

    let graphics = Rc::clone(&inner.graphics);
    for (strip, rect) in inner.strips.iter_mut().zip(strip_rects) {
        strip.rect = rect;
        ensure_surface(
            &mut strip.surface,
            &graphics,
            strip.hwnd,
            rect.width,
            rect.height,
            dpi,
        );
    }

    let cap_h_px = scale.to_px_i32(CAPSULE_H_DIP);
    #[cfg(not(feature = "panels-preview"))]
    let cap_w_px = scale.to_px_i32(224.).min(group.work_area.width - 16);
    #[cfg(feature = "panels-preview")]
    let cap_w_px = scale
        .to_px_i32(if group.work_area.width < scale.to_px_i32(640.) {
            192.
        } else {
            252.
        })
        .min(group.work_area.width)
        .max(1);
    let bar = Rect {
        width: cap_w_px,
        height: cap_h_px,
        ..inner.capsule_rect
    };
    #[cfg(feature = "panels-preview")]
    let (x, y) = panels::position(&group, bar, inner.capsule_moved, scale);
    #[cfg(not(feature = "panels-preview"))]
    let (x, y) = if inner.capsule_moved {
        (bar.x, bar.y)
    } else {
        (
            compute_capsule_x(&group, cap_w_px),
            compute_capsule_y(&group, cap_h_px),
        )
    };
    inner.capsule_rect = Rect { x, y, ..bar };
    ensure_surface(
        &mut inner.capsule_surface,
        &graphics,
        inner.capsule_hwnd,
        cap_w_px,
        cap_h_px,
        dpi,
    );

    // Vernier Gutters (1 per vertical seam, max 2)
    #[cfg(feature = "panels-preview")]
    let hit_w = panels::gutter_width(group.gap, scale);
    #[cfg(not(feature = "panels-preview"))]
    let hit_w = group.gap.max(12);
    for (idx, gutter) in inner.gutters.iter_mut().enumerate() {
        if let Some(seam) = group.seams.get(idx) {
            let gx = seam.x - hit_w / 2;
            let gy = seam.y;
            let gh = seam.height.max(1);
            gutter.rect = Rect::new(gx, gy, hit_w, gh);
            ensure_surface(&mut gutter.surface, &graphics, gutter.hwnd, hit_w, gh, dpi);
        } else {
            gutter.hovered = false;
            if std::mem::take(&mut gutter.dragging) {
                release_gutter(gutter.hwnd);
            }
            gutter.surface = None;
            unsafe {
                let _ = ShowWindow(gutter.hwnd, SW_HIDE);
            }
        }
    }

    render_all(inner);

    // Position all active windows without activation and anchor Z-order above group leader.
    let insert_after = resolve_z_insert_after(inner, &group);
    for (idx, gutter) in inner.gutters.iter().enumerate() {
        if idx < group.seams.len() {
            position_window(gutter.hwnd, insert_after, gutter.rect);
        }
    }
    for strip in &inner.strips {
        position_window(strip.hwnd, insert_after, strip.rect);
    }
    #[cfg(feature = "panels-preview")]
    if inner.badge_visible {
        position_window(inner.badge_hwnd, insert_after, inner.badge_rect);
    }
    position_window(inner.capsule_hwnd, insert_after, inner.capsule_rect);
}

fn is_own_chrome_hwnd(inner: &ChromeInner, hwnd: HWND) -> bool {
    hwnd == inner.capsule_hwnd
        || hwnd == inner.badge_hwnd
        || inner.strips.iter().any(|s| s.hwnd == hwnd)
        || inner.gutters.iter().any(|g| g.hwnd == hwnd)
}

fn resolve_z_insert_after(inner: &ChromeInner, group: &LiveGroupInfo) -> HWND {
    let fg = unsafe { GetForegroundWindow() };
    let fg_is_member = group
        .member_ids
        .iter()
        .any(|id| (id.0 as usize as isize) == (fg.0 as isize));
    // 前台应用切换时会把成员提到普通浮层之上，离开活组后立即恢复普通层级。
    if fg_is_member {
        return HWND_TOPMOST;
    }
    let leader_hwnd = group
        .member_ids
        .first()
        .map(|id| HWND(id.0 as usize as *mut _))
        .unwrap_or_default();
    if leader_hwnd.0.is_null() {
        return HWND_NOTOPMOST;
    }
    let mut prev = unsafe { GetWindow(leader_hwnd, GW_HWNDPREV) }.unwrap_or_default();
    for _ in 0..16 {
        if prev.0.is_null() {
            return HWND_NOTOPMOST;
        }
        if !is_own_chrome_hwnd(inner, prev) {
            use windows::Win32::UI::WindowsAndMessaging::{GWL_EXSTYLE, WS_EX_TOPMOST};
            if unsafe { GetWindowLongPtrW(prev, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0 != 0 {
                return HWND_NOTOPMOST;
            }
            return prev;
        }
        prev = unsafe { GetWindow(prev, GW_HWNDPREV) }.unwrap_or_default();
    }
    HWND_NOTOPMOST
}

fn position_window(hwnd: HWND, insert_after: HWND, rect: Rect) {
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(insert_after),
            rect.x,
            rect.y,
            rect.width.max(1),
            rect.height.max(1),
            SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
    }
}

fn anchor_z_order(inner: &ChromeInner) {
    let Some(group) = inner.group.as_ref() else {
        return;
    };
    let insert_after = resolve_z_insert_after(inner, group);
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    unsafe {
        #[cfg(not(feature = "panels-preview"))]
        if inner.badge_visible {
            let _ = SetWindowPos(inner.badge_hwnd, Some(insert_after), 0, 0, 0, 0, flags);
        }
        for (idx, gutter) in inner.gutters.iter().enumerate() {
            if idx < group.seams.len() {
                let _ = SetWindowPos(gutter.hwnd, Some(insert_after), 0, 0, 0, 0, flags);
            }
        }
        for strip in &inner.strips {
            let _ = SetWindowPos(strip.hwnd, Some(insert_after), 0, 0, 0, 0, flags);
        }
        #[cfg(feature = "panels-preview")]
        if inner.badge_visible {
            let _ = SetWindowPos(inner.badge_hwnd, Some(insert_after), 0, 0, 0, 0, flags);
        }
        let _ = SetWindowPos(inner.capsule_hwnd, Some(insert_after), 0, 0, 0, 0, flags);
    }
}

#[cfg(not(feature = "panels-preview"))]
fn compute_capsule_x(group: &LiveGroupInfo, cap_w_px: i32) -> i32 {
    let bbox = group.bounding_box;
    let anchor_x = group
        .seams
        .first()
        .map(|s| s.x)
        .unwrap_or(bbox.x + bbox.width / 2);
    (anchor_x - cap_w_px / 2).clamp(
        group.work_area.x + 8,
        (group.work_area.x + group.work_area.width - cap_w_px - 8).max(group.work_area.x + 8),
    )
}

#[cfg(not(feature = "panels-preview"))]
fn compute_capsule_y(group: &LiveGroupInfo, cap_h_px: i32) -> i32 {
    if group.bounding_box.y - group.work_area.y >= cap_h_px + 8 {
        group.bounding_box.y - cap_h_px - 6
    } else if group.member_ids.iter().any(|id| {
        let mut class = [0u16; 64];
        let len = unsafe {
            windows::Win32::UI::WindowsAndMessaging::GetClassNameW(HWND(id.0 as *mut _), &mut class)
        };
        class[..len as usize]
            .iter()
            .copied()
            .eq("Chrome_WidgetWin_1".encode_utf16())
    }) {
        // 浏览器顶部保留给标签页、窗口按钮与地址栏。
        group.work_area.y + (group.work_area.height - cap_h_px - 6).max(0)
    } else {
        group.work_area.y + 6
    }
}

fn render_all(inner: &mut ChromeInner) {
    render_strips(inner);
    render_capsule(inner);
    render_gutters(inner);
    if inner.badge_visible {
        render_badge(inner);
    }
}

#[cfg(not(feature = "panels-preview"))]
fn render_strips(inner: &mut ChromeInner) {
    let pal = Palette::for_mode(inner.theme)
        .with_transparency(inner.graphics.transparency.get(), inner.backdrop);
    let resizing = inner.gutters.iter().any(|g| g.dragging);
    let line_color = if resizing {
        pal.accent
    } else {
        pal.accent_ring
    };
    let tick_color = pal.accent;
    let graphics = Rc::clone(&inner.graphics);

    for strip in &mut inner.strips {
        let side = strip.side;
        let Some(surface) = strip.surface.as_mut() else {
            continue;
        };
        let _ = surface.render(&graphics, |p| {
            let b = p.bounds_dip;
            let stroke = (p.one_px() * 1.5).max(1.5);
            let tick = (p.one_px() * 2.0).max(2.0);
            let tick_len = 9.0;
            match side {
                StripSide::Top => {
                    p.draw_line(1.0, 2.0, b.w - 1.0, 2.0, stroke, line_color);
                    // Top-left & top-right viewfinder ticks
                    p.draw_line(1.0, 2.0, 1.0 + tick_len, 2.0, tick, tick_color);
                    p.draw_line(2.0, 1.0, 2.0, 1.0 + tick_len, tick, tick_color);
                    p.draw_line(b.w - 1.0 - tick_len, 2.0, b.w - 1.0, 2.0, tick, tick_color);
                    p.draw_line(b.w - 2.0, 1.0, b.w - 2.0, 1.0 + tick_len, tick, tick_color);
                }
                StripSide::Bottom => {
                    let y = b.h - 2.0;
                    p.draw_line(1.0, y, b.w - 1.0, y, stroke, line_color);
                    p.draw_line(1.0, y, 1.0 + tick_len, y, tick, tick_color);
                    p.draw_line(2.0, y, 2.0, y - tick_len, tick, tick_color);
                    p.draw_line(b.w - 1.0 - tick_len, y, b.w - 1.0, y, tick, tick_color);
                    p.draw_line(b.w - 2.0, y, b.w - 2.0, y - tick_len, tick, tick_color);
                }
                StripSide::Left => {
                    p.draw_line(2.0, 0.0, 2.0, b.h, stroke, line_color);
                }
                StripSide::Right => {
                    let x = b.w - 2.0;
                    p.draw_line(x, 0.0, x, b.h, stroke, line_color);
                }
            }
        });
    }
}

#[cfg(not(feature = "panels-preview"))]
fn render_capsule(inner: &mut ChromeInner) {
    let Some(group) = inner.group.as_ref() else {
        return;
    };
    let Some(surface) = inner.capsule_surface.as_mut() else {
        return;
    };
    let pal = Palette::for_mode(inner.theme)
        .with_transparency(inner.graphics.transparency.get(), inner.backdrop);
    let backdrop = inner.backdrop;
    let hovered = inner.capsule_hovered;
    let mouse_inside = inner.capsule_mouse_inside;
    let sync_on = group.sync_scroll;
    let sync_eligible = group.sync_scroll_eligible;
    let graphics = Rc::clone(&inner.graphics);
    let count = group.member_ids.len();
    let hit_map = &mut inner.capsule_hit_map;
    hit_map.clear();

    let _ = surface.render(&graphics, |p| {
        let b = p.bounds_dip;
        let base_bg = match backdrop {
            BackdropKind::SolidFallback => pal.hud_bg_solid,
            _ => pal.hud_bg_translucent,
        };
        #[cfg(feature = "paper-ui")]
        let base_bg = pal.rail_bg.with_alpha(base_bg.a);
        let bg = if mouse_inside
            || graphics.transparency.get().is_some()
            || backdrop == BackdropKind::SolidFallback
        {
            base_bg
        } else {
            base_bg.with_alpha((base_bg.a * 0.86).max(0.76))
        };
        let radius = b.h * 0.5;
        let shell = b.inset(0.5, 0.5);
        p.fill_rounded_rect(shell, radius, bg);
        p.stroke_rounded_rect(
            shell,
            radius,
            p.one_px(),
            if mouse_inside {
                pal.accent_ring
            } else {
                pal.border_strong
            },
        );
        p.draw_line(
            shell.x + radius,
            shell.y + p.one_px(),
            shell.right() - radius,
            shell.y + p.one_px(),
            p.one_px(),
            pal.rim,
        );

        for col in 0..2 {
            for row in 0..3 {
                p.fill_rounded_rect(
                    DipRect::new(13. + col as f32 * 5., 12. + row as f32 * 5., 2.5, 2.5),
                    1.25,
                    pal.ink_secondary,
                )
            }
        }
        let hint = match hovered {
            Some(HitTarget::LiveGroupSyncScroll) => {
                if !sync_eligible {
                    "暂不支持".into()
                } else if sync_on {
                    "关闭同步".into()
                } else {
                    "同步滚动".into()
                }
            }
            Some(HitTarget::LiveGroupSwap) => "交换位置".into(),
            Some(HitTarget::LiveGroupDissolve) => "解散并恢复".into(),
            _ => format!("{count} 个窗口"),
        };
        let start = b.w - 108.;
        p.draw_text(
            &hint,
            DipRect::new(24., 0., start - 32., b.h),
            TextStyle::Small,
            pal.ink_primary,
            TextAlign::Center,
            true,
        );
        p.draw_line(
            start - 6.,
            9.,
            start - 6.,
            b.h - 9.,
            p.one_px(),
            pal.border_strong,
        );
        for (index, target) in [
            HitTarget::LiveGroupSyncScroll,
            HitTarget::LiveGroupSwap,
            HitTarget::LiveGroupDissolve,
        ]
        .into_iter()
        .enumerate()
        {
            let r = DipRect::new(start + index as f32 * 34., 3., 30., b.h - 6.);
            let active = index == 0 && sync_on;
            if hovered == Some(target) {
                let highlight = p.motion.rect(crate::motion::Track::Hover, r);
                p.fill_rounded_rect(highlight, 15., pal.elevated_hover);
            }
            if active {
                p.fill_rounded_rect(r, 15., pal.accent_soft)
            }
            let ink = if active {
                pal.accent
            } else if index == 0 && !sync_eligible {
                pal.ink_tertiary
            } else {
                pal.ink_primary
            };
            let glyph = r.inset_all(7.);
            match index {
                0 => p.draw_icon_link(glyph, ink),
                1 => p.draw_icon_swap(glyph, ink),
                _ => p.draw_icon_close(glyph, ink),
            }
            hit_map.push(r, target);
        }
    });
}
#[cfg(not(feature = "panels-preview"))]
fn render_gutters(inner: &mut ChromeInner) {
    let Some(group) = inner.group.as_ref() else {
        return;
    };
    let pal = Palette::for_mode(inner.theme)
        .with_transparency(inner.graphics.transparency.get(), inner.backdrop);
    let sync_pulse = inner.sync_pulse;
    let graphics = Rc::clone(&inner.graphics);

    for (idx, gutter) in inner.gutters.iter_mut().enumerate() {
        if idx >= group.seams.len() {
            continue;
        }
        let Some(surface) = gutter.surface.as_mut() else {
            continue;
        };
        let active = gutter.hovered || gutter.dragging || sync_pulse;
        let _ = surface.render(&graphics, |p| {
            let b = p.bounds_dip;
            let spine_w = if active { 4.5 } else { 2.5 };
            let inset_y = 14.0_f32.min(b.h * 0.2);
            let spine = DipRect::new(
                (b.w - spine_w) * 0.5,
                inset_y,
                spine_w,
                (b.h - inset_y * 2.0).max(8.0),
            );
            if active {
                let glow = DipRect::new(
                    (b.w - 8.0) * 0.5,
                    inset_y,
                    8.0,
                    (b.h - inset_y * 2.0).max(8.0),
                );
                p.fill_rounded_rect(glow, 4.0, pal.accent.with_alpha(0.24));
                p.fill_rounded_rect(spine, spine_w * 0.5, pal.accent);
            } else {
                p.fill_rounded_rect(spine, spine_w * 0.5, pal.accent_ring.with_alpha(0.45));
            }
        });
    }
}

fn show_badge_at_seam(inner: &mut ChromeInner, seam: &LiveGroupSeam) {
    let scale = DpiScale::from_dpi(inner.dpi);
    let text_w = inner
        .graphics
        .measure_text_width(&inner.badge_text, TextStyle::SmallMedium, 320.0)
        .ceil();
    let detent_w = inner
        .badge_detent
        .as_deref()
        .map(|d| {
            inner
                .graphics
                .measure_text_width(d, TextStyle::Caption, 140.0)
                .ceil()
                + 20.0
        })
        .unwrap_or(0.0);
    let badge_w_dip = (text_w + detent_w + 30.0).max(120.0);
    let badge_w_px = scale.to_px_i32(badge_w_dip);
    let badge_h_px = scale.to_px_i32(BADGE_H_DIP);
    #[cfg(feature = "panels-preview")]
    let badge_w_px = inner
        .group
        .as_ref()
        .map_or(badge_w_px, |group| badge_w_px.min(group.work_area.width));
    let bx = seam.x - badge_w_px / 2;
    let by = seam.y + (seam.height - badge_h_px) / 2;
    #[cfg(feature = "panels-preview")]
    let (bx, by) = panels::badge_position(inner, bx, by, badge_w_px, badge_h_px);
    let next_rect = Rect::new(bx, by, badge_w_px, badge_h_px);

    let needs_repaint = !inner.badge_visible
        || inner.badge_text != inner.last_badge_text
        || inner.badge_detent != inner.last_badge_detent
        || inner.badge_rect.width != next_rect.width
        || inner.badge_rect.height != next_rect.height;

    if !needs_repaint {
        let moved = (seam.x - inner.last_badge_x).abs() >= 1;
        #[cfg(feature = "panels-preview")]
        let moved = moved || inner.badge_rect != next_rect;
        if moved {
            inner.badge_rect = next_rect;
            inner.last_badge_x = seam.x;
            unsafe {
                let _ = SetWindowPos(
                    inner.badge_hwnd,
                    None,
                    bx,
                    by,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
        return;
    }

    let graphics = Rc::clone(&inner.graphics);
    ensure_surface(
        &mut inner.badge_surface,
        &graphics,
        inner.badge_hwnd,
        badge_w_px,
        badge_h_px,
        inner.dpi,
    );
    inner.badge_visible = true;
    inner.badge_rect = next_rect;
    inner.last_badge_text = inner.badge_text.clone();
    inner.last_badge_detent = inner.badge_detent.clone();
    inner.last_badge_x = seam.x;
    render_badge(inner);
    let insert_after = inner
        .group
        .as_ref()
        .map(|g| resolve_z_insert_after(inner, g))
        .unwrap_or(HWND_TOP);
    position_window(inner.badge_hwnd, insert_after, next_rect);
}

#[cfg(not(feature = "panels-preview"))]
fn render_badge(inner: &mut ChromeInner) {
    let Some(surface) = inner.badge_surface.as_mut() else {
        return;
    };
    let pal = Palette::for_mode(inner.theme)
        .with_transparency(inner.graphics.transparency.get(), inner.backdrop);
    let backdrop = inner.backdrop;
    let text = inner.badge_text.clone();
    let detent = inner.badge_detent.clone();
    let graphics = Rc::clone(&inner.graphics);

    let _ = surface.render(&graphics, |p| {
        let b = p.bounds_dip;
        let base_bg = match backdrop {
            BackdropKind::SolidFallback => pal.hud_bg_solid,
            _ => pal.hud_bg_translucent,
        };
        let shell = b.inset(0.5, 0.5);
        let radius = b.h * 0.5;
        p.fill_rounded_rect(shell, radius, base_bg);
        p.stroke_rounded_rect(shell, radius, p.one_px(), pal.accent_ring);
        p.draw_line(
            shell.x + radius,
            shell.y + p.one_px(),
            shell.right() - radius,
            shell.y + p.one_px(),
            p.one_px(),
            pal.rim,
        );
        if let Some(tag) = detent.as_deref() {
            let tag_w = p.measure_text_width(tag, TextStyle::Caption, 140.0).ceil() + 14.0;
            let main_rect = DipRect::new(12.0, 0.0, (b.w - tag_w - 22.0).max(40.0), b.h);
            p.draw_text_tabular(
                &text,
                main_rect,
                TextStyle::SmallMedium,
                pal.ink_primary,
                TextAlign::Left,
                true,
            );
            let pill = DipRect::new(b.w - tag_w - 6.0, 5.0, tag_w, b.h - 10.0);
            p.fill_rounded_rect(pill, (b.h - 10.0) * 0.5, pal.accent_soft);
            p.draw_text(
                tag,
                pill,
                TextStyle::Caption,
                pal.accent,
                TextAlign::Center,
                true,
            );
        } else {
            p.draw_text_tabular(
                &text,
                b.inset(12.0, 0.0),
                TextStyle::SmallMedium,
                pal.ink_primary,
                TextAlign::Center,
                true,
            );
        }
    });
}

fn dispatch_action(inner: &ChromeInner, action: LiveGroupAction) {
    inner.action_queue.borrow_mut().push_back(action);
    unsafe {
        let _ = PostMessageW(
            Some(inner.host_hwnd),
            WM_APP_LIVEGROUP_ACTION,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

#[cfg(not(feature = "panels-preview"))]
fn preview_seam(group: &LiveGroupInfo, slot_idx: usize, x: i32) -> Option<LiveGroupSeam> {
    let mut seam = group.seams.get(slot_idx)?.clone();
    let work = group.work_area;
    let raw_bps = if work.width > 0 {
        let rel = (x - work.x).clamp(0, work.width) as u64;
        ((rel * BPS_SCALE as u64) / work.width as u64) as u16
    } else {
        5000
    };

    let avail = (work.width - group.gap * group.seams.len() as i32).max(1);
    let min_b =
        ((MIN_PANE_WIDTH as u64 * BPS_SCALE as u64).div_ceil(avail as u64)).clamp(1, 4999) as u16;
    let max_b = (BPS_SCALE as u16).saturating_sub(min_b);
    let (snapped, detent) = apply_magnetic_detent(raw_bps, min_b, max_b);
    seam.x = work.x + ((work.width as i64 * snapped as i64) / 10000) as i32;
    seam.ratio_bps = snapped;
    seam.detent_label = detent.map(String::from);
    Some(seam)
}

#[cfg(not(feature = "panels-preview"))]
fn readout(group: &LiveGroupInfo, seam: &LiveGroupSeam) -> String {
    let (work_area_w, gap, seam_count, ratio_bps) = (
        group.work_area.width,
        group.gap,
        group.seams.len(),
        seam.ratio_bps,
    );
    let pct_l = ((ratio_bps as u32 + 50) / 100).clamp(1, 99);
    let pct_r = 100 - pct_l;
    let avail = (work_area_w - gap * seam_count as i32).max(1);
    let px_l = ((avail as i64 * ratio_bps as i64 + 5000) / 10000) as i32;
    let px_r = (avail - px_l).max(0);
    format!("{pct_l} : {pct_r}     {px_l} · {px_r} px")
}

unsafe extern "system" fn perimeter_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        #[cfg(feature = "panels-preview")]
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            unsafe {
                let _ = ValidateRect(Some(hwnd), None);
            }
            LRESULT(0)
        }
        WM_CLOSE => LRESULT(0),
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe extern "system" fn badge_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        #[cfg(feature = "panels-preview")]
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            unsafe {
                let _ = ValidateRect(Some(hwnd), None);
            }
            LRESULT(0)
        }
        WM_CLOSE => LRESULT(0),
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe extern "system" fn capsule_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<ChromeInner>;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let cell = unsafe { &*ptr };

    match msg {
        #[cfg(feature = "panels-preview")]
        WM_NCHITTEST => {
            let Ok(inner) = cell.try_borrow() else {
                return LRESULT(HTTRANSPARENT as isize);
            };
            let r = inner.capsule_rect;
            let x = (lparam.0 as i16 as i32) - r.x;
            let y = ((lparam.0 >> 16) as i16 as i32) - r.y;
            LRESULT(if panels::contains(&inner, x, y) {
                HTCLIENT as i32
            } else {
                HTTRANSPARENT
            } as isize)
        }
        WM_ERASEBKGND => LRESULT(1),
        windows::Win32::UI::WindowsAndMessaging::WM_TIMER if wparam.0 == crate::motion::TIMER => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                render_capsule(&mut inner)
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let capture = if let Ok(mut inner) = cell.try_borrow_mut() {
                let x = (lparam.0 as i32 & 0xffff) as i16 as i32;
                let y = ((lparam.0 as i32 >> 16) & 0xffff) as i16 as i32;
                #[cfg(feature = "panels-preview")]
                {
                    inner.capsule_drag = panels::gesture(&inner, x, y);
                    inner.capsule_hovered = match inner.capsule_drag {
                        Some(panels::Gesture::Press(target)) => Some(target),
                        _ => None,
                    };
                    render_capsule(&mut inner);
                    inner.capsule_drag.is_some()
                }
                #[cfg(not(feature = "panels-preview"))]
                if x < inner.capsule_rect.width - DpiScale::from_dpi(inner.dpi).to_px_i32(110.) {
                    inner.capsule_drag = Some((x, y));
                    true
                } else {
                    false
                }
            } else {
                false
            };
            if capture {
                unsafe {
                    let _ = SetCapture(hwnd);
                }
            }
            LRESULT(0)
        }
        #[cfg(feature = "panels-preview")]
        WM_CANCELMODE => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                panels::cancel_gesture(&mut inner);
                render_capsule(&mut inner);
            }
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                inner.capsule_drag = None;
            }
            LRESULT(0)
        }
        WM_PAINT => {
            unsafe {
                let _ = ValidateRect(Some(hwnd), None);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let Ok(mut inner) = cell.try_borrow_mut() else {
                return LRESULT(0);
            };
            #[cfg(feature = "panels-preview")]
            if let Some(panels::Gesture::Move(dx, dy)) = inner.capsule_drag
                && let Some(group) = &inner.group
            {
                let r = inner.capsule_rect;
                let x = r.x + lparam.0 as i16 as i32 - dx;
                let y = r.y + (lparam.0 >> 16) as i16 as i32 - dy;
                let (x, y) = panels::clamp_position(group.work_area, x, y, r.width, r.height);
                inner.capsule_moved = true;
                panels::move_capsule(&mut inner, x, y);
                return LRESULT(0);
            }
            #[cfg(not(feature = "panels-preview"))]
            if let Some((dx, dy)) = inner.capsule_drag
                && let Some(group) = inner.group.as_ref()
            {
                let area = group.work_area;
                let mut cursor = windows::Win32::Foundation::POINT::default();
                if unsafe { GetCursorPos(&mut cursor) }.is_ok() {
                    let r = &mut inner.capsule_rect;
                    r.x = (cursor.x - dx).clamp(area.x, area.x + (area.width - r.width).max(0));
                    r.y = (cursor.y - dy).clamp(area.y, area.y + (area.height - r.height).max(0));
                    let (x, y) = (r.x, r.y);
                    inner.capsule_moved = true;
                    drop(inner);
                    unsafe {
                        let _ = SetWindowPos(
                            hwnd,
                            None,
                            x,
                            y,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                }
                return LRESULT(0);
            }
            if !inner.capsule_tracking_leave {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                unsafe {
                    let _ = TrackMouseEvent(&mut tme);
                }
                inner.capsule_tracking_leave = true;
            }
            let x = (lparam.0 as i32 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 as i32 >> 16) & 0xFFFF) as i16 as f32;
            let scale = DpiScale::from_dpi(inner.dpi);
            let hit = inner
                .capsule_hit_map
                .hit_test(scale.to_dip(x), scale.to_dip(y));
            if !inner.capsule_mouse_inside || inner.capsule_hovered != hit {
                inner.capsule_mouse_inside = true;
                inner.capsule_hovered = hit;
                render_capsule(&mut inner);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE_MSG => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                inner.capsule_tracking_leave = false;
                inner.capsule_mouse_inside = false;
                inner.capsule_hovered = None;
                render_capsule(&mut inner);
            }
            LRESULT(0)
        }
        #[cfg(feature = "panels-preview")]
        WM_LBUTTONUP => {
            let Ok(mut inner) = cell.try_borrow_mut() else {
                return LRESULT(0);
            };
            let x = lparam.0 as i16 as i32;
            let y = (lparam.0 >> 16) as i16 as i32;
            let pressed = inner.capsule_drag.take();
            if let Some(group) = &inner.group {
                if matches!(pressed, Some(panels::Gesture::Move(..))) {
                    let (x, y) =
                        panels::park(group, inner.capsule_rect, DpiScale::from_dpi(inner.dpi));
                    panels::move_capsule(&mut inner, x, y);
                } else if let Some(action) =
                    panels::action(group, pressed, panels::gesture(&inner, x, y))
                {
                    dispatch_action(&inner, action);
                }
            }
            drop(inner);
            unsafe {
                if GetCapture() == hwnd {
                    let _ = ReleaseCapture();
                }
            }
            LRESULT(0)
        }
        #[cfg(not(feature = "panels-preview"))]
        WM_LBUTTONUP => {
            let dragged = cell
                .try_borrow_mut()
                .ok()
                .is_some_and(|mut i| i.capsule_drag.take().is_some());
            if dragged {
                unsafe {
                    let _ = ReleaseCapture();
                }
                return LRESULT(0);
            }
            let Ok(inner) = cell.try_borrow() else {
                return LRESULT(0);
            };
            let x = (lparam.0 as i32 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 as i32 >> 16) & 0xFFFF) as i16 as f32;
            let scale = DpiScale::from_dpi(inner.dpi);
            if let Some(target) = inner
                .capsule_hit_map
                .hit_test(scale.to_dip(x), scale.to_dip(y))
            {
                match target {
                    HitTarget::LiveGroupSyncScroll => {
                        dispatch_action(&inner, LiveGroupAction::ToggleSyncScroll);
                    }
                    HitTarget::LiveGroupSwap => {
                        dispatch_action(&inner, LiveGroupAction::Swap);
                    }
                    HitTarget::LiveGroupDissolve => {
                        dispatch_action(&inner, LiveGroupAction::Dissolve { restore: true });
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => LRESULT(0),
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn release_gutter(hwnd: HWND) {
    unsafe {
        let _ = UnregisterHotKey(Some(hwnd), CANCEL_RESIZE);
        let _ = KillTimer(Some(hwnd), CANCEL_RESIZE as usize);
        if GetCapture() == hwnd {
            let _ = ReleaseCapture();
        }
    }
}

unsafe extern "system" fn gutter_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<ChromeInner>;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let cell = unsafe { &*ptr };

    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            unsafe {
                let _ = ValidateRect(Some(hwnd), None);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let should_capture = {
                let Ok(mut inner) = cell.try_borrow_mut() else {
                    return LRESULT(0);
                };
                let Some(slot_idx) = inner.gutters.iter().position(|g| g.hwnd == hwnd) else {
                    return LRESULT(0);
                };
                let Some(group) = inner.group.clone() else {
                    return LRESULT(0);
                };
                let Some(seam) = group.seams.get(slot_idx).cloned() else {
                    return LRESULT(0);
                };
                let slot = &mut inner.gutters[slot_idx];
                slot.dragging = true;
                slot.drag_start_bps = seam.ratio_bps;
                slot.preview_bps = seam.ratio_bps;
                slot.last_sent_bps = seam.ratio_bps;
                slot.last_sent_at = None;
                inner.badge_text = readout(&group, &seam);
                inner.badge_detent = seam.detent_label.clone();
                show_badge_at_seam(&mut inner, &seam);
                render_strips(&mut inner);
                render_gutters(&mut inner);
                true
            };
            if should_capture {
                unsafe {
                    let _ = SetCapture(hwnd);
                    // 非激活中缝没有键盘焦点，只在拖动期间接收 Esc。
                    if RegisterHotKey(Some(hwnd), CANCEL_RESIZE, MOD_NOREPEAT, VK_ESCAPE.0 as u32)
                        .is_err()
                    {
                        let _ = SetTimer(Some(hwnd), CANCEL_RESIZE as usize, 16, None);
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let Ok(mut inner) = cell.try_borrow_mut() else {
                return LRESULT(0);
            };
            let Some(slot_idx) = inner.gutters.iter().position(|g| g.hwnd == hwnd) else {
                return LRESULT(0);
            };
            if !inner.gutters[slot_idx].dragging {
                if !inner.gutters[slot_idx].tracking_leave {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe {
                        let _ = TrackMouseEvent(&mut tme);
                    }
                    inner.gutters[slot_idx].tracking_leave = true;
                }
                if !inner.gutters[slot_idx].hovered {
                    inner.gutters[slot_idx].hovered = true;
                    render_gutters(&mut inner);
                }
                return LRESULT(0);
            }

            let Some(group) = inner.group.clone() else {
                return LRESULT(0);
            };
            let mut pt = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut pt);
            }
            let Some(seam) = preview_seam(&group, slot_idx, pt.x) else {
                return LRESULT(0);
            };
            let snapped = seam.ratio_bps;
            let gx = seam.x - inner.gutters[slot_idx].rect.width / 2;
            if gx != inner.gutters[slot_idx].rect.x {
                inner.gutters[slot_idx].rect.x = gx;
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        gx,
                        seam.y,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }

            inner.badge_text = readout(&group, &seam);
            inner.badge_detent = seam.detent_label.clone();
            show_badge_at_seam(&mut inner, &seam);

            inner.gutters[slot_idx].preview_bps = snapped;
            let should_send = {
                let slot = &inner.gutters[slot_idx];
                slot.last_sent_bps != snapped
                    && slot
                        .last_sent_at
                        .is_none_or(|t| t.elapsed() >= RESIZE_THROTTLE)
            };
            if should_send {
                inner.gutters[slot_idx].last_sent_bps = snapped;
                inner.gutters[slot_idx].last_sent_at = Some(Instant::now());
                let seam_index = inner.gutters[slot_idx].seam_index;
                dispatch_action(
                    &inner,
                    LiveGroupAction::Resize {
                        seam_index,
                        ratio_bps: snapped,
                        commit: false,
                    },
                );
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE_MSG => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && let Some(slot_idx) = inner.gutters.iter().position(|g| g.hwnd == hwnd)
            {
                inner.gutters[slot_idx].tracking_leave = false;
                if inner.gutters[slot_idx].hovered && !inner.gutters[slot_idx].dragging {
                    inner.gutters[slot_idx].hovered = false;
                    render_gutters(&mut inner);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED | WM_HOTKEY | WM_KEYDOWN | WM_TIMER => {
            match msg {
                WM_TIMER
                    if wparam.0 != CANCEL_RESIZE as usize
                        || unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) } >= 0 =>
                {
                    return LRESULT(0);
                }
                WM_HOTKEY if wparam.0 != CANCEL_RESIZE as usize => return LRESULT(0),
                WM_KEYDOWN if wparam.0 != VK_ESCAPE.0 as usize => {
                    return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
                }
                _ => {}
            }
            let Ok(mut inner) = cell.try_borrow_mut() else {
                return LRESULT(0);
            };
            let Some(slot) = inner
                .gutters
                .iter_mut()
                .find(|g| g.hwnd == hwnd && g.dragging)
            else {
                return LRESULT(0);
            };
            let seam_index = slot.seam_index;
            let ratio_bps = if msg == WM_LBUTTONUP {
                slot.preview_bps
            } else {
                slot.drag_start_bps
            };
            slot.dragging = false;
            hide_badge(&mut inner);
            render_strips(&mut inner);
            render_gutters(&mut inner);
            dispatch_action(
                &inner,
                LiveGroupAction::Resize {
                    seam_index,
                    ratio_bps,
                    commit: true,
                },
            );
            drop(inner);
            release_gutter(hwnd);
            LRESULT(0)
        }
        WM_CLOSE => LRESULT(0),
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paneset_protocol::{ArrangementKind, DisplayId, WindowId};
    use windows::Win32::UI::WindowsAndMessaging::{GWL_EXSTYLE, WS_EX_TOPMOST};

    #[test]
    fn live_group_chrome_renders_non_activating_strips_capsule_and_gutter() {
        let graphics = Rc::new(GraphicsContext::new().expect("d2d context"));
        let queue = Rc::new(RefCell::new(VecDeque::new()));
        let chrome = LiveGroupChrome::create(
            HWND::default(),
            graphics,
            Rc::clone(&queue),
            ThemeMode::Dark,
        )
        .expect("create chrome");

        {
            let inner = chrome.inner.borrow();
            for strip in &inner.strips {
                let ex = unsafe { GetWindowLongPtrW(strip.hwnd, GWL_EXSTYLE) } as u32;
                assert_ne!(ex & WS_EX_TRANSPARENT.0, 0);
                assert_ne!(ex & WS_EX_NOACTIVATE.0, 0);
                assert_ne!(ex & WS_EX_TOOLWINDOW.0, 0);
                assert_eq!(ex & WS_EX_TOPMOST.0, 0);
            }
            for hwnd in [inner.capsule_hwnd, inner.gutters[0].hwnd] {
                let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
                assert_ne!(ex & WS_EX_NOACTIVATE.0, 0);
                assert_ne!(ex & WS_EX_TOOLWINDOW.0, 0);
                assert_eq!(ex & WS_EX_TOPMOST.0, 0);
            }
        }

        let group = LiveGroupInfo {
            id: 1,
            display_id: DisplayId(1),
            work_area: Rect::new(0, 40, 2560, 1400),
            kind: ArrangementKind::Columns,
            gap: 12,
            member_ids: vec![WindowId(10), WindowId(20)],
            member_bounds: vec![
                Rect::new(0, 40, 1274, 1400),
                Rect::new(1286, 40, 1274, 1400),
            ],
            bounding_box: Rect::new(0, 40, 2560, 1400),
            seams: vec![LiveGroupSeam {
                index: 0,
                x: 1280,
                y: 40,
                height: 1400,
                ratio_bps: 5000,
                left_width: 1274,
                right_width: 1274,
                detent_label: Some("50 : 50 居中".into()),
            }],
            sync_scroll: false,
            sync_scroll_eligible: false,
            sync_scroll_reason: Some("test".into()),
            origin_snapshot_id: Some(1),
        };

        chrome.sync(Some(group));
        assert!(chrome.is_active());

        let gutter = chrome.owned_hwnds()[5];
        let send = |msg, key| unsafe {
            windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                gutter,
                msg,
                Some(WPARAM(key)),
                None,
            )
        };
        for (message, key, expected) in [
            (WM_LBUTTONUP, 0, 6667),
            (WM_KEYDOWN, VK_ESCAPE.0 as usize, 5000),
            (WM_HOTKEY, CANCEL_RESIZE as usize, 5000),
            (WM_CAPTURECHANGED, 0, 5000),
        ] {
            send(WM_LBUTTONDOWN, 0);
            {
                let mut inner = chrome.inner.borrow_mut();
                inner.gutters[0].last_sent_bps = 3333;
                inner.gutters[0].preview_bps = 6667;
            }
            send(message, key);
            send(WM_LBUTTONUP, 0);
            assert_ne!(unsafe { GetCapture() }, gutter);
            assert_eq!(queue.borrow().len(), 1);
            assert!(
                matches!(queue.borrow_mut().pop_front(),Some(LiveGroupAction::Resize {seam_index:0,ratio_bps,commit:true}) if ratio_bps==expected)
            );
        }

        chrome.trigger_sync_pulse();
        chrome.end_sync_pulse();
        chrome.set_theme(ThemeMode::Light);
        chrome.hide();
        assert!(!chrome.is_active());
    }
}
