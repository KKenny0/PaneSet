mod keyboard;
#[cfg(feature = "panels-preview")]
mod panels_preview;
#[cfg(feature = "panels-preview")]
use panels_preview::{CARD_GAP_DIP, card_height, columns, preview_rect};

use crate::badges::{Badge, BadgeLayer, Label};
use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::ffi::c_void;
use std::rc::Rc;
use std::time::Instant;

use paneset_protocol::{ArrangementKind, DisplayArea, DisplayId, Rect, WindowId};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, ScreenToClient,
    ValidateRect,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::Ime::{
    CANDIDATEFORM, CFS_CANDIDATEPOS, CFS_POINT, COMPOSITIONFORM, GCS_COMPSTR, GCS_CURSORPOS,
    GCS_RESULTSTR, ImmGetCompositionStringW, ImmGetContext, ImmReleaseContext,
    ImmSetCandidateWindow, ImmSetCompositionWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
    GetWindowLongPtrW, HCURSOR, HTCAPTION, HTCLIENT, HWND_TOPMOST, IDC_ARROW, LoadCursorW,
    PostMessageW, RegisterClassW, SW_HIDE, SWP_SHOWWINDOW, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, WA_INACTIVE, WM_ACTIVATE, WM_CHAR, WM_CLOSE, WM_ERASEBKGND, WM_IME_COMPOSITION,
    WM_IME_ENDCOMPOSITION, WM_IME_STARTCOMPOSITION, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCMOUSEMOVE, WM_PAINT, WM_SYSCHAR,
    WM_SYSKEYDOWN, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
#[cfg(feature = "paper-ui")]
use windows::Win32::UI::{
    Input::KeyboardAndMouse::VK_MENU,
    WindowsAndMessaging::{WM_KEYUP, WM_SYSKEYUP},
};
use windows::core::w;

use crate::d2d::{
    DCompSurface, FramePainter, GraphicsContext, TextAlign, TextStyle, apply_window_backdrop,
    rect_to_protocol, resolve_backdrop,
};
#[cfg(not(feature = "panels-preview"))]
use crate::layout_box::controls as dim;
use crate::layout_box::{DipRect, DpiScale, project_rect_into};
#[cfg(not(feature = "panels-preview"))]
use crate::motion::Track;
use crate::state::{
    FocusZone, HitMap, HitTarget, HudNotice, NoticeSeverity, Surface1State, WindowScope,
};
use crate::theme::{BackdropKind, Palette, ThemeMode};
use crate::thumbnails::{ThumbnailRenderer, ThumbnailSlot, WM_SCROLL_READY};

pub const HUD_WINDOW_CLASS: windows::core::PCWSTR = w!("PaneSetOverviewHudWindow");
pub const WM_APP_HUD_ACTION: u32 = 0x8000 + 0x41;

const STAGE_TIMER: usize = 0xD004;
#[cfg(feature = "paper-ui")]
use crate::paper;
#[cfg(all(feature = "paper-ui", not(feature = "panels-preview")))]
use crate::paper::{tokens, windows::rgba};
#[cfg(all(feature = "paper-ui", not(feature = "panels-preview")))]
const HUD_RADIUS_DIP: f32 = tokens::RADIUS_SHELL;
#[cfg(any(not(feature = "paper-ui"), feature = "panels-preview"))]
const HUD_RADIUS_DIP: f32 = 20.;
#[cfg(not(feature = "panels-preview"))]
const HUD_TOPBAR_H_DIP: f32 = 72.;
#[cfg(not(feature = "panels-preview"))]
const HUD_FOOTER_H_DIP: f32 = 48.;
#[cfg(not(feature = "panels-preview"))]
fn columns(w: f32) -> usize {
    if w < 680. {
        2
    } else if w < 960. {
        3
    } else {
        4
    }
}
#[cfg(not(feature = "panels-preview"))]
fn card_height(viewport: DipRect) -> f32 {
    let w = viewport.w;
    let c = columns(w) as f32;
    (((w - (c - 1.) * CARD_GAP_DIP) / c) * 0.60 + 60.)
        .clamp(152., 218.)
        .round()
}
#[cfg(not(feature = "panels-preview"))]
fn preview_rect(cell: DipRect) -> DipRect {
    cell.inset(3., 3.).split_bottom(55., 0.).0
}
#[cfg(not(feature = "panels-preview"))]
fn grid_inner(pane: DipRect) -> DipRect {
    pane.inset(if pane.w < 640. { 14. } else { 24. }, 14.)
}
#[cfg(not(feature = "panels-preview"))]
const CARD_GAP_DIP: f32 = 16.0;

#[derive(Debug, Clone)]
pub enum HudAction {
    Stage(paneset_protocol::Command),
    ToggleOutput,
    #[cfg(feature = "panels-preview")]
    ToggleOutputPause,
    #[cfg(feature = "panels-preview")]
    Replace {
        target: crate::replacement::Target,
        work_area: Rect,
        dpi: u32,
    },
    CommitArrange {
        window_ids: Vec<WindowId>,
        display_id: DisplayId,
        kind: ArrangementKind,
        gap: Option<i32>,
        create_live_group: bool,
    },
    QuickMru {
        count: usize,
        display_id: Option<DisplayId>,
        kind: ArrangementKind,
        create_live_group: bool,
    },
    SetDefaultLiveGroup(bool),
    UndoLatest,
    OpenSettings,
}

struct HudInner {
    host_hwnd: HWND,
    action_queue: Rc<RefCell<VecDeque<HudAction>>>,
    graphics: Rc<GraphicsContext>,
    surface: Option<DCompSurface>,
    badges: BadgeLayer,
    thumbnails: ThumbnailRenderer,
    available_thumbs: HashSet<WindowId>,
    theme: ThemeMode,
    backdrop: BackdropKind,
    state: Option<Surface1State>,
    hit_map: HitMap,
    search_caret_px: POINT,
    cards_viewport_dip: DipRect,
    dpi: u32,
    visible: bool,
    showing: bool,
    last_summon_ms: f64,
    preview_started: Option<Instant>,
    last_scroll_ms: (f64, f64),
    pending_scroll: Option<f32>,
    #[cfg(feature = "panels-preview")]
    row_wheel: std::cell::Cell<i32>,
    #[cfg(feature = "panels-preview")]
    focus_before_ime: Option<FocusZone>,
}

pub struct OverviewHud {
    hwnd: HWND,
    inner: Box<RefCell<HudInner>>,
}

impl OverviewHud {
    pub fn create(
        host_hwnd: HWND,
        graphics: Rc<GraphicsContext>,
        action_queue: Rc<RefCell<VecDeque<HudAction>>>,
        theme: ThemeMode,
    ) -> windows::core::Result<Self> {
        let hinstance = unsafe { GetModuleHandleW(None)? };
        let cursor = unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or(HCURSOR::default()) };
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(hud_wnd_proc),
            hInstance: hinstance.into(),
            hCursor: cursor,
            lpszClassName: HUD_WINDOW_CLASS,
            ..Default::default()
        };
        unsafe {
            let _ = RegisterClassW(&wc);
        }

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                HUD_WINDOW_CLASS,
                w!("PaneSet Overview HUD"),
                WS_POPUP,
                0,
                0,
                1060,
                700,
                Some(host_hwnd),
                None,
                Some(hinstance.into()),
                None,
            )?
        };

        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let backdrop = apply_window_backdrop(hwnd, theme, resolve_backdrop());

        let inner = Box::new(RefCell::new(HudInner {
            host_hwnd,
            action_queue,
            graphics,
            surface: None,
            badges: BadgeLayer::new(hwnd).inspect_err(|_| unsafe {
                let _ = DestroyWindow(hwnd);
            })?,
            thumbnails: ThumbnailRenderer::new(hwnd).inspect_err(|_| unsafe {
                let _ = DestroyWindow(hwnd);
            })?,
            available_thumbs: HashSet::new(),
            theme,
            backdrop,
            state: None,
            hit_map: HitMap::default(),
            search_caret_px: POINT { x: 160, y: 42 },
            cards_viewport_dip: DipRect::default(),
            dpi,
            visible: false,
            showing: false,
            last_summon_ms: 0.0,
            preview_started: None,
            last_scroll_ms: (0., 0.),
            pending_scroll: None,
            #[cfg(feature = "panels-preview")]
            row_wheel: std::cell::Cell::new(0),
            #[cfg(feature = "panels-preview")]
            focus_before_ime: None,
        }));
        let ptr = (&*inner as *const RefCell<HudInner>) as isize;
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr);
        }

        Ok(Self { hwnd, inner })
    }

    pub(crate) fn warm_up(&self) -> windows::core::Result<()> {
        let (graphics, theme, backdrop) = {
            let inner = self.inner.borrow();
            (Rc::clone(&inner.graphics), inner.theme, inner.backdrop)
        };
        let palette =
            Palette::for_mode(theme).with_transparency(graphics.transparency.get(), backdrop);
        let mut state = Surface1State::new(
            Vec::new(),
            Vec::new(),
            None,
            None,
            Vec::new(),
            ArrangementKind::Automatic,
        );
        // Half resolution preserves the 1060 x 700 DIP layout with smaller buffers.
        let mut surface = DCompSurface::detached(&graphics, self.hwnd, 530, 350, 48)?;
        surface.render(&graphics, |p| {
            paint_surface1(
                p,
                &palette,
                backdrop,
                &mut state,
                &HashSet::new(),
                &mut HitMap::default(),
                &mut Vec::new(),
            );
        })
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn is_visible(&self) -> bool {
        self.inner.borrow().visible
    }

    pub fn last_summon_ms(&self) -> f64 {
        self.inner.borrow().last_summon_ms
    }

    pub fn last_present_count(&self) -> Option<u32> {
        self.inner.borrow().surface.as_ref()?.last_present_count()
    }

    pub fn display_counters(&self) -> Option<(u32, u32)> {
        self.inner.borrow().surface.as_ref()?.display_counters()
    }
    pub fn scrolling(&self) -> bool {
        let inner = self.inner.borrow();
        inner.pending_scroll.is_some() || inner.thumbnails.scrolling().is_some()
    }
    pub fn scroll_position(&self) -> Option<f32> {
        Some(self.inner.borrow().state.as_ref()?.scroll_y)
    }
    #[cfg(feature = "dwm-profile")]
    pub fn thumbnail_timing(&self) -> crate::thumbnails::ThumbnailTiming {
        self.inner.borrow().thumbnails.last_timing
    }

    pub fn last_scroll_ms(&self) -> (f64, f64) {
        self.inner.borrow().last_scroll_ms
    }
    pub fn active_thumbnail_count(&self) -> usize {
        self.inner.borrow().thumbnails.active_count()
    }

    pub fn set_theme(&self, theme: ThemeMode) {
        let mut inner = self.inner.borrow_mut();
        inner.theme = theme;
        inner.backdrop = apply_window_backdrop(self.hwnd, theme, resolve_backdrop());
        if inner.visible {
            render_and_sync_hud(self.hwnd, &mut inner);
        }
    }

    pub fn focus(&self) {
        if self.inner.borrow().visible {
            crate::hotkeys::focus_keyboard_window(self.hwnd);
        }
    }

    pub(crate) fn handle_hotkey(
        &self,
        combo: crate::settings::HotkeyCombo,
        quick_arrange: bool,
    ) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY;
        let mut inner = self.inner.borrow_mut();
        if !inner.visible {
            return false;
        }
        let Some(state) = inner.state.as_ref() else {
            return false;
        };
        if state.stage_controls() {
            return false;
        }
        if state.search.is_composing() {
            return true;
        }
        if keyboard::handle_key(
            self.hwnd,
            &mut inner,
            VIRTUAL_KEY(combo.vk as u16),
            combo.modifiers,
            false,
        ) {
            return true;
        }
        if quick_arrange
            && let Some(state) = inner.state.as_mut()
            && !state.can_quick_arrange()
        {
            state.notice = Some(HudNotice {
                severity: NoticeSeverity::Info,
                text: "已保留本次选择。退出总览后可使用快速排布".into(),
            });
            render_and_sync_hud(self.hwnd, &mut inner);
            return true;
        }
        false
    }

    pub fn switch_scope(&self, scope: WindowScope) -> bool {
        let mut inner = self.inner.borrow_mut();
        let Some(state) = inner.state.as_mut() else {
            return false;
        };
        if state.scope == scope || state.stage_controls() {
            return false;
        }
        state.set_scope(scope);
        inner.pending_scroll = None;
        render_and_sync_hud(self.hwnd, &mut inner);
        true
    }

    #[cfg(feature = "panels-preview")]
    pub(crate) fn sync_group(&self, group: Option<paneset_protocol::LiveGroupInfo>) {
        let mut inner = self.inner.borrow_mut();
        if let Some(state) = &mut inner.state {
            state.group = group;
            state.replacement = None;
        }
    }

    pub fn update_after_undo(
        &self,
        displays: Vec<DisplayArea>,
        all_windows: Vec<paneset_protocol::WindowInfo>,
        snapshots: Vec<paneset_protocol::SnapshotSummary>,
        notice: HudNotice,
    ) {
        let mut inner = self.inner.borrow_mut();
        if let Some(state) = &mut inner.state {
            state.refresh_world(displays, all_windows, snapshots, notice);
            inner.thumbnails.invalidate_sizes();
        }
        if inner.visible {
            render_and_sync_hud(self.hwnd, &mut inner);
        }
    }

    pub(crate) fn stage_controls(&self) -> bool {
        self.inner
            .borrow()
            .state
            .as_ref()
            .is_some_and(Surface1State::stage_controls)
    }

    pub(crate) fn refresh_stage(&self, status: paneset_protocol::StageStatus) {
        if self.inner.borrow().state.as_ref().is_some_and(|state| {
            state.stage.as_ref() == Some(&status)
                && !matches!(
                    state.notice.as_ref().map(|n| n.severity),
                    Some(NoticeSeverity::Warning)
                )
        }) {
            return;
        }
        self.update_stage(Some(status), None);
    }

    pub(crate) fn set_output_active(
        &self,
        active: bool,
        #[cfg(feature = "panels-preview")] paused: bool,
        notice: Option<HudNotice>,
    ) {
        let mut inner = self.inner.borrow_mut();
        if let Some(state) = inner.state.as_mut() {
            state.stage_output_active = active;
            #[cfg(feature = "panels-preview")]
            {
                state.stage_output_paused = active && paused;
            }
            state.notice = notice;
            render_and_sync_hud(self.hwnd, &mut inner);
        }
    }

    pub(crate) fn update_stage(
        &self,
        status: Option<paneset_protocol::StageStatus>,
        notice: Option<HudNotice>,
    ) {
        let mut inner = self.inner.borrow_mut();
        let Some(state) = inner.state.as_mut() else {
            return;
        };
        if let Some(status) = status {
            if state
                .stage_selection
                .is_some_and(|id| !status.hidden.contains(&id))
            {
                state.stage_selection = None;
            }
            state.stage = Some(status);
        }
        state.notice = notice;
        render_and_sync_hud(self.hwnd, &mut inner);
    }

    pub fn show(&self, mut state: Surface1State, started_at: Instant) {
        let work_area = state
            .target_display_area()
            .map(|d| d.work_area)
            .unwrap_or_else(primary_work_area_fallback);
        let target_dpi = state
            .target_display_area()
            .map(|d| (d.scale_factor * 96.0).round().max(96.0) as u32)
            .unwrap_or_else(|| unsafe { GetDpiForWindow(self.hwnd) }.max(96));
        let scale = DpiScale::from_dpi(target_dpi);

        let work_w_dip = scale.to_dip(work_area.width as f32);
        let work_h_dip = scale.to_dip(work_area.height as f32);
        #[cfg(feature = "panels-preview")]
        let (width_dip, height_dip) = panels_preview::size(work_w_dip, work_h_dip, &state);
        #[cfg(not(feature = "panels-preview"))]
        let width_dip = (work_w_dip - 32.).clamp(1., 1240.);
        #[cfg(not(feature = "panels-preview"))]
        let height_dip = (work_h_dip - 16.).clamp(1., 800.);

        if self.stage_controls() {
            self.hide();
        }
        let controls = state.stage_controls();
        let (width_dip, height_dip) = if controls {
            use windows::Win32::UI::WindowsAndMessaging::{
                SetTimer, SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE,
            };
            state.stage_capture_excluded =
                unsafe { SetWindowDisplayAffinity(self.hwnd, WDA_EXCLUDEFROMCAPTURE) }.is_ok();
            if unsafe { SetTimer(Some(self.hwnd), STAGE_TIMER, 750, None) } == 0 {
                state.notice = Some(HudNotice {
                    severity: NoticeSeverity::Warning,
                    text: "状态刷新失败，请从托盘重新打开控制栏".into(),
                });
            }
            (width_dip.min(548.), height_dip.min(130.))
        } else {
            (width_dip, height_dip)
        };
        let width_px = scale.to_px_i32(width_dip);
        let height_px = scale.to_px_i32(height_dip);
        let x = work_area.x + (work_area.width - width_px) / 2;
        let y = work_area.y
            + if controls {
                scale.to_px_i32(8.)
            } else {
                (work_area.height - height_px) / 2
            };

        let t_show_entry = Instant::now();
        let prepare_ms = t_show_entry.duration_since(started_at).as_secs_f64() * 1000.0;

        let (surface_ms, thumbs_ms, render_ms) = {
            let mut inner = self.inner.borrow_mut();
            inner.showing = true;
            inner.preview_started = Some(started_at);
            inner.dpi = target_dpi;
            #[cfg(feature = "panels-preview")]
            inner.row_wheel.set(0);
            inner.pending_scroll = None;
            inner.thumbnails.invalidate_sizes();
            inner.state = Some(state);
            inner.available_thumbs.clear();
            let start = Instant::now();
            ensure_hud_surface(&mut inner, self.hwnd, width_px as u32, height_px as u32);
            let surface_ms = start.elapsed().as_secs_f64() * 1000.;
            let (thumbs, render) = render_and_sync_hud(self.hwnd, &mut inner);
            (surface_ms, thumbs, render)
        };

        let t_win = Instant::now();
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                width_px,
                height_px,
                SWP_SHOWWINDOW,
            );
        }
        crate::hotkeys::focus_keyboard_window(self.hwnd);
        let show_ms = t_win.elapsed().as_secs_f64() * 1000.0;

        let elapsed_ms = started_at.elapsed().as_secs_f64() * 1000.0;
        let mut inner = self.inner.borrow_mut();
        inner.visible = true;
        inner.badges.reposition();
        inner.showing = false;
        inner.last_summon_ms = elapsed_ms;

        let actual_dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);
        if actual_dpi != inner.dpi {
            inner.dpi = actual_dpi;
            ensure_hud_surface(&mut inner, self.hwnd, width_px as u32, height_px as u32);
            let _ = render_and_sync_hud(self.hwnd, &mut inner);
        }

        tracing::info!(
            "hud_summon first_frame_ms={:.2} prepare_ms={:.2} surface_ms={:.2} sync_thumbs_ms={:.2} render_ms={:.2} show_ms={:.2} thumbs={} dpi={}",
            elapsed_ms,
            prepare_ms,
            surface_ms,
            thumbs_ms,
            render_ms,
            show_ms,
            inner.thumbnails.active_count(),
            inner.dpi
        );
    }

    pub fn hide(&self) {
        let mut inner = self.inner.borrow_mut();
        if !inner.visible && inner.thumbnails.active_count() == 0 {
            return;
        }
        hide_hud_inner(self.hwnd, &mut inner);
    }
}

impl Drop for OverviewHud {
    fn drop(&mut self) {
        if let Ok(mut inner) = self.inner.try_borrow_mut() {
            inner.badges.clear();
            inner.thumbnails.shutdown();
        }
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn hide_hud_inner(hwnd: HWND, inner: &mut HudInner) {
    inner.visible = false;
    #[cfg(feature = "panels-preview")]
    {
        inner.focus_before_ime = None;
    }
    inner.preview_started = None;
    inner.pending_scroll = None;
    inner.showing = false;
    inner.badges.clear();
    inner.thumbnails.clear();
    inner.available_thumbs.clear();
    inner.hit_map.clear();
    let controls = inner.state.take().is_some_and(|s| s.stage_controls());
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
        if controls {
            use windows::Win32::UI::WindowsAndMessaging::{
                KillTimer, SetWindowDisplayAffinity, WDA_NONE,
            };
            let _ = KillTimer(Some(hwnd), STAGE_TIMER);
            let _ = SetWindowDisplayAffinity(hwnd, WDA_NONE);
        }
    }
    inner.surface = None;
    inner.graphics.trim();
}

fn primary_work_area_fallback() -> Rect {
    let hmon = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(hmon, &mut mi).as_bool() } {
        rect_to_protocol(mi.rcWork)
    } else {
        Rect::new(0, 0, 1920, 1040)
    }
}

fn ensure_hud_surface(inner: &mut HudInner, hwnd: HWND, width_px: u32, height_px: u32) {
    match &mut inner.surface {
        Some(surface) => {
            if surface.resize(width_px, height_px, inner.dpi).is_err() {
                inner.surface =
                    DCompSurface::new(&inner.graphics, hwnd, width_px, height_px, inner.dpi).ok();
            }
        }
        None => {
            inner.surface =
                DCompSurface::new(&inner.graphics, hwnd, width_px, height_px, inner.dpi).ok();
        }
    }
}

#[cfg(not(feature = "panels-preview"))]
fn hud_inspector_width(body_w: f32) -> f32 {
    if body_w < 745. {
        262.
    } else if body_w < 920. {
        288.
    } else {
        (body_w * 0.29).clamp(336., 376.)
    }
}

fn grid_geometry(
    viewport: DipRect,
    state: &mut Surface1State,
    count: usize,
) -> (usize, f32, DipRect, f32) {
    let cols = columns(viewport.w);
    let height = card_height(viewport);
    let grid_rows = count.div_ceil(cols);
    let cards_h = if grid_rows == 0 {
        #[cfg(feature = "panels-preview")]
        {
            (viewport.h - 50.).max(116.)
        }
        #[cfg(not(feature = "panels-preview"))]
        {
            116.0
        }
    } else {
        grid_rows as f32 * height + (grid_rows.saturating_sub(1) as f32) * CARD_GAP_DIP
    };
    let min_block_h = if state.minimized_windows.is_empty() {
        0.0
    } else if state.minimized_expanded {
        let pill_rows = state.minimized_windows.len().div_ceil(2) as f32;
        #[cfg(feature = "panels-preview")]
        let stride = 32.;
        #[cfg(not(feature = "panels-preview"))]
        let stride = 30.;
        14.0 + 32.0 + 8.0 + pill_rows * stride + 6.0
    } else {
        14.0 + 32.0 + 4.0
    };
    #[cfg(not(feature = "panels-preview"))]
    let content_h = cards_h + min_block_h + 6.0;
    #[cfg(feature = "panels-preview")]
    let content_h = cards_h + min_block_h;
    state.max_scroll_y = (content_h - viewport.h).max(0.0);
    state.scroll_y = state.scroll_y.clamp(0.0, state.max_scroll_y);

    let scrollbar_reserve = if state.max_scroll_y > 1.0 { 12.0 } else { 0.0 };
    let content_area = DipRect::new(
        viewport.x,
        viewport.y - state.scroll_y,
        viewport.w - scrollbar_reserve,
        content_h,
    );

    (cols, height, content_area, cards_h)
}
#[cfg(not(feature = "panels-preview"))]
fn grid_viewport(bounds_dip: DipRect, state: &Surface1State) -> DipRect {
    let root = bounds_dip.inset(1.0, 1.0);
    let (_, body_and_footer) = root.split_top(HUD_TOPBAR_H_DIP, 1.0);
    let (body, _) = body_and_footer.split_bottom(HUD_FOOTER_H_DIP, 1.0);
    let inspector_w = hud_inspector_width(body.w);
    let (left_pane, _) = body.split_right(inspector_w, 1.0);
    let inner = grid_inner(left_pane);
    let (_, rest) = inner.split_top(dim::SEGMENT_HEIGHT, dim::SCOPE_GAP);
    if state.notice.is_some() {
        rest.split_top(34.0, 10.0).1
    } else {
        rest
    }
}
pub(crate) fn compute_grid_thumb_slots(
    bounds_dip: DipRect,
    scale: DpiScale,
    state: &mut Surface1State,
) -> (Vec<ThumbnailSlot>, DipRect) {
    #[cfg(not(feature = "panels-preview"))]
    let viewport = grid_viewport(bounds_dip, state);
    #[cfg(feature = "panels-preview")]
    let viewport = panels_preview::Layout::new(bounds_dip, state).grid;
    let viewport_px = viewport.to_px(scale);

    let filtered = state.filtered_candidate_indices();
    let (cols, height, content_area, _) = grid_geometry(viewport, state, filtered.len());
    let mut slots = Vec::with_capacity(filtered.len());
    for (filt_idx, &cand_idx) in filtered.iter().enumerate() {
        let cell = content_area.grid_cell(cols, CARD_GAP_DIP, CARD_GAP_DIP, height, filt_idx);
        #[cfg(feature = "panels-preview")]
        if !state.candidates()[cand_idx].valid {
            continue;
        }
        let thumb_canvas = preview_rect(cell);
        slots.push(ThumbnailSlot {
            window_id: state.candidates()[cand_idx].info.identity.id,
            slot_px: thumb_canvas.to_px(scale),
            viewport_px,
        });
    }
    (slots, viewport)
}

fn render_and_sync_hud(_hwnd: HWND, inner: &mut HudInner) -> (f64, f64) {
    let scale = DpiScale::from_dpi(inner.dpi);

    let Some(bounds_dip) = inner.surface.as_ref().map(|s| s.bounds_dip()) else {
        return (0.0, 0.0);
    };

    inner.pending_scroll = None;
    let Some(state) = inner.state.as_mut() else {
        return (0., 0.);
    };
    if state.stage_controls() {
        inner.cards_viewport_dip = DipRect::default();
        inner.preview_started = None;
        paint_hud_frame(inner);
        return (0., 0.);
    }
    let (thumb_slots, cards_vp) = compute_grid_thumb_slots(bounds_dip, scale, state);
    inner.cards_viewport_dip = cards_vp;
    let async_open = inner.showing && !inner.visible && inner.thumbnails.scrolling().is_none();
    let thumbs_ms = if async_open {
        let offset = state.scroll_y;
        if !inner.thumbnails.scroll(thumb_slots, offset) {
            inner.preview_started = None;
        }
        0.
    } else {
        inner.preview_started = None;
        let (available, elapsed) = inner
            .thumbnails
            .sync(thumb_slots)
            .map(|frame| (frame.available, frame.elapsed_ms))
            .unwrap_or_default();
        inner.available_thumbs = available;
        elapsed
    };
    let started = Instant::now();
    paint_hud_frame(inner);
    (thumbs_ms, started.elapsed().as_secs_f64() * 1000.)
}
#[cfg(feature = "panels-preview")]
fn next_scroll(inner: &HudInner, current: f32, delta: f32, limit: f32) -> f32 {
    let view = inner.cards_viewport_dip;
    let height = card_height(view);
    let stride = height + CARD_GAP_DIP;
    if height + stride <= view.h {
        inner.row_wheel.set(0);
        return (current - delta * 56. / 120.).clamp(0., limit);
    }
    let previous = inner.row_wheel.get();
    let step = delta as i32;
    let accumulated = if previous.signum() == step.signum() {
        previous + step
    } else {
        step
    };
    inner.row_wheel.set(accumulated % 120);
    let rows = accumulated / 120;
    if rows == 0 {
        return current;
    }
    let row = if rows < 0 {
        (current / stride).floor()
    } else {
        (current / stride).ceil()
    };
    ((row - rows as f32) * stride).clamp(0., limit)
}

fn update_scroll_focus(state: &mut Surface1State, viewport: DipRect) {
    state.hovered = None;
    if state.focus_zone != FocusZone::Grid {
        return;
    }
    let cols = columns(viewport.w);
    let height = card_height(viewport);
    let stride = height + CARD_GAP_DIP;
    let top = (state.focused_filtered_idx / cols) as f32 * stride - state.scroll_y;
    if top >= 0. && top + height <= viewport.h {
        return;
    }
    let first = (state.scroll_y / stride).ceil() as usize * cols;
    let filtered = state.filtered_candidate_indices();
    for (index, &candidate) in filtered.iter().enumerate().skip(first) {
        let bottom = (index / cols) as f32 * stride + height - state.scroll_y;
        if bottom > viewport.h {
            break;
        }
        let item = &state.candidates()[candidate];
        if item.valid && !item.info.elevated {
            state.focused_filtered_idx = index;
            return;
        }
    }
}

fn start_scroll(hwnd: HWND, inner: &mut HudInner) {
    if inner.thumbnails.scrolling().is_some() {
        return;
    }
    let Some(offset) = inner.pending_scroll.take() else {
        return;
    };
    let (Some(surface), Some(state)) = (&inner.surface, &mut inner.state) else {
        return;
    };
    if state.scroll_y == offset {
        return;
    }
    let previous = std::mem::replace(&mut state.scroll_y, offset);
    let (slots, _) =
        compute_grid_thumb_slots(surface.bounds_dip(), DpiScale::from_dpi(inner.dpi), state);
    if inner.thumbnails.scroll(slots, state.scroll_y) {
        state.scroll_y = previous;
    } else {
        update_scroll_focus(state, inner.cards_viewport_dip);
        inner.last_scroll_ms = render_and_sync_hud(hwnd, inner);
    }
}
fn paint_hud_frame(inner: &mut HudInner) {
    let palette = Palette::for_mode(inner.theme)
        .with_transparency(inner.graphics.transparency.get(), inner.backdrop);
    let backdrop = inner.backdrop;
    let graphics = Rc::clone(&inner.graphics);
    let mut badges = Vec::new();
    let mut caret_px = inner.search_caret_px;
    if let (Some(state), Some(surface)) = (inner.state.as_mut(), inner.surface.as_mut()) {
        let hit_map = &mut inner.hit_map;
        let known_thumbs = &inner.available_thumbs;
        hit_map.clear();
        let _ = surface.render_panel(&graphics, |p| {
            caret_px = paint_surface1(
                p,
                &palette,
                backdrop,
                state,
                known_thumbs,
                hit_map,
                &mut badges,
            );
            hit_map.feedback(p, state.hovered, &palette);
        });
    }
    if let Err(e) = inner
        .badges
        .update(&graphics, inner.dpi, inner.cards_viewport_dip, badges)
    {
        inner.badges.clear();
        tracing::warn!("badge layer: {e}");
    }
    inner.search_caret_px = caret_px;
}
fn paint_surface1(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    backdrop: BackdropKind,
    state: &mut Surface1State,
    available_thumbs: &HashSet<WindowId>,
    hit_map: &mut HitMap,
    badges: &mut Vec<Badge>,
) -> POINT {
    p.draw_window_shell(pal, backdrop, HUD_RADIUS_DIP);
    if let Some(status) = &state.stage
        && state.stage_controls()
    {
        #[cfg(all(feature = "paper-ui", not(feature = "panels-preview")))]
        {
            let panel = p.bounds_dip.inset_all(p.one_px());
            p.fill_rounded_rect(panel, HUD_RADIUS_DIP, rgba(tokens::STAGE_FILL, pal.mode));
        }
        crate::stage::controls(p, pal, state, status, hit_map);
        return POINT::default();
    }

    #[cfg(feature = "panels-preview")]
    {
        panels_preview::paint(p, pal, state, available_thumbs, hit_map, badges)
    }
    #[cfg(not(feature = "panels-preview"))]
    {
        paint_overview(p, pal, state, available_thumbs, hit_map, badges)
    }
}

#[cfg(not(feature = "panels-preview"))]
fn paint_overview(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    state: &mut Surface1State,
    available_thumbs: &HashSet<WindowId>,
    hit_map: &mut HitMap,
    badges: &mut Vec<Badge>,
) -> POINT {
    let root = p.bounds_dip.inset(1.0, 1.0);
    let (topbar, body_and_footer) = root.split_top(HUD_TOPBAR_H_DIP, 1.0);
    let (body, footer) = body_and_footer.split_bottom(HUD_FOOTER_H_DIP, 1.0);

    let inspector_w = hud_inspector_width(body.w);
    let (left_pane, right_pane) = body.split_right(inspector_w, 1.0);

    let edge = pal.divider;
    p.panel_background(right_pane, 0., pal.rail_bg);
    p.panel_background(footer, HUD_RADIUS_DIP - 1.0, pal.footer_bg);

    p.fill_rect(
        DipRect::new(root.x, topbar.bottom(), root.w, p.one_px()),
        edge,
    );
    p.fill_rect(
        DipRect::new(root.x, footer.y - p.one_px(), root.w, p.one_px()),
        edge,
    );
    p.fill_rect(
        DipRect::new(right_pane.x - p.one_px(), body.y, p.one_px(), body.h),
        edge,
    );

    let search_caret_px = paint_topbar(p, pal, topbar, state, hit_map);
    paint_left_grid(p, pal, left_pane, state, available_thumbs, hit_map, badges);
    paint_right_inspector(p, pal, right_pane, state, hit_map);
    paint_bottom_strip(p, pal, footer, state, hit_map);

    search_caret_px
}

#[cfg(not(feature = "panels-preview"))]
fn paint_topbar(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    bar: DipRect,
    state: &Surface1State,
    hit_map: &mut HitMap,
) -> POINT {
    let row = bar.inset(24., 14.);
    let (brand, rest) = row.split_left(
        if cfg!(feature = "paper-ui") {
            148.
        } else {
            122.
        },
        18.,
    );
    p.draw_paneset_mark(brand.x, brand.y + 7., 30., pal.accent);
    p.draw_text(
        "PaneSet",
        DipRect::new(
            brand.x + 39.,
            brand.y,
            if cfg!(feature = "paper-ui") {
                brand.w - 39.
            } else {
                90.
            },
            brand.h,
        ),
        TextStyle::Brand,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    let (rest, close) = rest.split_right(32., 12.);
    let (rest, gear) = rest.split_right(32., 20.);
    for (btn, target) in [
        (close, HitTarget::CloseHud),
        (gear, HitTarget::OpenSettings),
    ] {
        if state.hovered == Some(target) {
            p.fill_rounded_rect(btn.inset(0., 6.), dim::RADIUS_FIELD, pal.elevated_hover)
        }
        let icon = btn.inset(7., 13.);
        if target == HitTarget::CloseHud {
            p.draw_icon_close(icon, pal.ink_primary)
        } else {
            p.draw_icon_settings(icon, pal.ink_primary)
        }
        hit_map.push(btn, target)
    }
    let (search, quick) = rest.split_right(if row.w > 720. { 176. } else { 0. }, 14.);
    if !quick.is_empty() {
        for (i, label) in ["最近 2 窗", "最近 3 窗"].iter().enumerate() {
            let rect = quick.grid_cell(2, 4., 0., quick.h, i).inset(0., 4.);
            let target = HitTarget::MruQuick(i + 2);
            if state.hovered == Some(target) {
                p.fill_rounded_rect(rect, 10., pal.elevated_hover)
            }
            p.draw_text(
                label,
                rect,
                TextStyle::Small,
                pal.ink_secondary,
                TextAlign::Center,
                true,
            );
            hit_map.push(rect, target)
        }
    }
    let search_box = search.split_left(550., 0.).0;
    let search_focused = state.focus_zone != FocusZone::Grid;
    p.fill_rounded_rect(search_box, dim::RADIUS_TILE, pal.inset);
    p.stroke_rounded_rect(
        search_box,
        dim::RADIUS_CONTROL,
        p.one_px(),
        if search_focused {
            pal.accent_ring
        } else {
            pal.border
        },
    );
    hit_map.push(search_box, HitTarget::SearchBox);

    let icon_rect = DipRect::new(
        search_box.x + 11.0,
        search_box.y + (search_box.h - 15.0) * 0.5,
        15.0,
        15.0,
    );
    p.draw_icon_search(
        icon_rect,
        if search_focused {
            pal.accent
        } else {
            pal.ink_tertiary
        },
    );

    let clear_reserve = if state.search.is_empty() { 12.0 } else { 34.0 };
    let text_rect = DipRect::new(
        search_box.x + 36.0,
        search_box.y,
        (search_box.w - 36.0 - clear_reserve).max(20.0),
        search_box.h,
    );

    if state.search.is_empty() && search_box.w > 270. {
        #[cfg(feature = "paper-ui")]
        if !search_focused {
            let hint = paper::ShortcutHint::measure(p, "Ctrl+F", search_box.w);
            hint.paint(
                p,
                hint.align_right(search_box.inset(tokens::SPACE_12, 0.)),
                pal,
            );
        }
        #[cfg(not(feature = "paper-ui"))]
        {
            let key = DipRect::new(search_box.right() - 74., search_box.y + 11., 62., 22.);
            p.stroke_rounded_rect(key, 6., p.one_px(), pal.border);
            p.draw_text(
                "Ctrl + F",
                key,
                TextStyle::Caption,
                pal.ink_secondary,
                TextAlign::Center,
                true,
            );
        }
    }
    let mut caret_x_dip = text_rect.x - 3.0;
    if state.search.is_empty() {
        p.draw_text(
            "搜索窗口或应用…",
            text_rect,
            TextStyle::Search,
            pal.ink_tertiary,
            TextAlign::Left,
            true,
        );
    } else {
        #[cfg(feature = "paper-ui")]
        {
            caret_x_dip = p.search_text(text_rect, &state.search, pal.ink_primary);
        }
        #[cfg(not(feature = "paper-ui"))]
        {
            let committed = state.search.committed();
            let committed_w = p.measure_text_width(committed, TextStyle::Search, text_rect.w);
            if !committed.is_empty() {
                p.draw_text(
                    committed,
                    text_rect,
                    TextStyle::Search,
                    pal.ink_primary,
                    TextAlign::Left,
                    true,
                );
            }
            caret_x_dip = (text_rect.x + committed_w).min(text_rect.right() - 2.0);

            if let Some(comp) = state.search.composition()
                && !comp.text.is_empty()
            {
                let comp_w = p.measure_text_width(
                    &comp.text,
                    TextStyle::Search,
                    (text_rect.right() - caret_x_dip).max(1.0),
                );
                let comp_rect = DipRect::new(
                    caret_x_dip,
                    text_rect.y,
                    (text_rect.right() - caret_x_dip).max(1.0),
                    text_rect.h,
                );
                p.draw_text(
                    &comp.text,
                    comp_rect,
                    TextStyle::Search,
                    pal.accent,
                    TextAlign::Left,
                    true,
                );
                let ul_y = text_rect.bottom() - 6.0;
                p.draw_line(
                    caret_x_dip,
                    ul_y,
                    (caret_x_dip + comp_w).min(text_rect.right()),
                    ul_y,
                    1.5,
                    pal.accent,
                );
                caret_x_dip = (caret_x_dip + comp_w).min(text_rect.right() - 2.0);
            }
        }

        let clear_btn = DipRect::new(
            search_box.right() - 28.0,
            search_box.y + (search_box.h - 20.0) * 0.5,
            20.0,
            20.0,
        );
        let clear_hover = state.hovered == Some(HitTarget::SearchClear);
        if clear_hover {
            p.fill_rounded_rect(clear_btn, 5.0, pal.elevated_hover);
        }
        p.draw_icon_close(clear_btn.inset_all(4.5), pal.ink_secondary);
        hit_map.push(clear_btn, HitTarget::SearchClear);
    }

    if search_focused {
        p.draw_line(
            caret_x_dip + 1.0,
            text_rect.y + 9.0,
            caret_x_dip + 1.0,
            text_rect.bottom() - 9.0,
            1.5,
            pal.accent,
        );
    }

    POINT {
        x: p.scale.to_px_i32(caret_x_dip),
        y: p.scale.to_px_i32(search_box.bottom() + 2.0),
    }
}

#[cfg(not(feature = "panels-preview"))]
fn paint_left_grid(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    pane: DipRect,
    state: &mut Surface1State,
    available_thumbs: &HashSet<WindowId>,
    hit_map: &mut HitMap,
    badges: &mut Vec<Badge>,
) {
    let inner = grid_inner(pane);
    let filtered = state.filtered_candidate_indices();

    let (meta_row, mut rest) = inner.split_top(dim::SEGMENT_HEIGHT, dim::SCOPE_GAP);
    let (title, scope) = meta_row.split_right(dim::SCOPE_WIDTH, dim::SPACE_10);
    p.opacity = p.motion.change(Track::Count(0), filtered.len() as u64);
    p.draw_text(
        &format!("窗口   {}", filtered.len()),
        title,
        TextStyle::Heading,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    p.opacity = 1.;
    #[cfg(feature = "paper-ui")]
    if title.w > tokens::SIZE_240 {
        let active = match state.hovered {
            Some(
                HitTarget::CandidateCard(i)
                | HitTarget::MoveSelected(i, _)
                | HitTarget::RemoveSelected(i),
            ) => Some(i),
            _ if state.focus_zone == FocusZone::Grid => {
                filtered.get(state.focused_filtered_idx).copied()
            }
            _ => None,
        };
        if let Some(item) = active.and_then(|idx| state.candidates().get(idx)) {
            p.draw_text(
                &item.info.title,
                title.split_left(tokens::SIZE_96, tokens::SPACE_8).1,
                TextStyle::Caption,
                pal.ink_secondary,
                TextAlign::Left,
                true,
            );
        }
    }
    p.fill_rounded_rect(scope, dim::RADIUS_SEGMENT, pal.inset);
    let choice = scope.segment(2, usize::from(state.scope == WindowScope::TargetScreen));
    let slider = p.motion.rect(Track::Scope, choice);
    #[cfg(feature = "paper-ui")]
    paper::selected(p, slider, pal, tokens::TOGGLE_PICKED);
    #[cfg(not(feature = "paper-ui"))]
    p.fill_rounded_rect(slider, dim::RADIUS_CONTROL, pal.indicator);
    for (i, (key, label)) in [
        (WindowScope::AllScreens, "全部屏幕"),
        (WindowScope::TargetScreen, "仅目标屏"),
    ]
    .into_iter()
    .enumerate()
    {
        let btn = scope.segment(2, i);
        p.draw_text(
            label,
            btn,
            TextStyle::Small,
            if state.scope == key && cfg!(feature = "paper-ui") {
                pal.accent
            } else if state.scope == key {
                pal.ink_primary
            } else {
                pal.ink_secondary
            },
            TextAlign::Center,
            true,
        );
        hit_map.push(btn, HitTarget::Scope(key));
    }
    let alpha = p
        .motion
        .change(Track::Notice, u64::from(state.notice.is_some()));
    if let Some(notice) = state.notice.clone() {
        p.opacity = alpha;
        let (banner, next) = rest.split_top(34.0, 10.0);
        rest = next;
        let (bg, border, fg) = match notice.severity {
            NoticeSeverity::Info => (pal.accent_softer, pal.accent_ring, pal.accent),
            NoticeSeverity::Warning => (pal.amber_soft, pal.amber_ring, pal.amber),
            NoticeSeverity::Error => (pal.crimson_soft, pal.crimson_ring, pal.crimson),
        };
        p.fill_rounded_rect(banner, 7.0, bg);
        p.stroke_rounded_rect(banner, 7.0, p.one_px(), border);
        p.draw_text(
            &notice.text,
            DipRect::new(banner.x + 12.0, banner.y, banner.w - 38.0, banner.h),
            TextStyle::Small,
            fg,
            TextAlign::Left,
            true,
        );
        let close_btn = DipRect::new(banner.right() - 26.0, banner.y + 7.0, 20.0, 20.0);
        p.draw_icon_close(close_btn.inset_all(4.5), fg);
        hit_map.push(close_btn, HitTarget::DismissNotice);
        p.opacity = 1.;
    }

    let viewport = rest;

    let (cols, height, content_area, cards_h) = grid_geometry(viewport, state, filtered.len());
    p.push_clip(viewport);

    if filtered.is_empty() {
        #[cfg(feature = "paper-ui")]
        paper::empty(p, viewport, pal, state, hit_map);
        #[cfg(not(feature = "paper-ui"))]
        {
            let empty_box = DipRect::new(viewport.x, viewport.y + 12.0, content_area.w, 96.0);
            p.fill_rounded_rect(empty_box, 8.0, pal.inset);
            p.stroke_rounded_rect(empty_box, 8.0, p.one_px(), pal.border);
            let msg = if state.search.is_empty() {
                "当前范围内没有可排布的活动窗口"
            } else {
                "没有匹配搜索条件的窗口，可清除筛选或切换「全部屏幕」"
            };
            p.draw_text(
                msg,
                empty_box,
                TextStyle::Body,
                pal.ink_tertiary,
                TextAlign::Center,
                true,
            );
        }
    } else {
        for (filt_idx, &cand_idx) in filtered.iter().enumerate() {
            let cell = content_area.grid_cell(cols, CARD_GAP_DIP, CARD_GAP_DIP, height, filt_idx);
            if cell.bottom() < viewport.y - 20. {
                continue;
            }
            if cell.y > viewport.bottom() + 20. {
                break;
            }
            let item = &state.candidates()[cand_idx];
            let order = state.order_of(cand_idx);
            let is_selected = order.is_some();
            let is_uipi = item.info.elevated;

            let is_kbd_focus =
                state.focus_zone == FocusZone::Grid && filt_idx == state.focused_filtered_idx;
            let is_hover = state.hovered == Some(HitTarget::CandidateCard(cand_idx));

            let bg = if let Some(number) = order {
                #[cfg(feature = "paper-ui")]
                {
                    paper::position(number, pal.mode, [tokens::CARD_FIRST, tokens::CARD_SECOND])
                }
                #[cfg(not(feature = "paper-ui"))]
                {
                    let _ = number;
                    pal.accent_softer
                }
            } else if is_hover {
                pal.elevated_hover
            } else {
                pal.elevated
            };
            let border = if is_kbd_focus && !is_uipi {
                pal.accent
            } else if is_uipi {
                pal.amber_ring
            } else if is_selected {
                pal.accent
            } else {
                pal.border
            };

            {
                p.fill_rounded_rect(cell, 14., bg);
                let canvas = preview_rect(cell);
                p.fill_top_rounded_rect(canvas, 11., pal.inset);
                let display_tag = state.display_badge_tag(item.info.display_id);
                if !available_thumbs.contains(&item.info.identity.id) {
                    let size = canvas.h.min(42.);
                    p.app_icon(
                        item.info.identity.id.0,
                        &item.info.app_name,
                        DipRect::new(
                            canvas.x + (canvas.w - size) * 0.5,
                            canvas.y + (canvas.h - size) * 0.5,
                            size,
                            size,
                        ),
                        pal,
                    );
                }
                let footer = DipRect::new(cell.x + 12., canvas.bottom(), cell.w - 24., 56.);
                let icon = DipRect::new(footer.x, footer.y + 16., 24., 24.);
                p.app_icon(item.info.identity.id.0, &item.info.app_name, icon, pal);
                let text = footer.split_left(34., 0.).1;
                let sub = if is_uipi {
                    "需要管理员权限".to_string()
                } else {
                    format!("{} · {}", item.info.app_name, display_tag)
                };
                let badge_level = p.motion.value(
                    Track::Badge(item.info.identity.id.0),
                    if is_selected { 1. } else { 0. },
                );
                let diameter = if order.is_some_and(|v| v >= 100) {
                    30.
                } else {
                    24.
                };
                let rect = DipRect::new(
                    cell.right() - 10. - diameter,
                    cell.y + 10.,
                    diameter,
                    diameter,
                );
                if badge_level > 0. && rect.inset_all(-3.).intersect(viewport).is_some() {
                    badges.push(Badge {
                        id: item.info.identity.id.0,
                        rect,
                        label: Label::Order(order),
                        alpha: badge_level,
                        mode: pal.mode,
                    });
                }
                if cfg!(feature = "paper-ui")
                    && state.focus_zone == FocusZone::Grid
                    && item.valid
                    && !is_uipi
                    && cell.y >= viewport.y
                    && cell.bottom() <= viewport.bottom()
                    && let Some(key) =
                        keyboard::key_for_cell(cols, filt_idx, state.scroll_y, height)
                {
                    let mut key_rect = rect;
                    key_rect.x = cell.x + (cell.right() - rect.right());
                    badges.push(Badge {
                        id: item.info.identity.id.0,
                        rect: key_rect,
                        label: Label::Key(key, cand_idx),
                        alpha: 1.,
                        mode: pal.mode,
                    });
                }
                let width = text.w;
                p.draw_text(
                    #[cfg(feature = "paper-ui")]
                    &state.titles.label(
                        p.ctx,
                        cand_idx,
                        &item.info.title,
                        TextStyle::BodyMedium,
                        width,
                    ),
                    #[cfg(not(feature = "paper-ui"))]
                    &item.info.title,
                    DipRect::new(text.x, text.y + 7., width, 21.),
                    TextStyle::BodyMedium,
                    pal.ink_primary,
                    TextAlign::Left,
                    true,
                );
                p.draw_text(
                    &sub,
                    DipRect::new(text.x, text.y + 29., width, 18.),
                    TextStyle::Caption,
                    if is_uipi {
                        pal.amber
                    } else if cfg!(feature = "paper-ui") && is_selected {
                        pal.ink_primary
                    } else {
                        pal.ink_secondary
                    },
                    TextAlign::Left,
                    true,
                );
                p.stroke_rounded_rect(
                    cell,
                    14.0,
                    if is_kbd_focus && cfg!(feature = "paper-ui") {
                        (p.one_px() * 2.).max(2.)
                    } else if is_selected {
                        (p.one_px() * 1.5).max(1.5)
                    } else {
                        p.one_px()
                    },
                    border,
                );

                if let Some(vis_card) = cell.intersect(viewport) {
                    hit_map.push(vis_card, HitTarget::CandidateCard(cand_idx));
                }
            }
        }
    }

    paint_grid_end(p, pal, state, hit_map, viewport, content_area, cards_h);
}

fn paint_grid_end(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    state: &Surface1State,
    hit_map: &mut HitMap,
    viewport: DipRect,
    content_area: DipRect,
    cards_h: f32,
) {
    let content_h = content_area.h;
    if !state.minimized_windows.is_empty() {
        let disc_y = content_area.y + cards_h + 14.0;
        let trigger = DipRect::new(content_area.x, disc_y, content_area.w, 32.0);
        let hovered = state.hovered == Some(HitTarget::ToggleMinimized);
        p.fill_rounded_rect(
            trigger,
            7.0,
            if hovered {
                pal.elevated_hover
            } else {
                pal.inset
            },
        );

        let text = format!("已最小化的窗口 · {}", state.minimized_windows.len());
        p.draw_text_tabular(
            &text,
            DipRect::new(trigger.x + 12.0, trigger.y, trigger.w - 40.0, trigger.h),
            TextStyle::Small,
            pal.ink_secondary,
            TextAlign::Left,
            true,
        );
        p.draw_icon_chevron(
            DipRect::new(trigger.right() - 26.0, trigger.y + 9.0, 14.0, 14.0),
            state.minimized_expanded,
            pal.ink_tertiary,
        );
        if let Some(vis_trig) = trigger.intersect(viewport) {
            hit_map.push(vis_trig, HitTarget::ToggleMinimized);
        }

        if state.minimized_expanded {
            let list_area = DipRect::new(
                content_area.x,
                trigger.bottom() + 8.0,
                content_area.w,
                content_h,
            );
            for (idx, mw) in state.minimized_windows.iter().enumerate() {
                let pill = list_area.grid_cell(2, 8.0, 6.0, 26.0, idx);
                p.fill_rounded_rect(pill, 6.0, pal.elevated);
                p.stroke_rounded_rect(pill, 6.0, p.one_px(), pal.border);
                let tag = state.display_short_tag(mw.display_id);
                let label = format!("{} · {} ({})", mw.app_name, mw.title, tag);
                p.draw_text(
                    &label,
                    pill.inset(10.0, 0.0),
                    TextStyle::Caption,
                    pal.ink_secondary,
                    TextAlign::Left,
                    true,
                );
            }
        }
    }

    p.pop_clip();
    if state.max_scroll_y > 1.0 {
        let track = DipRect::new(
            viewport.right() - 5.0,
            viewport.y + 2.0,
            4.0,
            viewport.h - 4.0,
        );
        let ratio = (viewport.h / content_h).clamp(0.12, 1.0);
        let thumb_h = (track.h * ratio).max(24.0);
        let frac = state.scroll_y / state.max_scroll_y;
        let thumb_y = track.y + (track.h - thumb_h) * frac;
        p.fill_rounded_rect(
            DipRect::new(track.x, thumb_y, track.w, thumb_h),
            2.0,
            pal.scrollbar_thumb,
        );
    }
}

#[cfg(not(feature = "panels-preview"))]
fn paint_right_inspector(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    pane: DipRect,
    state: &mut Surface1State,
    hit_map: &mut HitMap,
) {
    let compact = pane.h < dim::INSPECTOR_COMPACT_LIMIT;
    let by_height = |regular, reduced| if compact { reduced } else { regular };
    let (scroll_pane, commit_dock) = pane.split_bottom(
        by_height(dim::COMMIT_DOCK_HEIGHT, dim::COMMIT_DOCK_COMPACT_HEIGHT),
        1.,
    );
    let pad = if pane.w < 305. {
        dim::INSPECTOR_NARROW_INSET
    } else {
        dim::INSPECTOR_INSET
    };
    let mut top_area =
        scroll_pane.inset(pad, by_height(dim::SPACE_20, dim::INSPECTOR_COMPACT_INSET));
    if !compact {
        let (hdr, next) =
            top_area.split_top(dim::INSPECTOR_HEADER_HEIGHT, dim::INSPECTOR_HEADER_GAP);
        top_area = next;
        p.draw_text(
            "目标显示器",
            hdr,
            TextStyle::BodySemiBold,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );
    }
    let (disp_map, next) = top_area.split_top(
        by_height(dim::DISPLAY_HEIGHT, dim::DISPLAY_COMPACT_HEIGHT),
        by_height(dim::INSPECTOR_DISPLAY_GAP, dim::INSPECTOR_GAP_COMPACT),
    );
    paint_display_minimap(p, pal, disp_map, state, hit_map);
    top_area = next;
    if !compact {
        let (hdr, next) =
            top_area.split_top(dim::INSPECTOR_HEADER_HEIGHT, dim::INSPECTOR_HEADER_GAP);
        top_area = next;
        p.draw_text(
            "布局",
            hdr,
            TextStyle::BodySemiBold,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );
    }
    let (lay_row, next) = top_area.split_top(
        by_height(dim::LAYOUT_HEIGHT, dim::LAYOUT_COMPACT_HEIGHT),
        by_height(dim::INSPECTOR_LAYOUT_GAP, dim::INSPECTOR_GAP_COMPACT),
    );
    top_area = next;
    p.fill_rounded_rect(lay_row, dim::RADIUS_SEGMENT_LARGE, pal.inset);
    let layout_opts = [
        (ArrangementKind::Automatic, "自动"),
        (ArrangementKind::Columns, "等宽"),
        (ArrangementKind::MainAndOthers, "主辅"),
        (ArrangementKind::Grid, "网格"),
    ];
    let active_idx = layout_opts
        .iter()
        .position(|(k, _)| state.layout_kind == *k)
        .unwrap_or(0);
    let slider = p.motion.rect(
        Track::Layout,
        lay_row.segment(layout_opts.len(), active_idx),
    );
    #[cfg(feature = "paper-ui")]
    paper::selected(p, slider, pal, tokens::TOGGLE_PICKED);
    #[cfg(not(feature = "paper-ui"))]
    p.fill_rounded_rect(slider, dim::RADIUS_INDICATOR, pal.indicator);
    for (idx, (kind, label)) in layout_opts.iter().enumerate() {
        let btn = lay_row.segment(layout_opts.len(), idx);
        let tint = if active_idx == idx {
            pal.accent
        } else if state.hovered == Some(HitTarget::LayoutKind(*kind)) {
            pal.ink_primary
        } else {
            pal.ink_secondary
        };
        let caption = if compact {
            btn
        } else {
            p.draw_layout_glyph(
                DipRect::new(
                    btn.x + btn.w * 0.5 - dim::LAYOUT_ICON_WIDTH * 0.5,
                    btn.y + dim::LAYOUT_ICON_TOP,
                    dim::LAYOUT_ICON_WIDTH,
                    dim::LAYOUT_ICON_HEIGHT,
                ),
                *kind,
                tint,
            );
            btn.split_top(dim::LAYOUT_CAPTION_TOP, 0.).1
        };
        p.draw_text(
            label,
            caption,
            TextStyle::Small,
            tint,
            TextAlign::Center,
            true,
        );
        hit_map.push(btn, HitTarget::LayoutKind(*kind));
    }
    let preview = state.evaluate_preview();
    let preview_h = if compact {
        (top_area.h - 102.).clamp(0., 90.)
    } else {
        (top_area.h - 125.).clamp(65., 140.)
    };
    let (prev_box, next) = top_area.split_top(
        if preview_h < 42. { 0. } else { preview_h },
        if compact { 6. } else { 16. },
    );
    let (q_hdr, mut q_rest) = next.split_top(24., 5.);
    let max_rows = ((q_rest.h + 5.) / 35.).floor() as usize;
    let ordered_indices = state.selected_candidate_indices();
    state.queue_limit = ordered_indices.len().saturating_sub(max_rows);
    if let Some(order) = state.reveal_selected.take()
        && max_rows > 0
    {
        state.queue_offset = state
            .queue_offset
            .clamp(order.saturating_sub(max_rows), order - 1);
    }
    state.queue_offset = state.queue_offset.min(state.queue_limit);
    if state.queue_limit > 0 && max_rows > 0 {
        let (rows, bar) = q_rest.split_right(3., 5.);
        q_rest = rows;
        let h = bar.h * max_rows as f32 / ordered_indices.len() as f32;
        p.fill_rounded_rect(
            DipRect::new(
                bar.x,
                bar.y + (bar.h - h) * state.queue_offset as f32 / state.queue_limit as f32,
                3.,
                h,
            ),
            1.5,
            pal.scrollbar_thumb,
        );
    }
    let selected = state.selected();
    if prev_box.h >= 42. {
        #[cfg(feature = "paper-ui")]
        p.fill_rounded_rect(
            prev_box,
            tokens::RADIUS_TILE,
            rgba(tokens::PREVIEW_FILL, pal.mode),
        );
        #[cfg(not(feature = "paper-ui"))]
        p.fill_rounded_rect(prev_box, 13., pal.accent_ring);
        if preview.areas.is_empty() || selected.is_empty() {
            #[cfg(not(feature = "paper-ui"))]
            p.fill_rounded_rect(prev_box, 13., pal.inset);
            #[cfg(feature = "paper-ui")]
            {
                p.stroke_rounded_rect(prev_box, tokens::RADIUS_TILE, p.one_px(), pal.divider);
            }
            let message = if cfg!(feature = "paper-ui") && state.candidates().is_empty() {
                "选择窗口后在这里预览布局"
            } else {
                &preview.message
            };
            p.draw_text(
                message,
                prev_box.inset_all(8.),
                TextStyle::Small,
                pal.ink_secondary,
                TextAlign::Center,
                true,
            );
        } else if let Some(display) = state.target_display_area() {
            let slots = selected.iter().zip(preview.areas.iter());
            #[cfg(feature = "paper-ui")]
            let slots = slots.enumerate();
            for pair in slots {
                #[cfg(feature = "paper-ui")]
                let (pos, (item, area)) = pair;
                #[cfg(not(feature = "paper-ui"))]
                let (item, area) = pair;
                let id = item.info.identity.id.0;
                let dest = project_rect_into(*area, display.work_area, prev_box.inset_all(3.))
                    .inset_all(1.);
                let slot = p.motion.rect(Track::Preview(id), dest);
                #[cfg(feature = "paper-ui")]
                paper::preview(p, slot, pos + 1, pal, id, &item.info.app_name);
                #[cfg(not(feature = "paper-ui"))]
                {
                    p.fill_rounded_rect(
                        slot,
                        slot.h.min(slot.w).min(20.) * 0.5,
                        pal.hud_bg_solid.with_alpha(0.83),
                    );
                    p.push_clip(slot);
                    let label = slot.h > 64. && slot.w > 65.;
                    let size = (slot.w.min(slot.h) - 6.).clamp(0., 26.);
                    if size > 6. {
                        p.app_icon(
                            id,
                            &item.info.app_name,
                            DipRect::new(
                                slot.x + (slot.w - size) / 2.,
                                slot.y + (slot.h - size) / 2. - if label { 12. } else { 0. },
                                size,
                                size,
                            ),
                            pal,
                        );
                    }
                    if label {
                        p.draw_text(
                            &item.info.app_name,
                            DipRect::new(
                                slot.x + 4.,
                                slot.y + slot.h * 0.5 + 10.,
                                slot.w - 8.,
                                20.,
                            ),
                            TextStyle::Caption,
                            pal.ink_primary,
                            TextAlign::Center,
                            true,
                        );
                    }
                    p.pop_clip()
                }
            }
        }
    }
    p.opacity = p.motion.change(Track::Count(1), selected.len() as u64);
    p.draw_text(
        &format!("已选窗口   {}", selected.len()),
        q_hdr,
        TextStyle::BodySemiBold,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    p.opacity = 1.;
    if selected.len() > 1 {
        let rot = q_hdr.split_right(64., 0.).1;
        if state.hovered == Some(HitTarget::RotateSelected) {
            p.fill_rounded_rect(rot, 6., pal.elevated_hover)
        }
        p.draw_icon_swap(
            DipRect::new(rot.x + 6., rot.y + 4., 16., 16.),
            pal.ink_secondary,
        );
        p.draw_text(
            if selected.len() == 2 {
                "交换"
            } else {
                "轮换"
            },
            rot.inset(6., 0.),
            TextStyle::Small,
            pal.ink_secondary,
            TextAlign::Right,
            true,
        );
        hit_map.push(rot, HitTarget::RotateSelected);
    }
    for (pos, &cand_idx) in ordered_indices
        .iter()
        .enumerate()
        .skip(state.queue_offset)
        .take(max_rows)
    {
        let (row, next_r) = q_rest.split_top(30.0, 5.0);
        q_rest = next_r;
        let item = &state.candidates()[cand_idx];
        p.app_icon(
            item.info.identity.id.0,
            &item.info.app_name,
            DipRect::new(row.x + 29., row.y + 6., 18., 18.),
            pal,
        );

        #[cfg(feature = "paper-ui")]
        {
            let width = if pos >= 99 {
                tokens::SIZE_28
            } else {
                tokens::SIZE_22
            };
            let badge = DipRect::new(
                row.x + (tokens::SIZE_28 - width) * 0.5,
                row.y + tokens::SPACE_4,
                width,
                tokens::SIZE_22,
            );
            paper::badge(p, badge, pos + 1, pal.mode);
        }
        #[cfg(not(feature = "paper-ui"))]
        {
            let ord_badge = DipRect::new(row.x + 6.0, row.y + 5.5, 19.0, 19.0);
            p.fill_rounded_rect(ord_badge, 10.0, pal.inset);
            p.draw_text_tabular(
                &(pos + 1).to_string(),
                ord_badge,
                TextStyle::Caption,
                pal.accent,
                TextAlign::Center,
                true,
            );
        }
        let title_width = (row.w - 128.0).max(20.0);
        p.draw_text(
            #[cfg(feature = "paper-ui")]
            &state.titles.label(
                p.ctx,
                cand_idx,
                &item.info.title,
                TextStyle::Caption,
                title_width,
            ),
            #[cfg(not(feature = "paper-ui"))]
            &item.info.title,
            DipRect::new(row.x + 55.0, row.y, title_width, row.h),
            TextStyle::Caption,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );

        let rm_btn = DipRect::new(row.right() - 24.0, row.y + 4.5, 20.0, 21.0);
        let dn_btn = DipRect::new(row.right() - 46.0, row.y + 4.5, 20.0, 21.0);
        let up_btn = DipRect::new(row.right() - 68.0, row.y + 4.5, 20.0, 21.0);

        let can_up = pos > 0;
        let can_dn = pos + 1 < ordered_indices.len();
        paint_mini_icon_btn(
            p,
            pal,
            up_btn,
            MiniOrderGlyph::Up,
            can_up,
            state.hovered == Some(HitTarget::MoveSelected(cand_idx, -1)),
        );
        paint_mini_icon_btn(
            p,
            pal,
            dn_btn,
            MiniOrderGlyph::Down,
            can_dn,
            state.hovered == Some(HitTarget::MoveSelected(cand_idx, 1)),
        );
        paint_mini_icon_btn(
            p,
            pal,
            rm_btn,
            MiniOrderGlyph::Close,
            true,
            state.hovered == Some(HitTarget::RemoveSelected(cand_idx)),
        );

        if can_up {
            hit_map.push(up_btn, HitTarget::MoveSelected(cand_idx, -1));
        }
        if can_dn {
            hit_map.push(dn_btn, HitTarget::MoveSelected(cand_idx, 1));
        }
        hit_map.push(rm_btn, HitTarget::RemoveSelected(cand_idx));
    }

    let commit_in = commit_dock.inset(
        pad,
        by_height(dim::COMMIT_INSET, dim::INSPECTOR_COMPACT_INSET),
    );
    let (toggle_row, btn) = commit_in.split_bottom(
        by_height(dim::COMMIT_HEIGHT, dim::COMMIT_COMPACT_HEIGHT),
        by_height(dim::COMMIT_GAP, dim::SPACE_6),
    );
    p.draw_icon_link(
        DipRect::new(
            toggle_row.x,
            toggle_row.y + (toggle_row.h - 16.) / 2.,
            16.,
            16.,
        ),
        pal.ink_primary,
    );
    p.draw_text(
        "创建活组",
        toggle_row.split_left(24., 0.).1,
        TextStyle::Body,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    let toggle = toggle_row.switch_at(toggle_row.right() - dim::SWITCH_WIDTH);
    p.switch(pal, toggle, state.create_live_group, 0);
    hit_map.push(toggle_row, HitTarget::ToggleLiveGroup);
    let enabled = preview.can_confirm;
    let hovered = enabled && state.hovered == Some(HitTarget::CommitArrange);
    let amount = p.motion.value(Track::Commit, if enabled { 1. } else { 0. });
    p.fill_rounded_rect(
        btn,
        dim::RADIUS_TILE,
        pal.elevated.mix(
            if hovered {
                pal.accent_strong
            } else {
                pal.primary
            },
            amount,
        ),
    );
    if !enabled {
        p.stroke_rounded_rect(btn, dim::RADIUS_SMALL, p.one_px(), pal.border);
    }
    let label = if enabled {
        if state.create_live_group {
            "排布并创建活组   ↵".into()
        } else {
            format!("排布 {} 个窗口   ↵", selected.len())
        }
    } else if selected.len() >= 2 {
        preview.message
    } else {
        "选择至少 2 个窗口".into()
    };
    p.draw_text(
        &label,
        btn,
        TextStyle::BodySemiBold,
        if enabled {
            pal.ink_inverse
        } else {
            pal.ink_tertiary
        },
        TextAlign::Center,
        true,
    );
    if enabled {
        hit_map.push(btn, HitTarget::CommitArrange);
    }
}

#[cfg(not(feature = "panels-preview"))]
#[derive(Clone, Copy)]
enum MiniOrderGlyph {
    Up,
    Down,
    Close,
}

#[cfg(not(feature = "panels-preview"))]
fn paint_mini_icon_btn(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    rect: DipRect,
    glyph: MiniOrderGlyph,
    enabled: bool,
    hovered: bool,
) {
    if enabled && hovered {
        p.fill_rounded_rect(rect, 4.5, pal.elevated_hover);
    }
    let color = if enabled {
        pal.ink_secondary
    } else {
        pal.ink_tertiary.with_alpha(0.32)
    };
    let icon_rect = rect.inset(4.5, 5.0);
    match glyph {
        MiniOrderGlyph::Up => p.draw_icon_chevron(icon_rect, true, color),
        MiniOrderGlyph::Down => p.draw_icon_chevron(icon_rect, false, color),
        MiniOrderGlyph::Close => p.draw_icon_close(icon_rect, color),
    }
}

#[cfg(not(feature = "panels-preview"))]
fn paint_display_minimap(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    area: DipRect,
    state: &Surface1State,
    hit_map: &mut HitMap,
) {
    #[cfg(feature = "paper-ui")]
    {
        p.fill_rounded_rect(area, tokens::RADIUS_TILE, pal.elevated);
        p.stroke_rounded_rect(area, tokens::RADIUS_TILE, p.one_px(), pal.divider);
    }
    #[cfg(not(feature = "paper-ui"))]
    p.fill_rounded_rect(area, dim::RADIUS_SEGMENT_LARGE, pal.inset);
    let count = state.displays.len();
    if let Some(idx) = state
        .displays
        .iter()
        .position(|d| d.id == state.target_display)
    {
        let slider = p.motion.rect(Track::Display, area.segment(count, idx));
        #[cfg(feature = "paper-ui")]
        paper::selected(p, slider, pal, tokens::TAB_FILL);
        #[cfg(not(feature = "paper-ui"))]
        p.fill_rounded_rect(slider, dim::RADIUS_INDICATOR, pal.indicator);
    }
    for (idx, d) in state.displays.iter().enumerate() {
        let tile = area.segment(count, idx);
        let target = HitTarget::DisplayTile(d.id);
        let color = if d.id == state.target_display {
            pal.accent
        } else if state.hovered == Some(target) {
            pal.ink_primary
        } else {
            pal.ink_secondary
        };
        let title = if count > 2 {
            format!("屏幕 {}", idx + 1)
        } else if d.is_primary {
            "主屏幕".into()
        } else {
            "副屏幕".into()
        };
        let label = if tile.w > 110. && tile.h > 40. {
            let icon = DipRect::new(tile.x + 12., tile.y + (tile.h - 18.) / 2., 20., 14.);
            p.stroke_rounded_rect(icon, dim::RADIUS_DISPLAY, 1.5, color);
            p.draw_line(
                icon.x + 5.,
                icon.bottom() + 4.,
                icon.x + 15.,
                icon.bottom() + 4.,
                1.5,
                color,
            );
            let text = tile.split_left(37., 0.).1;
            p.draw_text_tabular(
                &format!("{} × {}", d.bounds.width, d.bounds.height),
                DipRect::new(
                    text.x,
                    text.y + dim::DISPLAY_DETAIL_TOP,
                    text.w,
                    dim::DISPLAY_DETAIL_HEIGHT,
                ),
                TextStyle::Caption,
                if cfg!(feature = "paper-ui") {
                    color
                } else {
                    pal.ink_secondary
                },
                TextAlign::Center,
                true,
            );
            DipRect::new(
                text.x,
                text.y + dim::DISPLAY_LABEL_TOP,
                text.w,
                dim::DISPLAY_LABEL_HEIGHT,
            )
        } else {
            tile
        };
        p.draw_text(
            &title,
            label,
            TextStyle::Small,
            color,
            TextAlign::Center,
            true,
        );
        hit_map.push(tile, target);
    }
}
#[cfg(not(feature = "panels-preview"))]
fn paint_bottom_strip(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    footer: DipRect,
    state: &Surface1State,
    hit_map: &mut HitMap,
) {
    let row = footer.inset(18.0, 9.0);
    let has_snaps = !state.snapshots.is_empty();

    if state.stage.is_some() && row.w < 600. {
        crate::stage::entry(p, pal, row, state, hit_map);
        return;
    }
    let (left_area, hints_area) =
        row.split_right(if state.stage.is_some() { 320. } else { 238. }, 14.0);

    #[cfg(feature = "paper-ui")]
    let (kbd_w, summary_text) = {
        use crate::d2d::typography;
        let width = typography::key_width(p.ctx, &state.undo_shortcut).max(tokens::SIZE_48);
        let summary = typography::short_action(
            p.ctx,
            left_area.w - width - tokens::SIZE_48,
            "撤销上次排布",
            TextStyle::Small,
        );
        (width, summary)
    };
    #[cfg(not(feature = "paper-ui"))]
    let summary_text = "撤销上次排布";
    #[cfg(not(feature = "paper-ui"))]
    let kbd_w = (p.measure_text_width(&state.undo_shortcut, TextStyle::MonoSmall, 140.0) + 14.0)
        .clamp(46.0, 148.0);
    let text_w = p
        .measure_text_width(
            summary_text,
            TextStyle::Small,
            (left_area.w - kbd_w - 50.0).max(80.0),
        )
        .ceil();
    let pill_w = (28.0 + text_w + kbd_w + 18.0).min(left_area.w);
    let pill = DipRect::new(left_area.x, row.y, pill_w, row.h);
    let undo_hover = has_snaps && state.hovered == Some(HitTarget::UndoLatest);

    p.fill_rounded_rect(
        pill,
        6.5,
        if !has_snaps {
            pal.inset
        } else if undo_hover {
            pal.elevated_hover
        } else {
            pal.elevated
        },
    );
    p.stroke_rounded_rect(
        pill,
        6.5,
        p.one_px(),
        if undo_hover {
            pal.accent_ring
        } else if has_snaps {
            pal.border
        } else {
            pal.divider
        },
    );

    p.draw_icon_undo(
        DipRect::new(pill.x + 9.0, pill.y + (pill.h - 13.0) * 0.5, 13.0, 13.0),
        if has_snaps {
            pal.accent
        } else {
            pal.ink_tertiary
        },
    );
    let msg_x = pill.x + 28.0;
    let kbd_rect = DipRect::new(
        pill.right() - kbd_w - 6.0,
        pill.y + 4.0,
        kbd_w,
        pill.h - 8.0,
    );
    p.draw_text(
        summary_text,
        DipRect::new(msg_x, pill.y, (kbd_rect.x - msg_x - 8.0).max(20.0), pill.h),
        TextStyle::Small,
        if has_snaps {
            pal.ink_primary
        } else {
            pal.ink_tertiary
        },
        TextAlign::Left,
        true,
    );
    p.fill_rounded_rect(kbd_rect, 4.0, pal.kbd_bg);
    p.stroke_rounded_rect(kbd_rect, 4.0, p.one_px(), pal.kbd_border);
    p.draw_text_tabular(
        &state.undo_shortcut,
        kbd_rect,
        TextStyle::shortcut(&state.undo_shortcut),
        if has_snaps {
            pal.kbd_ink
        } else {
            pal.ink_tertiary
        },
        TextAlign::Center,
        true,
    );
    if has_snaps {
        hit_map.push(pill, HitTarget::UndoLatest);
    }

    if state.stage.is_some() {
        crate::stage::entry(p, pal, hints_area, state, hit_map);
        #[cfg(not(feature = "paper-ui"))]
        return;
    }
    #[cfg(feature = "paper-ui")]
    {
        let available = if state.stage.is_some() {
            left_area
        } else {
            row
        };
        let (_, rail) = available.split_left(pill.w, tokens::HINT_GAP);
        let hints: &[(&str, &str)] = if keyboard::alt_guide(state) {
            &[
                ("L", "范围"),
                ("M", "切屏"),
                ("G", "活组"),
                ("S", "轮换"),
                ("↑↓", "排序"),
                ("0–3", "自动 / 等宽 / 主辅 / 网格"),
            ]
        } else if state.focus_zone == FocusZone::Search {
            &[
                ("↓", "进入列表"),
                ("Shift+Enter", "勾选后继续"),
                ("Esc", "返回"),
            ]
        } else {
            &[
                ("↑↓←→", "移动"),
                ("Space", "勾选"),
                ("Alt", "按住查看快捷键"),
                ("Esc", "收起"),
            ]
        };
        paper::key_hints(p, rail, pal, hints, TextAlign::Right);
    }
    #[cfg(not(feature = "paper-ui"))]
    {
        let hints = [
            ("↑↓←→", "移动", 44.0, 32.0),
            ("Space", "勾选", 46.0, 32.0),
            ("Esc", "收起", 34.0, 28.0),
        ];
        let mut hx = hints_area.right();
        for (key, desc, kw, dw) in hints.iter().rev() {
            let label_r = DipRect::new(hx - dw, row.y, *dw, row.h);
            p.draw_text(
                desc,
                label_r,
                TextStyle::Caption,
                pal.ink_tertiary,
                TextAlign::Right,
                true,
            );
            let key_r = DipRect::new(label_r.x - kw - 3.0, row.y + 4.5, *kw, row.h - 9.0);
            p.fill_rounded_rect(key_r, 4.0, pal.kbd_bg);
            p.stroke_rounded_rect(key_r, 4.0, p.one_px(), pal.kbd_border);
            p.draw_text(
                key,
                key_r,
                TextStyle::MonoSmall,
                pal.kbd_ink,
                TextAlign::Center,
                true,
            );
            hx = key_r.x - 10.0;
        }
    }
}

fn dispatch_action(inner: &HudInner, action: HudAction) {
    inner.action_queue.borrow_mut().push_back(action);
    unsafe {
        let _ = PostMessageW(
            Some(inner.host_hwnd),
            WM_APP_HUD_ACTION,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

fn ensure_focused_card_visible(state: &mut Surface1State, vp: DipRect) {
    let viewport_h = vp.h;
    let height = card_height(vp);
    if viewport_h <= 1.0 {
        return;
    }
    let row = state.focused_filtered_idx / columns(vp.w);
    let card_top = row as f32 * (height + CARD_GAP_DIP);
    let card_bottom = card_top + height;
    if card_top < state.scroll_y {
        state.scroll_y = card_top;
    } else if card_bottom > state.scroll_y + viewport_h {
        state.scroll_y = (card_bottom - viewport_h).clamp(0.0, state.max_scroll_y);
    }
}

fn update_ime_position(hwnd: HWND, caret_px: POINT) {
    unsafe {
        let himc = ImmGetContext(hwnd);
        if himc.0.is_null() {
            return;
        }
        let form = COMPOSITIONFORM {
            dwStyle: CFS_POINT,
            ptCurrentPos: caret_px,
            rcArea: Default::default(),
        };
        let _ = ImmSetCompositionWindow(himc, &form);
        let candidate = CANDIDATEFORM {
            dwStyle: CFS_CANDIDATEPOS,
            ptCurrentPos: caret_px,
            ..Default::default()
        };
        let _ = ImmSetCandidateWindow(himc, &candidate);
        let _ = ImmReleaseContext(hwnd, himc);
    }
}

fn read_ime_string(
    hwnd: HWND,
    flag: windows::Win32::UI::Input::Ime::IME_COMPOSITION_STRING,
) -> Option<String> {
    unsafe {
        let himc = ImmGetContext(hwnd);
        if himc.0.is_null() {
            return None;
        }
        let byte_len = ImmGetCompositionStringW(himc, flag, None, 0);
        let text = if byte_len > 0 {
            let u16_len = (byte_len as usize) / 2;
            let mut buf = vec![0u16; u16_len];
            let read = ImmGetCompositionStringW(
                himc,
                flag,
                Some(buf.as_mut_ptr().cast::<c_void>()),
                byte_len as u32,
            );
            if read > 0 {
                let count = ((read as usize) / 2).min(buf.len());
                Some(String::from_utf16_lossy(&buf[..count]))
            } else {
                None
            }
        } else {
            Some(String::new())
        };
        let _ = ImmReleaseContext(hwnd, himc);
        text
    }
}

fn read_ime_cursor(hwnd: HWND) -> usize {
    unsafe {
        let himc = ImmGetContext(hwnd);
        if himc.0.is_null() {
            return 0;
        }
        let pos = ImmGetCompositionStringW(himc, GCS_CURSORPOS, None, 0);
        let _ = ImmReleaseContext(hwnd, himc);
        pos.max(0) as usize
    }
}

unsafe extern "system" fn hud_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<HudInner>;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let cell = unsafe { &*ptr };

    match msg {
        WM_ERASEBKGND => LRESULT(1),
        windows::Win32::UI::WindowsAndMessaging::WM_MOVE => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                inner.badges.reposition();
            }
            LRESULT(0)
        }
        WM_NCLBUTTONDBLCLK => LRESULT(0),
        #[cfg(feature = "panels-preview")]
        windows::Win32::UI::WindowsAndMessaging::WM_DPICHANGED => {
            if lparam.0 != 0
                && let Ok(mut inner) = cell.try_borrow_mut()
            {
                let rect = unsafe { *(lparam.0 as *const windows::Win32::Foundation::RECT) };
                panels_preview::change_dpi(
                    hwnd,
                    &mut inner,
                    rect,
                    (wparam.0 as u32 & 0xffff).max(96),
                );
            }
            LRESULT(0)
        }
        WM_NCHITTEST => {
            let mut pt = POINT {
                x: (lparam.0 & 0xFFFF) as i16 as i32,
                y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
            };
            let _ = unsafe { ScreenToClient(hwnd, &mut pt) };
            let is_caption = if let Ok(inner) = cell.try_borrow()
                && inner.visible
            {
                let scale = DpiScale::from_dpi(inner.dpi);
                let x_dip = scale.to_dip(pt.x as f32);
                let y_dip = scale.to_dip(pt.y as f32);
                inner.hit_map.hit_test(x_dip, y_dip).is_none()
                    && !inner.cards_viewport_dip.contains(x_dip, y_dip)
            } else {
                false
            };
            LRESULT(if is_caption { HTCAPTION } else { HTCLIENT } as isize)
        }
        WM_NCMOUSEMOVE => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
                && inner
                    .state
                    .as_mut()
                    .is_some_and(|s| s.hovered.take().is_some())
            {
                paint_hud_frame(&mut inner);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        windows::Win32::UI::WindowsAndMessaging::WM_TIMER if wparam.0 == STAGE_TIMER => {
            if let Ok(inner) = cell.try_borrow()
                && inner
                    .state
                    .as_ref()
                    .is_some_and(Surface1State::stage_controls)
            {
                dispatch_action(
                    &inner,
                    HudAction::Stage(paneset_protocol::Command::StageStatus),
                );
            }
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_TIMER if wparam.0 == crate::motion::TIMER => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                paint_hud_frame(&mut inner);
            }
            LRESULT(0)
        }
        WM_SCROLL_READY => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
                && let Some(frame) = inner.thumbnails.ready()
            {
                let opening = inner.preview_started.take();
                let viewport = inner.cards_viewport_dip;
                if opening.is_none()
                    && let Some(state) = inner.state.as_mut()
                    && let Some(offset) = frame.offset
                {
                    state.scroll_y = offset;
                    update_scroll_focus(state, viewport);
                }
                inner.available_thumbs = frame.available;
                let start = Instant::now();
                paint_hud_frame(&mut inner);
                if let Some(opened) = opening {
                    tracing::info!(
                        "hud_previews ready_ms={:.2} worker_ms={:.2} thumbs={}",
                        opened.elapsed().as_secs_f64() * 1000.,
                        frame.elapsed_ms,
                        inner.available_thumbs.len()
                    );
                } else {
                    inner.last_scroll_ms =
                        (frame.elapsed_ms, start.elapsed().as_secs_f64() * 1000.);
                    #[cfg(feature = "dwm-profile")]
                    if let Some(surface) = inner.surface.as_ref() {
                        let (end, present) = surface.submission_us;
                        inner.thumbnails.last_timing.end_draw_us = end;
                        inner.thumbnails.last_timing.present_us = present;
                    }
                }
                start_scroll(hwnd, &mut inner);
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let _ = unsafe { ValidateRect(Some(hwnd), None) };
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                if inner.pending_scroll.is_some() {
                    start_scroll(hwnd, &mut inner);
                } else if inner.thumbnails.scrolling().is_none() {
                    paint_hud_frame(&mut inner);
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                hide_hud_inner(hwnd, &mut inner);
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            let active = (wparam.0 & 0xFFFF) as u32;
            if active == WA_INACTIVE
                && let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
                && !inner.showing
                && !inner
                    .state
                    .as_ref()
                    .is_some_and(Surface1State::stage_controls)
            {
                hide_hud_inner(hwnd, &mut inner);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_IME_STARTCOMPOSITION => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                let caret = inner.search_caret_px;
                #[cfg(feature = "panels-preview")]
                {
                    inner.focus_before_ime = inner.state.as_ref().map(|s| s.focus_zone);
                }
                if let Some(state) = &mut inner.state
                    && !state.stage_controls()
                {
                    state.focus_zone = FocusZone::Search;
                    state.search.start_composition();
                }
                update_ime_position(hwnd, caret);
                if inner.visible {
                    render_and_sync_hud(hwnd, &mut inner);
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_IME_COMPOSITION => {
            let bits = lparam.0 as u32;
            let mut forward_lparam = lparam;
            if let Ok(mut inner) = cell.try_borrow_mut() {
                let mut changed = false;
                if (bits & GCS_RESULTSTR.0) != 0 {
                    if let Some(committed) = read_ime_string(hwnd, GCS_RESULTSTR)
                        && let Some(state) = &mut inner.state
                        && state.search.commit_composition(&committed)
                    {
                        state.search_changed();
                        changed = true;
                    }
                    // Strip GCS_RESULTSTR before forwarding so DefWindowProcW does not
                    // also synthesize duplicate WM_CHAR events for committed Chinese text.
                    forward_lparam = LPARAM((bits & !GCS_RESULTSTR.0) as isize);
                }
                let composition_bits = if cfg!(feature = "paper-ui") {
                    GCS_COMPSTR.0 | GCS_CURSORPOS.0
                } else {
                    GCS_COMPSTR.0
                };
                if (bits & composition_bits) != 0 {
                    let comp = read_ime_string(hwnd, GCS_COMPSTR).unwrap_or_default();
                    let cursor = read_ime_cursor(hwnd);
                    #[cfg(feature = "paper-ui")]
                    let cursor = crate::d2d::typography::utf16_to_chars(&comp, cursor);
                    if let Some(state) = &mut inner.state {
                        state.search.update_composition(comp, cursor);
                        changed = true;
                    }
                }
                if changed && inner.visible {
                    render_and_sync_hud(hwnd, &mut inner);
                }
                update_ime_position(hwnd, inner.search_caret_px);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, forward_lparam) }
        }
        WM_IME_ENDCOMPOSITION => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                #[cfg(feature = "panels-preview")]
                let previous = inner.focus_before_ime.take();
                if let Some(state) = &mut inner.state {
                    state.search.end_composition();
                    #[cfg(feature = "panels-preview")]
                    if state.search.is_empty()
                        && let Some(zone) = previous
                    {
                        state.focus_zone = zone;
                    }
                }
                if inner.visible {
                    render_and_sync_hud(hwnd, &mut inner);
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        #[cfg(feature = "paper-ui")]
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP if wparam.0 == VK_MENU.0 as usize => {
            let release = matches!(msg, WM_KEYUP | WM_SYSKEYUP);
            if (release || lparam.0 & (1 << 30) == 0)
                && let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                paint_hud_frame(&mut inner);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && keyboard::key_down(hwnd, &mut inner, wparam.0 as u16, lparam)
            {
                return LRESULT(0);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_SYSCHAR => LRESULT(0),
        WM_CHAR => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && let Some(ch) = char::from_u32(wparam.0 as u32)
            {
                keyboard::character(hwnd, &mut inner, ch);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as f32;
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                let mut cursor = windows::Win32::Foundation::POINT {
                    x: lparam.0 as i16 as i32,
                    y: (lparam.0 >> 16) as i16 as i32,
                };
                let _ = unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut cursor) };
                let x = DpiScale::from_dpi(inner.dpi).to_dip(cursor.x as f32);
                if inner.surface.as_ref().is_some_and(|v| {
                    #[cfg(feature = "panels-preview")]
                    {
                        inner.state.as_ref().is_some_and(|s| {
                            let y = DpiScale::from_dpi(inner.dpi).to_dip(cursor.y as f32);
                            panels_preview::Layout::new(v.bounds_dip(), s)
                                .rail
                                .is_some_and(|rail| rail.contains(x, y))
                        })
                    }
                    #[cfg(not(feature = "panels-preview"))]
                    {
                        let w = v.bounds_dip().w;
                        x >= w - hud_inspector_width(w)
                    }
                }) {
                    if let Some(state) = inner.state.as_mut()
                        && state.queue_limit > 0
                        && delta != 0.
                    {
                        state.queue_offset = state
                            .queue_offset
                            .saturating_add_signed(-delta.signum() as isize)
                            .min(state.queue_limit);
                        state.hovered = None;
                        paint_hud_frame(&mut inner);
                    }
                    return LRESULT(0);
                }
                if let Some(state) = inner.state.as_ref()
                    && state.max_scroll_y > 0.
                {
                    let current = inner
                        .pending_scroll
                        .or(inner.thumbnails.scrolling())
                        .unwrap_or(state.scroll_y);
                    #[cfg(feature = "panels-preview")]
                    let next = next_scroll(&inner, current, delta, state.max_scroll_y);
                    #[cfg(not(feature = "panels-preview"))]
                    let next = (current - delta * 56. / 120.).clamp(0., state.max_scroll_y);
                    if next != current {
                        inner.pending_scroll = Some(next);
                        unsafe {
                            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(
                                Some(hwnd),
                                None,
                                false,
                            );
                        }
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x_px = (lparam.0 & 0xFFFF) as i16 as f32;
            let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                let scale = DpiScale::from_dpi(inner.dpi);
                let hit = inner
                    .hit_map
                    .hit_test(scale.to_dip(x_px), scale.to_dip(y_px));
                let changed = inner.state.as_mut().is_some_and(|s| {
                    if s.hovered != hit {
                        s.hovered = hit;
                        true
                    } else {
                        false
                    }
                });
                if changed {
                    paint_hud_frame(&mut inner);
                }
            }
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_LBUTTONDOWN => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                paint_hud_frame(&mut inner);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x_px = (lparam.0 & 0xFFFF) as i16 as f32;
            let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                let scale = DpiScale::from_dpi(inner.dpi);
                let hit = inner
                    .hit_map
                    .hit_test(scale.to_dip(x_px), scale.to_dip(y_px));
                if let Some(target) = hit {
                    #[cfg(feature = "panels-preview")]
                    if let Some(state) = &mut inner.state
                        && matches!(state.focus_zone, FocusZone::Control(_))
                    {
                        state.focus_zone = FocusZone::Grid;
                    }
                    handle_hud_click(hwnd, &mut inner, target);
                }
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn handle_hud_click(hwnd: HWND, inner: &mut HudInner, target: HitTarget) {
    #[cfg(feature = "panels-preview")]
    if let Some(state) = &mut inner.state
        && !matches!(
            target,
            HitTarget::SelectReplacement(_)
                | HitTarget::ConfirmReplacement
                | HitTarget::CancelReplacement
        )
    {
        state.replacement = None;
    }
    #[cfg(feature = "panels-preview")]
    if let Some(state) = &mut inner.state
        && matches!(
            target,
            HitTarget::LayoutKind(_)
                | HitTarget::DisplayTile(_)
                | HitTarget::Scope(_)
                | HitTarget::MoveSelected(..)
                | HitTarget::RotateSelected
                | HitTarget::ToggleLiveGroup
                | HitTarget::SearchBox
        )
    {
        panels_preview::clear_hint(state);
    }
    match target {
        #[cfg(feature = "panels-preview")]
        HitTarget::ToggleOrder | HitTarget::PreviewWindow(_) => {
            if let Some(state) = inner.state.as_mut() {
                panels_preview::clear_hint(state);
                if let HitTarget::PreviewWindow(index) = target {
                    if state.order_expanded {
                        state.focus_candidate(index);
                        if state.focused_candidate() != Some(index) {
                            state.notice = Some(HudNotice {
                                severity: NoticeSeverity::Info,
                                text: "该窗口在当前范围外，仍保留选择".into(),
                            });
                        }
                    } else {
                        state.order_expanded = true;
                        state.reveal_selected = state.order_of(index);
                        state.focus_zone = FocusZone::Control(target);
                    }
                } else {
                    state.order_expanded = !state.order_expanded;
                    if matches!(state.focus_zone, FocusZone::Control(_)) {
                        state.focus_zone = FocusZone::Control(HitTarget::ToggleOrder);
                    }
                }
                state.hovered = None;
                if let Some(surface) = &inner.surface {
                    let grid = panels_preview::Layout::new(surface.bounds_dip(), state).grid;
                    grid_geometry(grid, state, state.filtered_candidate_indices().len());
                    ensure_focused_card_visible(state, grid);
                }
            }
            render_and_sync_hud(hwnd, inner);
        }
        #[cfg(feature = "panels-preview")]
        HitTarget::BeginReplacement => {
            if let Some(state) = &mut inner.state {
                state.replacement = state.begin_replacement();
                state.notice = state.replacement.is_none().then(|| HudNotice {
                    severity: NoticeSeverity::Info,
                    text: "先在活组所在屏幕选中一个组外窗口".into(),
                });
                state.focus_zone = FocusZone::Grid;
                render_and_sync_hud(hwnd, inner);
            }
        }
        #[cfg(feature = "panels-preview")]
        HitTarget::SelectReplacement(index) => {
            if let Some(choices) = inner.state.as_mut().and_then(|s| s.replacement.as_mut())
                && index < choices.targets.len()
            {
                choices.selected = index;
                paint_hud_frame(inner);
            }
        }
        #[cfg(feature = "panels-preview")]
        HitTarget::CancelReplacement => {
            if let Some(state) = &mut inner.state {
                state.replacement = None;
                render_and_sync_hud(hwnd, inner);
            }
        }
        #[cfg(feature = "panels-preview")]
        HitTarget::ConfirmReplacement => {
            let Some(state) = inner.state.as_ref() else {
                return;
            };
            let Some(choices) = &state.replacement else {
                return;
            };
            let target = choices.targets[choices.selected];
            if state.replacement_source() != Some(target.source_id) {
                return;
            }
            let Some(display) = state.target_display_area() else {
                return;
            };
            let action = HudAction::Replace {
                target,
                work_area: display.work_area,
                dpi: (display.scale_factor * 96.).round() as u32,
            };
            hide_hud_inner(hwnd, inner);
            dispatch_action(inner, action);
        }
        HitTarget::ToggleOutput => dispatch_action(inner, HudAction::ToggleOutput),
        #[cfg(feature = "panels-preview")]
        HitTarget::ToggleOutputPause => dispatch_action(inner, HudAction::ToggleOutputPause),
        HitTarget::EnterStage => {
            if let Some(state) = &inner.state {
                let allow = state.selected_window_ids();
                dispatch_action(
                    inner,
                    HudAction::Stage(paneset_protocol::Command::StageEnter { allow }),
                );
            }
        }
        HitTarget::StageSelect(id) => {
            if let Some(state) = &mut inner.state {
                state.stage_selection = Some(id);
                if state
                    .notice
                    .as_ref()
                    .is_some_and(|n| n.severity == NoticeSeverity::Error)
                {
                    state.notice = None;
                }
                paint_hud_frame(inner);
            }
        }
        HitTarget::ReleaseStage(window_id) => dispatch_action(
            inner,
            HudAction::Stage(paneset_protocol::Command::StageRelease { window_id }),
        ),
        HitTarget::ExitStage => dispatch_action(
            inner,
            HudAction::Stage(paneset_protocol::Command::StageExit),
        ),
        HitTarget::CloseHud => hide_hud_inner(hwnd, inner),
        HitTarget::SearchBox => {
            if let Some(state) = &mut inner.state {
                state.focus_zone = FocusZone::Search;
            }
            render_and_sync_hud(hwnd, inner);
        }
        HitTarget::SearchClear => {
            if let Some(state) = &mut inner.state {
                state.search.clear();
                state.search_changed();
            }
            render_and_sync_hud(hwnd, inner);
        }
        HitTarget::MruQuick(count) => {
            let (display_id, kind, create_live_group) = inner
                .state
                .as_ref()
                .map(|s| (Some(s.target_display), s.layout_kind, s.create_live_group))
                .unwrap_or((None, ArrangementKind::Automatic, false));
            hide_hud_inner(hwnd, inner);
            dispatch_action(
                inner,
                HudAction::QuickMru {
                    count,
                    display_id,
                    kind,
                    create_live_group,
                },
            );
        }
        HitTarget::OpenSettings => {
            hide_hud_inner(hwnd, inner);
            dispatch_action(inner, HudAction::OpenSettings);
        }
        HitTarget::Scope(scope) => {
            if let Some(state) = &mut inner.state {
                state.set_scope(scope);
            }
            render_and_sync_hud(hwnd, inner);
        }
        HitTarget::CandidateCard(idx) => {
            if let Some(state) = &mut inner.state {
                state.focus_candidate(idx);
                state.toggle_candidate(idx);
            }
            render_and_sync_hud(hwnd, inner);
        }
        HitTarget::ToggleMinimized => {
            if let Some(state) = &mut inner.state {
                state.minimized_expanded = !state.minimized_expanded;
            }
            render_and_sync_hud(hwnd, inner);
        }
        HitTarget::DismissNotice => {
            if let Some(state) = &mut inner.state {
                state.notice = None;
            }
            render_and_sync_hud(hwnd, inner);
        }
        HitTarget::DisplayTile(display_id) => {
            if let Some(state) = &mut inner.state {
                state.set_target_display(display_id);
            }
            render_and_sync_hud(hwnd, inner);
        }
        HitTarget::LayoutKind(kind) => {
            if let Some(state) = &mut inner.state {
                state.set_layout_kind(kind);
            }
            render_and_sync_hud(hwnd, inner);
        }
        HitTarget::RotateSelected => {
            if let Some(state) = &mut inner.state {
                state.rotate_selected();
            }
            render_and_sync_hud(hwnd, inner);
        }
        HitTarget::MoveSelected(cand_idx, delta) => {
            if let Some(state) = &mut inner.state {
                #[cfg(feature = "panels-preview")]
                let in_queue =
                    state.order_expanded && matches!(state.focus_zone, FocusZone::Control(_));
                state.focus_candidate(cand_idx);
                state.move_selected(cand_idx, delta);
                #[cfg(feature = "panels-preview")]
                if in_queue {
                    state.focus_zone = FocusZone::Control(HitTarget::PreviewWindow(cand_idx));
                } else {
                    ensure_focused_card_visible(state, inner.cards_viewport_dip);
                }
            }
            render_and_sync_hud(hwnd, inner);
        }
        HitTarget::RemoveSelected(cand_idx) => {
            if let Some(state) = &mut inner.state {
                state.toggle_candidate(cand_idx);
                #[cfg(feature = "panels-preview")]
                if matches!(state.focus_zone, FocusZone::Control(_)) {
                    state.focus_zone = FocusZone::Control(HitTarget::ToggleOrder);
                }
            }
            render_and_sync_hud(hwnd, inner);
        }
        HitTarget::ToggleLiveGroup => {
            let next_val = if let Some(state) = &mut inner.state {
                state.create_live_group = !state.create_live_group;
                Some(state.create_live_group)
            } else {
                None
            };
            render_and_sync_hud(hwnd, inner);
            if let Some(val) = next_val {
                dispatch_action(inner, HudAction::SetDefaultLiveGroup(val));
            }
        }
        HitTarget::CommitArrange => {
            if let Some(state) = &mut inner.state {
                let preview = state.evaluate_preview();
                if !preview.can_confirm {
                    state.notice = Some(HudNotice {
                        severity: NoticeSeverity::Info,
                        text: if cfg!(feature = "panels-preview")
                            && state.search.is_empty()
                            && state.selected().len() < 2
                            && state.selected().iter().all(|item| item.valid)
                        {
                            "请至少选择 2 扇窗口".into()
                        } else {
                            preview.message
                        },
                    });
                    render_and_sync_hud(hwnd, inner);
                } else {
                    let window_ids = state.selected_window_ids();
                    let display_id = state.target_display;
                    let kind = state.layout_kind;
                    let gap = Some(state.gap_px);
                    let create_live_group = state.create_live_group;
                    hide_hud_inner(hwnd, inner);
                    dispatch_action(
                        inner,
                        HudAction::CommitArrange {
                            window_ids,
                            display_id,
                            kind,
                            gap,
                            create_live_group,
                        },
                    );
                }
            }
        }
        HitTarget::UndoLatest => {
            dispatch_action(inner, HudAction::UndoLatest);
        }
        _ => {}
    }
}
