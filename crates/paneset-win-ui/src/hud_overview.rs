use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::ffi::c_void;
use std::rc::Rc;
use std::time::Instant;

use paneset_protocol::{ArrangementKind, DisplayArea, DisplayId, Rect, WindowId};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, ValidateRect,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::Ime::{
    CFS_POINT, COMPOSITIONFORM, GCS_COMPSTR, GCS_CURSORPOS, GCS_RESULTSTR,
    ImmGetCompositionStringW, ImmGetContext, ImmReleaseContext, ImmSetCompositionWindow,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_BACK, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_PROCESSKEY, VK_RETURN,
    VK_RIGHT, VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
    GetWindowLongPtrW, HCURSOR, HWND_TOPMOST, IDC_ARROW, LoadCursorW, PostMessageW, RegisterClassW,
    SW_HIDE, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    WA_INACTIVE, WM_ACTIVATE, WM_CHAR, WM_CLOSE, WM_IME_COMPOSITION, WM_IME_ENDCOMPOSITION,
    WM_IME_STARTCOMPOSITION, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT,
    WM_SYSCHAR, WM_SYSKEYDOWN, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

use crate::d2d::{
    DCompSurface, FramePainter, GraphicsContext, TextAlign, TextStyle, apply_window_backdrop,
    rect_to_protocol, resolve_backdrop,
};
use crate::ime_input::{SearchAction, SearchKey};
use crate::layout_box::{DipRect, DpiScale, project_rect_into};
use crate::state::{
    FocusZone, HitMap, HitTarget, HudNotice, NoticeSeverity, Surface1State, WindowScope,
};
use crate::theme::{BackdropKind, Palette, ThemeMode};
use crate::thumbnails::{ThumbnailPool, ThumbnailSlot};

pub const HUD_WINDOW_CLASS: windows::core::PCWSTR = w!("PaneSetOverviewHudWindow");
pub const WM_APP_HUD_ACTION: u32 = 0x8000 + 0x41;

const HUD_RADIUS_DIP: f32 = 10.0;
const GRID_COLS: usize = 3;
const CARD_HEIGHT_DIP: f32 = 152.0;
const CARD_GAP_DIP: f32 = 10.0;

#[derive(Debug, Clone)]
pub enum HudAction {
    CommitArrange {
        window_ids: Vec<WindowId>,
        display_id: DisplayId,
        kind: ArrangementKind,
        gap: Option<i32>,
    },
    QuickMru {
        count: usize,
        display_id: Option<DisplayId>,
        kind: ArrangementKind,
    },
    UndoLatest,
    OpenSettings,
}

struct HudInner {
    host_hwnd: HWND,
    action_queue: Rc<RefCell<VecDeque<HudAction>>>,
    graphics: Rc<GraphicsContext>,
    surface: Option<DCompSurface>,
    thumbnails: ThumbnailPool,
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
    swallow_next_space: bool,
    last_summon_ms: f64,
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
            thumbnails: ThumbnailPool::new(hwnd),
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
            swallow_next_space: false,
            last_summon_ms: 0.0,
        }));
        let ptr = (&*inner as *const RefCell<HudInner>) as isize;
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr);
        }

        Ok(Self { hwnd, inner })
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
            unsafe {
                let _ = SetForegroundWindow(self.hwnd);
            }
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
        }
        if inner.visible {
            render_and_sync_hud(self.hwnd, &mut inner);
        }
    }

    pub fn show(&self, state: Surface1State, started_at: Instant) {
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
        let width_dip = (work_w_dip * 0.92).clamp(760.0, 1060.0).min(work_w_dip);
        let height_dip = (work_h_dip * 0.86).clamp(500.0, 700.0).min(work_h_dip);

        let width_px = scale.to_px_i32(width_dip);
        let height_px = scale.to_px_i32(height_dip);
        let x = work_area.x + (work_area.width - width_px) / 2;
        let y = work_area.y + (work_area.height - height_px) / 2;

        let t_show_entry = Instant::now();
        let ipc_ms = t_show_entry.duration_since(started_at).as_secs_f64() * 1000.0;

        let (thumbs_ms, render_ms) = {
            let mut inner = self.inner.borrow_mut();
            inner.showing = true;
            inner.dpi = target_dpi;
            inner.state = Some(state);
            inner.available_thumbs.clear();
            ensure_hud_surface(&mut inner, self.hwnd, width_px as u32, height_px as u32);
            render_and_sync_hud(self.hwnd, &mut inner)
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
            let _ = SetForegroundWindow(self.hwnd);
        }
        let show_ms = t_win.elapsed().as_secs_f64() * 1000.0;

        let elapsed_ms = started_at.elapsed().as_secs_f64() * 1000.0;
        let mut inner = self.inner.borrow_mut();
        inner.visible = true;
        inner.showing = false;
        inner.last_summon_ms = elapsed_ms;

        let actual_dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);
        if actual_dpi != inner.dpi {
            inner.dpi = actual_dpi;
            ensure_hud_surface(&mut inner, self.hwnd, width_px as u32, height_px as u32);
            let _ = render_and_sync_hud(self.hwnd, &mut inner);
        }

        tracing::info!(
            "hud_summon first_frame_ms={:.2} ipc_ms={:.2} thumbs_ms={:.2} render_ms={:.2} show_ms={:.2} thumbs={} dpi={}",
            elapsed_ms,
            ipc_ms,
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
            inner.thumbnails.clear();
        }
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn hide_hud_inner(hwnd: HWND, inner: &mut HudInner) {
    inner.visible = false;
    inner.showing = false;
    inner.thumbnails.clear();
    inner.available_thumbs.clear();
    inner.hit_map.clear();
    if let Some(state) = &mut inner.state {
        state.hovered = None;
        state.search.end_composition();
    }
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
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

fn compute_grid_thumb_slots(
    bounds_dip: DipRect,
    scale: DpiScale,
    state: &mut Surface1State,
) -> (Vec<ThumbnailSlot>, DipRect) {
    let root = bounds_dip.inset(1.0, 1.0);
    let (_, body_and_footer) = root.split_top(54.0, 1.0);
    let (body, _) = body_and_footer.split_bottom(42.0, 1.0);
    let inspector_w = (body.w * 0.315).clamp(300.0, 336.0);
    let (left_pane, _) = body.split_right(inspector_w, 1.0);
    let inner = left_pane.inset(14.0, 10.0);
    let (_, mut rest) = inner.split_top(22.0, 8.0);
    if state.notice.is_some() {
        let (_, next) = rest.split_top(32.0, 8.0);
        rest = next;
    }
    let viewport = rest;
    let viewport_px = viewport.to_px(scale);

    let filtered = state.filtered_candidate_indices();
    let grid_rows = filtered.len().div_ceil(GRID_COLS);
    let cards_h = if grid_rows == 0 {
        110.0
    } else {
        grid_rows as f32 * CARD_HEIGHT_DIP + (grid_rows.saturating_sub(1) as f32) * CARD_GAP_DIP
    };
    let min_block_h = if state.minimized_windows.is_empty() {
        0.0
    } else if state.minimized_expanded {
        let pill_rows = state.minimized_windows.len().div_ceil(2) as f32;
        12.0 + 30.0 + 6.0 + pill_rows * 28.0 + 6.0
    } else {
        12.0 + 30.0 + 4.0
    };
    let content_h = cards_h + min_block_h + 6.0;
    state.max_scroll_y = (content_h - viewport.h).max(0.0);
    state.scroll_y = state.scroll_y.clamp(0.0, state.max_scroll_y);

    let scrollbar_reserve = if state.max_scroll_y > 1.0 { 10.0 } else { 0.0 };
    let content_area = DipRect::new(
        viewport.x,
        viewport.y - state.scroll_y,
        viewport.w - scrollbar_reserve,
        content_h,
    );

    let mut slots = Vec::with_capacity(filtered.len());
    for (filt_idx, &cand_idx) in filtered.iter().enumerate() {
        let cell = content_area.grid_cell(
            GRID_COLS,
            CARD_GAP_DIP,
            CARD_GAP_DIP,
            CARD_HEIGHT_DIP,
            filt_idx,
        );
        let card_inner = cell.inset(8.0, 6.0);
        let (_, rest_card) = card_inner.split_top(20.0, 5.0);
        let (preview_slot, _) = rest_card.split_bottom(34.0, 6.0);
        slots.push(ThumbnailSlot {
            window_id: state.candidates()[cand_idx].info.identity.id,
            slot_px: preview_slot.inset(3.0, 3.0).to_px(scale),
            viewport_px,
        });
    }
    (slots, viewport)
}

fn render_and_sync_hud(_hwnd: HWND, inner: &mut HudInner) -> (f64, f64) {
    let palette = Palette::for_mode(inner.theme);
    let backdrop = inner.backdrop;
    let graphics = Rc::clone(&inner.graphics);
    let scale = DpiScale::from_dpi(inner.dpi);

    let Some(bounds_dip) = inner.surface.as_ref().map(|s| s.bounds_dip()) else {
        return (0.0, 0.0);
    };

    let t_thumbs = Instant::now();
    let (thumb_slots, cards_vp) = match inner.state.as_mut() {
        Some(state) => compute_grid_thumb_slots(bounds_dip, scale, state),
        None => return (0.0, 0.0),
    };
    inner.cards_viewport_dip = cards_vp;
    inner.available_thumbs = inner.thumbnails.sync(&thumb_slots);
    let thumbs_ms = t_thumbs.elapsed().as_secs_f64() * 1000.0;

    let t_render = Instant::now();
    let mut caret_px = inner.search_caret_px;
    if let (Some(state), Some(surface)) = (inner.state.as_mut(), inner.surface.as_mut()) {
        let hit_map = &mut inner.hit_map;
        let known_thumbs = &inner.available_thumbs;
        hit_map.clear();
        let _ = surface.render(&graphics, |p| {
            caret_px = paint_surface1(p, &palette, backdrop, state, known_thumbs, hit_map);
        });
    }
    inner.search_caret_px = caret_px;
    let render_ms = t_render.elapsed().as_secs_f64() * 1000.0;
    (thumbs_ms, render_ms)
}

fn paint_surface1(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    backdrop: BackdropKind,
    state: &mut Surface1State,
    available_thumbs: &HashSet<WindowId>,
    hit_map: &mut HitMap,
) -> POINT {
    p.draw_window_shell(pal, backdrop, HUD_RADIUS_DIP);

    let root = p.bounds_dip.inset(1.0, 1.0);
    let (topbar, body_and_footer) = root.split_top(54.0, 1.0);
    p.fill_rect(
        DipRect::new(root.x, topbar.bottom(), root.w, p.one_px()),
        pal.divider,
    );

    let (body, footer) = body_and_footer.split_bottom(42.0, 1.0);
    p.fill_rect(
        DipRect::new(root.x, footer.y - p.one_px(), root.w, p.one_px()),
        pal.divider,
    );

    let search_caret_px = paint_topbar(p, pal, topbar, state, hit_map);

    let inspector_w = (body.w * 0.315).clamp(300.0, 336.0);
    let (left_pane, right_pane) = body.split_right(inspector_w, 1.0);
    p.fill_rect(
        DipRect::new(right_pane.x - p.one_px(), body.y, p.one_px(), body.h),
        pal.divider,
    );

    paint_left_grid(p, pal, left_pane, state, available_thumbs, hit_map);
    paint_right_inspector(p, pal, right_pane, state, hit_map);
    paint_bottom_strip(p, pal, footer, state, hit_map);

    search_caret_px
}

fn paint_topbar(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    bar: DipRect,
    state: &Surface1State,
    hit_map: &mut HitMap,
) -> POINT {
    let row = bar.inset(14.0, 10.0);

    let (brand, rest) = row.split_left(92.0, 10.0);
    p.draw_paneset_mark(brand.x, brand.y + (brand.h - 20.0) * 0.5, 20.0, pal.jade);
    p.draw_text(
        "PaneSet",
        DipRect::new(brand.x + 26.0, brand.y, brand.w - 26.0, brand.h),
        TextStyle::Brand,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );

    let (rest, settings_btn) = rest.split_right(32.0, 8.0);
    let gear_hover = state.hovered == Some(HitTarget::OpenSettings);
    p.fill_rounded_rect(
        settings_btn,
        6.0,
        if gear_hover {
            pal.elevated_hover
        } else {
            pal.elevated
        },
    );
    p.stroke_rounded_rect(settings_btn, 6.0, p.one_px(), pal.border);
    p.draw_text(
        "⚙",
        settings_btn,
        TextStyle::Body,
        if gear_hover {
            pal.jade
        } else {
            pal.ink_secondary
        },
        TextAlign::Center,
        true,
    );
    hit_map.push(settings_btn, HitTarget::OpenSettings);

    let (rest, scope_box) = rest.split_right(148.0, 10.0);
    p.fill_rounded_rect(scope_box, 7.0, pal.inset);
    p.stroke_rounded_rect(scope_box, 7.0, p.one_px(), pal.border);
    let scope_inner = scope_box.inset(2.0, 2.0);
    let half_w = scope_inner.w * 0.5;
    let all_btn = DipRect::new(scope_inner.x, scope_inner.y, half_w, scope_inner.h);
    let cur_btn = DipRect::new(scope_inner.x + half_w, scope_inner.y, half_w, scope_inner.h);
    for (btn, scope, label) in [
        (all_btn, WindowScope::AllScreens, "全部屏幕"),
        (cur_btn, WindowScope::TargetScreen, "仅目标屏"),
    ] {
        let active = state.scope == scope;
        if active {
            p.fill_rounded_rect(btn, 5.0, pal.elevated_hover);
            p.stroke_rounded_rect(btn, 5.0, p.one_px(), pal.border_strong);
        }
        p.draw_text(
            label,
            btn,
            TextStyle::SmallMedium,
            if active {
                pal.ink_primary
            } else {
                pal.ink_secondary
            },
            TextAlign::Center,
            true,
        );
        hit_map.push(btn, HitTarget::Scope(scope));
    }

    let (search_box, mru_strip) = rest.split_right(218.0, 10.0);
    let (mru2, mru3) = mru_strip.split_left(138.0, 6.0);

    let mru2_hover = state.hovered == Some(HitTarget::MruQuick(2));
    p.fill_rounded_rect(
        mru2,
        6.0,
        if mru2_hover {
            pal.jade_soft
        } else {
            pal.elevated
        },
    );
    p.stroke_rounded_rect(
        mru2,
        6.0,
        p.one_px(),
        if mru2_hover {
            pal.jade_ring
        } else {
            pal.border
        },
    );
    p.draw_text(
        "最近 2 窗",
        DipRect::new(mru2.x + 8.0, mru2.y, 64.0, mru2.h),
        TextStyle::SmallMedium,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    let kbd_r = DipRect::new(mru2.right() - 56.0, mru2.y + 7.0, 50.0, mru2.h - 14.0);
    p.fill_rounded_rect(kbd_r, 4.0, pal.kbd_bg);
    p.stroke_rounded_rect(kbd_r, 4.0, p.one_px(), pal.kbd_border);
    p.draw_text(
        "Ctrl+↵",
        kbd_r,
        TextStyle::MonoSmall,
        pal.kbd_ink,
        TextAlign::Center,
        true,
    );
    hit_map.push(mru2, HitTarget::MruQuick(2));

    let mru3_hover = state.hovered == Some(HitTarget::MruQuick(3));
    p.fill_rounded_rect(
        mru3,
        6.0,
        if mru3_hover {
            pal.jade_soft
        } else {
            pal.elevated
        },
    );
    p.stroke_rounded_rect(
        mru3,
        6.0,
        p.one_px(),
        if mru3_hover {
            pal.jade_ring
        } else {
            pal.border
        },
    );
    p.draw_text(
        "最近 3 窗",
        mru3,
        TextStyle::SmallMedium,
        pal.ink_primary,
        TextAlign::Center,
        true,
    );
    hit_map.push(mru3, HitTarget::MruQuick(3));

    let search_focused = state.focus_zone == FocusZone::Search;
    p.fill_rounded_rect(search_box, 7.0, pal.inset);
    p.stroke_rounded_rect(
        search_box,
        7.0,
        p.one_px(),
        if search_focused {
            pal.jade_ring
        } else {
            pal.border
        },
    );
    hit_map.push(search_box, HitTarget::SearchBox);

    let icon_rect = DipRect::new(search_box.x + 10.0, search_box.y, 16.0, search_box.h);
    p.draw_text(
        "⌕",
        icon_rect,
        TextStyle::Body,
        pal.ink_tertiary,
        TextAlign::Center,
        true,
    );

    let clear_reserve = if state.search.is_empty() { 10.0 } else { 30.0 };
    let text_rect = DipRect::new(
        search_box.x + 28.0,
        search_box.y,
        (search_box.w - 28.0 - clear_reserve).max(20.0),
        search_box.h,
    );

    let mut caret_x_dip = text_rect.x;
    if state.search.is_empty() {
        p.draw_text(
            "搜索应用或文档标题，选择 2 扇以上窗口…",
            text_rect,
            TextStyle::Body,
            pal.ink_tertiary,
            TextAlign::Left,
            true,
        );
    } else {
        let committed = state.search.committed();
        let committed_w = p.measure_text_width(committed, TextStyle::Body, text_rect.w);
        if !committed.is_empty() {
            p.draw_text(
                committed,
                text_rect,
                TextStyle::Body,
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
                TextStyle::Body,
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
                TextStyle::Body,
                pal.jade,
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
                pal.jade,
            );
            caret_x_dip = (caret_x_dip + comp_w).min(text_rect.right() - 2.0);
        }

        let clear_btn = DipRect::new(
            search_box.right() - 24.0,
            search_box.y + 7.0,
            18.0,
            search_box.h - 14.0,
        );
        let clear_hover = state.hovered == Some(HitTarget::SearchClear);
        if clear_hover {
            p.fill_rounded_rect(clear_btn, 4.0, pal.elevated_hover);
        }
        p.draw_text(
            "×",
            clear_btn,
            TextStyle::Body,
            pal.ink_secondary,
            TextAlign::Center,
            true,
        );
        hit_map.push(clear_btn, HitTarget::SearchClear);
    }

    if search_focused {
        p.draw_line(
            caret_x_dip + 1.0,
            text_rect.y + 8.0,
            caret_x_dip + 1.0,
            text_rect.bottom() - 8.0,
            1.4,
            pal.jade,
        );
    }

    POINT {
        x: p.scale.to_px_i32(caret_x_dip),
        y: p.scale.to_px_i32(search_box.bottom() + 2.0),
    }
}

fn paint_left_grid(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    pane: DipRect,
    state: &mut Surface1State,
    available_thumbs: &HashSet<WindowId>,
    hit_map: &mut HitMap,
) {
    let inner = pane.inset(14.0, 10.0);
    let filtered = state.filtered_candidate_indices();

    let (meta_row, mut rest) = inner.split_top(22.0, 8.0);
    let meta_left = format!("候选窗口 {} 扇 · 按选择顺序编号", filtered.len());
    p.draw_text_tabular(
        &meta_left,
        meta_row,
        TextStyle::Small,
        pal.ink_secondary,
        TextAlign::Left,
        true,
    );
    let thumb_status = format!("实时缩略图 (DWM · {})", available_thumbs.len());
    p.draw_text_tabular(
        &thumb_status,
        meta_row,
        TextStyle::Caption,
        pal.ink_tertiary,
        TextAlign::Right,
        true,
    );

    if let Some(notice) = state.notice.clone() {
        let (banner, next) = rest.split_top(32.0, 8.0);
        rest = next;
        let (bg, border, fg) = match notice.severity {
            NoticeSeverity::Info => (pal.jade_softer, pal.jade_ring, pal.jade),
            NoticeSeverity::Warning => (pal.amber_soft, pal.amber_ring, pal.amber),
            NoticeSeverity::Error => (pal.crimson_soft, pal.crimson_ring, pal.crimson),
        };
        p.fill_rounded_rect(banner, 6.0, bg);
        p.stroke_rounded_rect(banner, 6.0, p.one_px(), border);
        p.draw_text(
            &notice.text,
            DipRect::new(banner.x + 10.0, banner.y, banner.w - 34.0, banner.h),
            TextStyle::Small,
            fg,
            TextAlign::Left,
            true,
        );
        let close_btn = DipRect::new(banner.right() - 24.0, banner.y + 6.0, 18.0, 20.0);
        p.draw_text("×", close_btn, TextStyle::Body, fg, TextAlign::Center, true);
        hit_map.push(close_btn, HitTarget::DismissNotice);
    }

    let viewport = rest;

    let grid_rows = filtered.len().div_ceil(GRID_COLS);
    let cards_h = if grid_rows == 0 {
        110.0
    } else {
        grid_rows as f32 * CARD_HEIGHT_DIP + (grid_rows.saturating_sub(1) as f32) * CARD_GAP_DIP
    };
    let min_block_h = if state.minimized_windows.is_empty() {
        0.0
    } else if state.minimized_expanded {
        let pill_rows = state.minimized_windows.len().div_ceil(2) as f32;
        12.0 + 30.0 + 6.0 + pill_rows * 28.0 + 6.0
    } else {
        12.0 + 30.0 + 4.0
    };
    let content_h = cards_h + min_block_h + 6.0;
    state.max_scroll_y = (content_h - viewport.h).max(0.0);
    state.scroll_y = state.scroll_y.clamp(0.0, state.max_scroll_y);

    let scrollbar_reserve = if state.max_scroll_y > 1.0 { 10.0 } else { 0.0 };
    let content_area = DipRect::new(
        viewport.x,
        viewport.y - state.scroll_y,
        viewport.w - scrollbar_reserve,
        content_h,
    );

    p.push_clip(viewport);

    if filtered.is_empty() {
        let empty_box = DipRect::new(viewport.x, viewport.y + 12.0, content_area.w, 84.0);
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
    } else {
        for (filt_idx, &cand_idx) in filtered.iter().enumerate() {
            let cell = content_area.grid_cell(
                GRID_COLS,
                CARD_GAP_DIP,
                CARD_GAP_DIP,
                CARD_HEIGHT_DIP,
                filt_idx,
            );
            let item = &state.candidates()[cand_idx];
            let order = state.order_of(cand_idx);
            let is_selected = order.is_some();
            let is_uipi = item.info.elevated;
            let is_front = Some(item.info.identity.id) == state.foreground_id();
            let is_kbd_focus = filt_idx == state.focused_filtered_idx;
            let is_hover = state.hovered == Some(HitTarget::CandidateCard(cand_idx));

            let bg = if is_selected {
                pal.jade_softer
            } else if is_hover {
                pal.elevated_hover
            } else {
                pal.elevated
            };
            let border = if is_uipi {
                pal.amber_ring
            } else if is_selected {
                pal.jade
            } else if is_kbd_focus {
                pal.border_strong
            } else {
                pal.border
            };

            if cell.bottom() >= viewport.y - 20.0 && cell.y <= viewport.bottom() + 20.0 {
                p.fill_rounded_rect(cell, 7.0, bg);
                p.stroke_rounded_rect(
                    cell,
                    7.0,
                    if is_selected {
                        (p.one_px() * 1.5).max(1.5)
                    } else {
                        p.one_px()
                    },
                    border,
                );

                let card_inner = cell.inset(8.0, 6.0);
                let (top_bar, rest_card) = card_inner.split_top(20.0, 5.0);
                let (preview_slot, footer_slot) = rest_card.split_bottom(34.0, 6.0);

                let display_tag = state.display_short_tag(item.info.display_id);
                if is_uipi {
                    let tag = DipRect::new(top_bar.x, top_bar.y + 1.0, 68.0, 17.0);
                    p.fill_rounded_rect(tag, 4.0, pal.amber_soft);
                    p.stroke_rounded_rect(tag, 4.0, p.one_px(), pal.amber_ring);
                    p.draw_text(
                        "UIPI 提权",
                        tag,
                        TextStyle::Caption,
                        pal.amber,
                        TextAlign::Center,
                        true,
                    );
                } else if is_front {
                    let tag = DipRect::new(top_bar.x, top_bar.y + 1.0, 38.0, 17.0);
                    p.fill_rounded_rect(tag, 4.0, pal.jade_soft);
                    p.draw_text(
                        "前台",
                        tag,
                        TextStyle::Caption,
                        pal.jade,
                        TextAlign::Center,
                        true,
                    );
                } else if item.info.display_id != state.target_display {
                    let tag_text = state.display_badge_tag(item.info.display_id);
                    let tag = DipRect::new(top_bar.x, top_bar.y + 1.0, 56.0, 17.0);
                    p.fill_rounded_rect(tag, 4.0, pal.kbd_bg);
                    p.draw_text(
                        &tag_text,
                        tag,
                        TextStyle::Caption,
                        pal.ink_secondary,
                        TextAlign::Center,
                        true,
                    );
                } else {
                    p.draw_text(
                        &item.info.app_name,
                        DipRect::new(top_bar.x, top_bar.y, top_bar.w - 28.0, top_bar.h),
                        TextStyle::Caption,
                        pal.ink_tertiary,
                        TextAlign::Left,
                        true,
                    );
                }

                let badge = DipRect::new(top_bar.right() - 20.0, top_bar.y, 20.0, 20.0);
                if let Some(ord) = order {
                    p.fill_rounded_rect(badge, 10.0, pal.jade);
                    p.draw_text_tabular(
                        &ord.to_string(),
                        badge,
                        TextStyle::Badge,
                        pal.ink_inverse,
                        TextAlign::Center,
                        true,
                    );
                } else {
                    p.fill_rounded_rect(badge, 10.0, pal.kbd_bg);
                    p.stroke_rounded_rect(badge, 10.0, p.one_px(), pal.kbd_border);
                    p.draw_text(
                        if is_uipi { "—" } else { "+" },
                        badge,
                        TextStyle::Caption,
                        if is_uipi { pal.amber } else { pal.ink_tertiary },
                        TextAlign::Center,
                        true,
                    );
                }

                p.fill_rounded_rect(preview_slot, 5.0, pal.inset);
                p.stroke_rounded_rect(preview_slot, 5.0, p.one_px(), pal.divider);

                let thumb_inner = preview_slot.inset(3.0, 3.0);
                if !available_thumbs.contains(&item.info.identity.id) {
                    paint_metadata_fallback_card(p, pal, thumb_inner, &item.info, &display_tag);
                }

                p.draw_text(
                    &item.info.title,
                    DipRect::new(footer_slot.x, footer_slot.y, footer_slot.w, 18.0),
                    TextStyle::SmallMedium,
                    pal.ink_primary,
                    TextAlign::Left,
                    true,
                );
                let sub = format!("{} · {}", item.info.app_name, display_tag);
                p.draw_text(
                    &sub,
                    DipRect::new(footer_slot.x, footer_slot.y + 18.0, footer_slot.w, 15.0),
                    TextStyle::Caption,
                    pal.ink_tertiary,
                    TextAlign::Left,
                    true,
                );

                if let Some(vis_card) = cell.intersect(viewport) {
                    hit_map.push(vis_card, HitTarget::CandidateCard(cand_idx));
                }
            }
        }
    }

    if !state.minimized_windows.is_empty() {
        let disc_y = content_area.y + cards_h + 12.0;
        let trigger = DipRect::new(content_area.x, disc_y, content_area.w, 30.0);
        let hovered = state.hovered == Some(HitTarget::ToggleMinimized);
        p.fill_rounded_rect(
            trigger,
            6.0,
            if hovered {
                pal.elevated_hover
            } else {
                pal.inset
            },
        );
        p.stroke_rounded_rect(trigger, 6.0, p.one_px(), pal.border);
        let text = format!(
            "另有 {} 扇最小化窗口未参与默认排布",
            state.minimized_windows.len()
        );
        p.draw_text_tabular(
            &text,
            DipRect::new(trigger.x + 10.0, trigger.y, trigger.w - 36.0, trigger.h),
            TextStyle::Small,
            pal.ink_secondary,
            TextAlign::Left,
            true,
        );
        p.draw_text(
            if state.minimized_expanded {
                "▴"
            } else {
                "▾"
            },
            DipRect::new(trigger.right() - 26.0, trigger.y, 20.0, trigger.h),
            TextStyle::Small,
            pal.ink_tertiary,
            TextAlign::Center,
            true,
        );
        if let Some(vis_trig) = trigger.intersect(viewport) {
            hit_map.push(vis_trig, HitTarget::ToggleMinimized);
        }

        if state.minimized_expanded {
            let list_area = DipRect::new(
                content_area.x,
                trigger.bottom() + 6.0,
                content_area.w,
                content_h,
            );
            for (idx, mw) in state.minimized_windows.iter().enumerate() {
                let pill = list_area.grid_cell(2, 8.0, 6.0, 24.0, idx);
                p.fill_rounded_rect(pill, 5.0, pal.elevated);
                p.stroke_rounded_rect(pill, 5.0, p.one_px(), pal.border);
                let tag = state.display_short_tag(mw.display_id);
                let label = format!("{} · {} ({})", mw.app_name, mw.title, tag);
                p.draw_text(
                    &label,
                    pill.inset(8.0, 0.0),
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

fn paint_metadata_fallback_card(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    slot: DipRect,
    win: &paneset_protocol::WindowInfo,
    display_tag: &str,
) {
    let monogram = win
        .app_name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "W".into());
    let badge = DipRect::new(slot.x + 8.0, slot.y + (slot.h - 28.0) * 0.5, 28.0, 28.0);
    p.fill_rounded_rect(badge, 6.0, pal.elevated);
    p.stroke_rounded_rect(badge, 6.0, p.one_px(), pal.border);
    p.draw_text(
        &monogram,
        badge,
        TextStyle::BodySemiBold,
        pal.ink_secondary,
        TextAlign::Center,
        true,
    );

    let wire_x = badge.right() + 10.0;
    let wire_w = (slot.right() - wire_x - 8.0).max(20.0);
    p.fill_rounded_rect(
        DipRect::new(wire_x, badge.y + 3.0, wire_w * 0.78, 5.0),
        2.5,
        pal.kbd_bg,
    );
    p.fill_rounded_rect(
        DipRect::new(wire_x, badge.y + 12.0, wire_w * 0.56, 4.0),
        2.0,
        pal.kbd_bg,
    );
    let coords = format!(
        "{}×{} · {}",
        win.bounds.width, win.bounds.height, display_tag
    );
    p.draw_text_tabular(
        &coords,
        DipRect::new(wire_x, badge.y + 19.0, wire_w, 14.0),
        TextStyle::Caption,
        pal.ink_tertiary,
        TextAlign::Left,
        true,
    );
}

fn paint_right_inspector(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    pane: DipRect,
    state: &Surface1State,
    hit_map: &mut HitMap,
) {
    let inner = pane.inset(14.0, 10.0);
    let (mut top_area, commit_area) = inner.split_bottom(46.0, 10.0);

    let (disp_hdr, next) = top_area.split_top(18.0, 6.0);
    top_area = next;
    p.draw_text(
        "目标显示器",
        disp_hdr,
        TextStyle::SmallMedium,
        pal.ink_secondary,
        TextAlign::Left,
        true,
    );
    p.draw_text(
        "跨屏集中排布",
        disp_hdr,
        TextStyle::Caption,
        pal.ink_tertiary,
        TextAlign::Right,
        true,
    );

    let (disp_map, next) = top_area.split_top(68.0, 12.0);
    top_area = next;
    paint_display_minimap(p, pal, disp_map, state, hit_map);

    let (lay_hdr, next) = top_area.split_top(18.0, 6.0);
    top_area = next;
    p.draw_text(
        "排布几何",
        lay_hdr,
        TextStyle::SmallMedium,
        pal.ink_secondary,
        TextAlign::Left,
        true,
    );
    p.draw_text(
        "Alt+1–3",
        lay_hdr,
        TextStyle::MonoSmall,
        pal.ink_tertiary,
        TextAlign::Right,
        true,
    );

    let (lay_row, next) = top_area.split_top(52.0, 12.0);
    top_area = next;
    let layout_opts = [
        (ArrangementKind::Automatic, "自动"),
        (ArrangementKind::Columns, "等宽"),
        (ArrangementKind::MainAndOthers, "主辅"),
        (ArrangementKind::Grid, "网格"),
    ];
    for (idx, (kind, label)) in layout_opts.iter().enumerate() {
        let btn = lay_row.grid_cell(4, 6.0, 0.0, lay_row.h, idx);
        let active = state.layout_kind == *kind;
        let hovered = state.hovered == Some(HitTarget::LayoutKind(*kind));
        p.fill_rounded_rect(
            btn,
            6.0,
            if active {
                pal.jade_soft
            } else if hovered {
                pal.elevated_hover
            } else {
                pal.elevated
            },
        );
        p.stroke_rounded_rect(
            btn,
            6.0,
            p.one_px(),
            if active { pal.jade } else { pal.border },
        );
        let glyph_w = 24.0;
        let glyph_h = 16.0;
        let glyph = DipRect::new(
            btn.x + (btn.w - glyph_w) * 0.5,
            btn.y + 8.0,
            glyph_w,
            glyph_h,
        );
        let ink = if active { pal.jade } else { pal.ink_secondary };
        p.draw_layout_glyph(glyph, *kind, ink);
        p.draw_text(
            label,
            DipRect::new(btn.x, btn.y + 28.0, btn.w, 18.0),
            TextStyle::Caption,
            if active {
                pal.ink_primary
            } else {
                pal.ink_secondary
            },
            TextAlign::Center,
            true,
        );
        hit_map.push(btn, HitTarget::LayoutKind(*kind));
    }

    let selected = state.selected();
    let preview = state.evaluate_preview();
    let (prev_hdr, next) = top_area.split_top(18.0, 6.0);
    top_area = next;
    p.draw_text(
        "实时排布预览",
        prev_hdr,
        TextStyle::SmallMedium,
        pal.ink_secondary,
        TextAlign::Left,
        true,
    );

    let rot_btn = DipRect::new(prev_hdr.right() - 84.0, prev_hdr.y, 84.0, prev_hdr.h);
    let can_rot = selected.len() >= 2;
    let rot_hover = can_rot && state.hovered == Some(HitTarget::RotateSelected);
    if rot_hover {
        p.fill_rounded_rect(rot_btn, 4.0, pal.jade_softer);
    }
    p.draw_text(
        "轮换 Alt+S",
        rot_btn,
        TextStyle::Caption,
        if can_rot { pal.jade } else { pal.ink_tertiary },
        TextAlign::Right,
        true,
    );
    if can_rot {
        hit_map.push(rot_btn, HitTarget::RotateSelected);
    }

    let (prev_box, next) = top_area.split_top(102.0, 12.0);
    top_area = next;
    p.fill_rounded_rect(prev_box, 7.0, pal.inset);
    p.stroke_rounded_rect(prev_box, 7.0, p.one_px(), pal.border);

    if preview.areas.is_empty() || selected.is_empty() {
        p.draw_text(
            &preview.message,
            prev_box.inset(10.0, 6.0),
            TextStyle::Small,
            pal.ink_tertiary,
            TextAlign::Center,
            true,
        );
    } else if let Some(target_disp) = state.target_display_area() {
        let canvas = prev_box.inset(8.0, 8.0);
        for (idx, area) in preview.areas.iter().enumerate() {
            let slot = project_rect_into(*area, target_disp.work_area, canvas);
            p.fill_rounded_rect(slot, 4.0, pal.jade_soft);
            p.stroke_rounded_rect(slot, 4.0, p.one_px(), pal.jade_ring);
            let num_text = (idx + 1).to_string();
            p.draw_text_tabular(
                &num_text,
                DipRect::new(slot.x + 4.0, slot.y + 3.0, 16.0, 16.0),
                TextStyle::Badge,
                pal.jade,
                TextAlign::Left,
                true,
            );
            if let Some(item) = selected.get(idx)
                && slot.w > 46.0
                && slot.h > 26.0
            {
                p.draw_text(
                    &item.info.app_name,
                    DipRect::new(
                        slot.x + 6.0,
                        slot.y + 20.0,
                        slot.w - 12.0,
                        (slot.h - 22.0).max(14.0),
                    ),
                    TextStyle::Caption,
                    pal.ink_primary,
                    TextAlign::Left,
                    false,
                );
            }
        }
    }

    let (q_hdr, mut q_rest) = top_area.split_top(18.0, 6.0);
    let q_title = format!("已选序列 ({})", selected.len());
    p.draw_text_tabular(
        &q_title,
        q_hdr,
        TextStyle::SmallMedium,
        pal.ink_secondary,
        TextAlign::Left,
        true,
    );
    p.draw_text(
        "1 号为主位",
        q_hdr,
        TextStyle::Caption,
        pal.ink_tertiary,
        TextAlign::Right,
        true,
    );

    let ordered_indices = state.selected_candidate_indices();
    let max_rows = ((q_rest.h / 28.0).floor() as usize).min(6);
    for (pos, &cand_idx) in ordered_indices.iter().take(max_rows).enumerate() {
        let (row, next_r) = q_rest.split_top(25.0, 3.0);
        q_rest = next_r;
        let item = &state.candidates()[cand_idx];
        p.fill_rounded_rect(row, 5.0, pal.elevated);
        p.stroke_rounded_rect(row, 5.0, p.one_px(), pal.border);

        let ord_badge = DipRect::new(row.x + 5.0, row.y + 4.0, 17.0, 17.0);
        p.fill_rounded_rect(ord_badge, 8.5, pal.jade_soft);
        p.draw_text_tabular(
            &(pos + 1).to_string(),
            ord_badge,
            TextStyle::Caption,
            pal.jade,
            TextAlign::Center,
            true,
        );

        p.draw_text(
            &item.info.title,
            DipRect::new(row.x + 27.0, row.y, (row.w - 94.0).max(20.0), row.h),
            TextStyle::Caption,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );

        let rm_btn = DipRect::new(row.right() - 22.0, row.y + 3.0, 18.0, 19.0);
        let dn_btn = DipRect::new(row.right() - 42.0, row.y + 3.0, 18.0, 19.0);
        let up_btn = DipRect::new(row.right() - 62.0, row.y + 3.0, 18.0, 19.0);

        let can_up = pos > 0;
        let can_dn = pos + 1 < ordered_indices.len();
        paint_mini_icon_btn(
            p,
            pal,
            up_btn,
            "↑",
            can_up,
            state.hovered == Some(HitTarget::MoveSelected(cand_idx, -1)),
        );
        paint_mini_icon_btn(
            p,
            pal,
            dn_btn,
            "↓",
            can_dn,
            state.hovered == Some(HitTarget::MoveSelected(cand_idx, 1)),
        );
        paint_mini_icon_btn(
            p,
            pal,
            rm_btn,
            "×",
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

    let btn = DipRect::new(commit_area.x, commit_area.y + 4.0, commit_area.w, 38.0);
    let enabled = preview.can_confirm;
    let hovered = enabled && state.hovered == Some(HitTarget::CommitArrange);
    p.fill_rounded_rect(
        btn,
        7.0,
        if !enabled {
            pal.elevated
        } else if hovered {
            pal.jade_strong
        } else {
            pal.jade
        },
    );
    if !enabled {
        p.stroke_rounded_rect(btn, 7.0, p.one_px(), pal.border);
    }
    let label = if enabled {
        format!("排布 {} 扇窗口  ↵", selected.len())
    } else if selected.len() >= 2 {
        preview.message
    } else {
        "请至少选择 2 扇窗口".into()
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

fn paint_mini_icon_btn(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    rect: DipRect,
    glyph: &str,
    enabled: bool,
    hovered: bool,
) {
    if enabled && hovered {
        p.fill_rounded_rect(rect, 4.0, pal.elevated_hover);
    }
    p.draw_text(
        glyph,
        rect,
        TextStyle::Caption,
        if enabled {
            pal.ink_secondary
        } else {
            pal.ink_tertiary.with_alpha(0.35)
        },
        TextAlign::Center,
        true,
    );
}

fn paint_display_minimap(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    area: DipRect,
    state: &Surface1State,
    hit_map: &mut HitMap,
) {
    p.fill_rounded_rect(area, 7.0, pal.inset);
    p.stroke_rounded_rect(area, 7.0, p.one_px(), pal.border);

    if state.displays.is_empty() {
        return;
    }

    let canvas = area.inset(6.0, 6.0);
    let union = displays_union_bounds(&state.displays);
    for (idx, disp) in state.displays.iter().enumerate() {
        let raw_tile = project_rect_into(disp.bounds, union, canvas);
        let tile = raw_tile.inset(2.0, 1.0);
        if tile.w < 16.0 || tile.h < 16.0 {
            continue;
        }
        let active = disp.id == state.target_display;
        let hovered = state.hovered == Some(HitTarget::DisplayTile(disp.id));
        p.fill_rounded_rect(
            tile,
            5.0,
            if active {
                pal.jade_soft
            } else if hovered {
                pal.elevated_hover
            } else {
                pal.elevated
            },
        );
        p.stroke_rounded_rect(
            tile,
            5.0,
            p.one_px(),
            if active { pal.jade } else { pal.border },
        );
        let title = if disp.is_primary {
            format!("主屏 D{}", idx + 1)
        } else {
            format!("副屏 D{}", idx + 1)
        };
        p.draw_text(
            &title,
            DipRect::new(tile.x + 6.0, tile.y + 5.0, (tile.w - 12.0).max(8.0), 16.0),
            TextStyle::SmallMedium,
            if active { pal.jade } else { pal.ink_primary },
            TextAlign::Left,
            true,
        );
        let res = format!(
            "{}×{} · {}%",
            disp.bounds.width,
            disp.bounds.height,
            (disp.scale_factor * 100.0).round() as i32
        );
        p.draw_text_tabular(
            &res,
            DipRect::new(tile.x + 6.0, tile.y + 23.0, (tile.w - 12.0).max(8.0), 16.0),
            TextStyle::Caption,
            pal.ink_tertiary,
            TextAlign::Left,
            true,
        );
        hit_map.push(tile, HitTarget::DisplayTile(disp.id));
    }
}

fn displays_union_bounds(displays: &[DisplayArea]) -> Rect {
    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;
    for d in displays {
        min_x = min_x.min(d.bounds.x);
        min_y = min_y.min(d.bounds.y);
        max_x = max_x.max(d.bounds.x + d.bounds.width);
        max_y = max_y.max(d.bounds.y + d.bounds.height);
    }
    Rect::new(min_x, min_y, (max_x - min_x).max(1), (max_y - min_y).max(1))
}

fn paint_bottom_strip(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    footer: DipRect,
    state: &Surface1State,
    hit_map: &mut HitMap,
) {
    let row = footer.inset(14.0, 7.0);
    let has_snaps = !state.snapshots.is_empty();

    let (badge, rest) = row.split_left(104.0, 10.0);
    p.fill_rounded_rect(
        badge,
        5.0,
        if has_snaps {
            pal.jade_softer
        } else {
            pal.inset
        },
    );
    p.stroke_rounded_rect(
        badge,
        5.0,
        p.one_px(),
        if has_snaps { pal.jade_ring } else { pal.border },
    );
    let depth_label = format!("快照栈 · {} 步", state.snapshots.len());
    p.draw_text_tabular(
        &depth_label,
        badge,
        TextStyle::Caption,
        if has_snaps {
            pal.jade
        } else {
            pal.ink_tertiary
        },
        TextAlign::Center,
        true,
    );

    let (summary_area, undo_btn) = rest.split_right(166.0, 10.0);
    let summary_text = match state.snapshots.first() {
        Some(top) => format!("最近快照：{}（{} 扇窗口）", top.label, top.window_count),
        None => "尚无历史快照，排布后自动入栈可随时回退".into(),
    };
    p.draw_text(
        &summary_text,
        summary_area,
        TextStyle::Small,
        if has_snaps {
            pal.ink_secondary
        } else {
            pal.ink_tertiary
        },
        TextAlign::Left,
        true,
    );

    let undo_hover = has_snaps && state.hovered == Some(HitTarget::UndoLatest);
    p.fill_rounded_rect(
        undo_btn,
        6.0,
        if !has_snaps {
            pal.inset
        } else if undo_hover {
            pal.jade_soft
        } else {
            pal.elevated
        },
    );
    p.stroke_rounded_rect(
        undo_btn,
        6.0,
        p.one_px(),
        if undo_hover {
            pal.jade_ring
        } else {
            pal.border
        },
    );
    let undo_label = format!("撤销上一步  {}", state.undo_shortcut);
    p.draw_text(
        &undo_label,
        undo_btn,
        TextStyle::Caption,
        if has_snaps {
            pal.ink_primary
        } else {
            pal.ink_tertiary
        },
        TextAlign::Center,
        true,
    );
    if has_snaps {
        hit_map.push(undo_btn, HitTarget::UndoLatest);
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

fn ensure_focused_card_visible(state: &mut Surface1State, viewport_h: f32) {
    if viewport_h <= 1.0 {
        return;
    }
    let row = state.focused_filtered_idx / GRID_COLS;
    let card_top = row as f32 * (CARD_HEIGHT_DIP + CARD_GAP_DIP);
    let card_bottom = card_top + CARD_HEIGHT_DIP;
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
        WM_PAINT => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                render_and_sync_hud(hwnd, &mut inner);
            }
            let _ = unsafe { ValidateRect(Some(hwnd), None) };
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
            {
                hide_hud_inner(hwnd, &mut inner);
            }
            LRESULT(0)
        }
        WM_IME_STARTCOMPOSITION => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                let caret = inner.search_caret_px;
                if let Some(state) = &mut inner.state {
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
                        state.scroll_y = 0.0;
                        state.clamp_focus();
                        changed = true;
                    }
                    // Strip GCS_RESULTSTR before forwarding so DefWindowProcW does not
                    // also synthesize duplicate WM_CHAR events for committed Chinese text.
                    forward_lparam = LPARAM((bits & !GCS_RESULTSTR.0) as isize);
                }
                if (bits & GCS_COMPSTR.0) != 0 {
                    let comp = read_ime_string(hwnd, GCS_COMPSTR).unwrap_or_default();
                    let cursor = read_ime_cursor(hwnd);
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
                if let Some(state) = &mut inner.state {
                    state.search.end_composition();
                }
                if inner.visible {
                    render_and_sync_hud(hwnd, &mut inner);
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_SYSKEYDOWN => {
            let vk = wparam.0 as u32;
            let handled = if let Ok(mut inner) = cell.try_borrow_mut() {
                let mut did = false;
                if let Some(state) = &mut inner.state {
                    match vk {
                        0x30 => {
                            state.set_layout_kind(ArrangementKind::Automatic);
                            did = true;
                        }
                        0x31 => {
                            state.set_layout_kind(ArrangementKind::Columns);
                            did = true;
                        }
                        0x32 => {
                            state.set_layout_kind(ArrangementKind::MainAndOthers);
                            did = true;
                        }
                        0x33 => {
                            state.set_layout_kind(ArrangementKind::Grid);
                            did = true;
                        }
                        0x53 => {
                            state.rotate_selected();
                            did = true;
                        }
                        _ => {}
                    }
                }
                if did && inner.visible {
                    render_and_sync_hud(hwnd, &mut inner);
                }
                did
            } else {
                false
            };
            if handled {
                LRESULT(0)
            } else {
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
        }
        WM_SYSCHAR => LRESULT(0),
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_PROCESSKEY.0 {
                return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
            }
            let Ok(mut inner) = cell.try_borrow_mut() else {
                return LRESULT(0);
            };
            if inner
                .state
                .as_ref()
                .is_some_and(|s| s.search.is_composing())
            {
                return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
            }

            let ctrl_down = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
            if ctrl_down && vk == crate::settings::VK_OEM_COMMA_CODE as u16 {
                hide_hud_inner(hwnd, &mut inner);
                dispatch_action(&inner, HudAction::OpenSettings);
                return LRESULT(0);
            }
            if vk == VK_ESCAPE.0 {
                let action = inner
                    .state
                    .as_mut()
                    .map(|s| s.search.on_key(SearchKey::Escape));
                if action == Some(SearchAction::Dismiss) {
                    hide_hud_inner(hwnd, &mut inner);
                }
                return LRESULT(0);
            }
            if vk == VK_RETURN.0 {
                let action = inner
                    .state
                    .as_mut()
                    .map(|s| s.search.on_key(SearchKey::Enter));
                if action == Some(SearchAction::Submit) {
                    if ctrl_down {
                        let (display_id, kind) = inner
                            .state
                            .as_ref()
                            .map(|s| (Some(s.target_display), s.layout_kind))
                            .unwrap_or((None, ArrangementKind::Automatic));
                        hide_hud_inner(hwnd, &mut inner);
                        dispatch_action(
                            &inner,
                            HudAction::QuickMru {
                                count: 2,
                                display_id,
                                kind,
                            },
                        );
                    } else if let Some(state) = &mut inner.state {
                        let preview = state.evaluate_preview();
                        if preview.can_confirm {
                            let window_ids = state.selected_window_ids();
                            let display_id = state.target_display;
                            let kind = state.layout_kind;
                            let gap = Some(state.gap_px);
                            hide_hud_inner(hwnd, &mut inner);
                            dispatch_action(
                                &inner,
                                HudAction::CommitArrange {
                                    window_ids,
                                    display_id,
                                    kind,
                                    gap,
                                },
                            );
                        } else {
                            state.notice = Some(HudNotice {
                                severity: NoticeSeverity::Info,
                                text: preview.message,
                            });
                            render_and_sync_hud(hwnd, &mut inner);
                        }
                    }
                }
                return LRESULT(0);
            }
            if vk == VK_BACK.0 {
                let changed = if let Some(state) = &mut inner.state {
                    state.focus_zone = FocusZone::Search;
                    let res = state.search.on_key(SearchKey::Backspace);
                    if res == SearchAction::Changed {
                        state.scroll_y = 0.0;
                        state.clamp_focus();
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if changed {
                    render_and_sync_hud(hwnd, &mut inner);
                }
                return LRESULT(0);
            }
            if vk == VK_LEFT.0 || vk == VK_RIGHT.0 || vk == VK_UP.0 || vk == VK_DOWN.0 {
                let delta = match vk {
                    x if x == VK_LEFT.0 => -1,
                    x if x == VK_RIGHT.0 => 1,
                    x if x == VK_UP.0 => -(GRID_COLS as isize),
                    _ => GRID_COLS as isize,
                };
                let vp_h = inner.cards_viewport_dip.h;
                if let Some(state) = &mut inner.state {
                    state.navigate_grid(delta);
                    ensure_focused_card_visible(state, vp_h);
                }
                render_and_sync_hud(hwnd, &mut inner);
                return LRESULT(0);
            }
            if vk == VK_SPACE.0 {
                let should_toggle = inner
                    .state
                    .as_ref()
                    .is_some_and(|s| s.focus_zone == FocusZone::Grid || s.search.is_empty());
                if should_toggle {
                    inner.swallow_next_space = true;
                    if let Some(state) = &mut inner.state {
                        state.toggle_focused();
                    }
                    render_and_sync_hud(hwnd, &mut inner);
                    return LRESULT(0);
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_CHAR => {
            let code = wparam.0 as u32;
            if let Ok(mut inner) = cell.try_borrow_mut() {
                if code == 0x20 && inner.swallow_next_space {
                    inner.swallow_next_space = false;
                    return LRESULT(0);
                }
                inner.swallow_next_space = false;
                if let Some(ch) = char::from_u32(code)
                    && ch != '\x08'
                    && !ch.is_control()
                {
                    let changed = if let Some(state) = &mut inner.state {
                        state.focus_zone = FocusZone::Search;
                        if state.search.on_char(ch) {
                            state.scroll_y = 0.0;
                            state.clamp_focus();
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    if changed {
                        render_and_sync_hud(hwnd, &mut inner);
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as f32;
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                let mut scrolled = false;
                if let Some(state) = &mut inner.state
                    && state.max_scroll_y > 0.0
                {
                    let next =
                        (state.scroll_y - (delta / 120.0) * 56.0).clamp(0.0, state.max_scroll_y);
                    if (next - state.scroll_y).abs() > 0.1 {
                        state.scroll_y = next;
                        scrolled = true;
                    }
                }
                if scrolled {
                    render_and_sync_hud(hwnd, &mut inner);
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
                    render_and_sync_hud(hwnd, &mut inner);
                }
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
                    handle_hud_click(hwnd, &mut inner, target);
                }
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn handle_hud_click(hwnd: HWND, inner: &mut HudInner, target: HitTarget) {
    match target {
        HitTarget::SearchBox => {
            if let Some(state) = &mut inner.state {
                state.focus_zone = FocusZone::Search;
            }
            render_and_sync_hud(hwnd, inner);
        }
        HitTarget::SearchClear => {
            if let Some(state) = &mut inner.state {
                state.search.clear();
                state.scroll_y = 0.0;
                state.clamp_focus();
            }
            render_and_sync_hud(hwnd, inner);
        }
        HitTarget::MruQuick(count) => {
            let (display_id, kind) = inner
                .state
                .as_ref()
                .map(|s| (Some(s.target_display), s.layout_kind))
                .unwrap_or((None, ArrangementKind::Automatic));
            hide_hud_inner(hwnd, inner);
            dispatch_action(
                inner,
                HudAction::QuickMru {
                    count,
                    display_id,
                    kind,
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
                state.move_selected(cand_idx, delta);
            }
            render_and_sync_hud(hwnd, inner);
        }
        HitTarget::RemoveSelected(cand_idx) => {
            if let Some(state) = &mut inner.state {
                state.toggle_candidate(cand_idx);
            }
            render_and_sync_hud(hwnd, inner);
        }
        HitTarget::CommitArrange => {
            if let Some(state) = &inner.state {
                let preview = state.evaluate_preview();
                if preview.can_confirm {
                    let window_ids = state.selected_window_ids();
                    let display_id = state.target_display;
                    let kind = state.layout_kind;
                    let gap = Some(state.gap_px);
                    hide_hud_inner(hwnd, inner);
                    dispatch_action(
                        inner,
                        HudAction::CommitArrange {
                            window_ids,
                            display_id,
                            kind,
                            gap,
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
