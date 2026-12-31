use std::cell::RefCell;
use std::rc::Rc;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
    GetCursorPos, GetWindowLongPtrW, HCURSOR, HWND_TOPMOST, IDC_ARROW, LoadCursorW, PostMessageW,
    RegisterClassW, SW_HIDE, SW_SHOW, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, WA_INACTIVE, WM_ACTIVATE, WM_CLOSE, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};
use windows::core::w;

use crate::d2d::{
    DCompSurface, FramePainter, GraphicsContext, TextAlign, TextStyle, apply_window_backdrop,
    rect_to_protocol, resolve_backdrop,
};
use crate::layout_box::{DipRect, DpiScale, anchor_popover};
use crate::settings::HotkeySlot;
use crate::state::{HitMap, HitTarget, NoticeSeverity, TrayPopoverState};
use crate::theme::{BackdropKind, Palette, ThemeMode};

const POPOVER_CLASS: windows::core::PCWSTR = w!("PaneSetTrayPopoverWindow");
#[cfg(feature = "panels-preview")]
mod panels;
#[cfg(feature = "panels-preview")]
use panels::{QuickRows, compute_popover_height, paint_popover};
#[cfg(feature = "panels-preview")]
const POPOVER_WIDTH_DIP: f32 = 368.;
#[cfg(not(feature = "panels-preview"))]
const POPOVER_WIDTH_DIP: f32 = 340.0;
#[cfg(not(feature = "panels-preview"))]
const POPOVER_RADIUS_DIP: f32 = 18.0;

pub const WM_APP_POPOVER_ACTION: u32 = 0x8000 + 0x31;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum PopoverCommand {
    SummonHud = 1,
    Mru2 = 2,
    ArrangeScreen = 3,
    UndoLatest = 4,
    Refresh = 5,
    Quit = 6,
    OpenSettings = 7,
    SelectScreen = 8,
    RestoreSnapshotBase = 100,
}

#[cfg(not(feature = "panels-preview"))]
const ACTIONS: [(&str, HotkeySlot, HitTarget); 5] = [
    (
        "打开窗口总览",
        HotkeySlot::ToggleHud,
        HitTarget::TraySummonHud,
    ),
    (
        "本屏选窗",
        HotkeySlot::SelectScreen,
        HitTarget::TraySelectScreen,
    ),
    ("最近两窗并排", HotkeySlot::ArrangeMru2, HitTarget::TrayMru2),
    (
        "排布当前屏幕",
        HotkeySlot::ArrangeScreen,
        HitTarget::TrayArrangeScreen,
    ),
    ("撤销上次排布", HotkeySlot::Undo, HitTarget::TrayUndoLatest),
];

#[cfg(not(feature = "panels-preview"))]
#[derive(Clone, Copy, Default)]
struct QuickRows {
    #[cfg(feature = "paper-ui")]
    widths: [f32; ACTIONS.len()],
    wrapped: [bool; ACTIONS.len()],
}

#[cfg(not(feature = "panels-preview"))]
impl QuickRows {
    fn measure(_state: &TrayPopoverState, _graphics: &GraphicsContext) -> Self {
        #[cfg(not(feature = "paper-ui"))]
        {
            Self::default()
        }
        #[cfg(feature = "paper-ui")]
        {
            use crate::{d2d::typography, paper::tokens};
            let mut rows = Self::default();
            let budget = POPOVER_WIDTH_DIP - tokens::SIZE_34 - tokens::SIZE_48;
            for (i, (label, slot, _)) in ACTIONS.into_iter().enumerate() {
                let key =
                    crate::hotkeys::shortcut_label(&_state.hotkeys, &_state.hotkey_conflicts, slot);
                let w = typography::key_width(_graphics, &key);
                rows.widths[i] = w;
                rows.wrapped[i] =
                    w + typography::width(_graphics, label, TextStyle::BodyMedium) > budget;
            }
            rows
        }
    }
    fn extra(&self, idx: usize) -> f32 {
        #[cfg(feature = "paper-ui")]
        if self.wrapped[idx] {
            return crate::paper::tokens::SIZE_24;
        }
        #[cfg(not(feature = "paper-ui"))]
        let _ = idx;
        0.
    }
}
struct PopoverInner {
    #[cfg(feature = "panels-preview")]
    pressed: Option<HitTarget>,
    quick: QuickRows,
    host_hwnd: HWND,
    graphics: Rc<GraphicsContext>,
    surface: Option<DCompSurface>,
    theme: ThemeMode,
    backdrop: BackdropKind,
    state: TrayPopoverState,
    hit_map: HitMap,
    dpi: u32,
    visible: bool,
    showing: bool,
    scroll: f32,
}

pub struct TrayPopover {
    hwnd: HWND,
    inner: Box<RefCell<PopoverInner>>,
}

impl TrayPopover {
    pub fn create(
        host_hwnd: HWND,
        graphics: Rc<GraphicsContext>,
        theme: ThemeMode,
    ) -> windows::core::Result<Self> {
        let hinstance = unsafe { GetModuleHandleW(None)? };
        let cursor = unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or(HCURSOR::default()) };
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(popover_wnd_proc),
            hInstance: hinstance.into(),
            hCursor: cursor,
            lpszClassName: POPOVER_CLASS,
            ..Default::default()
        };
        unsafe {
            let _ = RegisterClassW(&wc);
        }

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                POPOVER_CLASS,
                w!("PaneSet Tray"),
                WS_POPUP,
                0,
                0,
                336,
                420,
                Some(host_hwnd),
                None,
                Some(hinstance.into()),
                None,
            )?
        };

        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let backdrop = apply_window_backdrop(hwnd, theme, resolve_backdrop());

        let inner = Box::new(RefCell::new(PopoverInner {
            #[cfg(feature = "panels-preview")]
            pressed: None,
            quick: QuickRows::default(),
            host_hwnd,
            graphics,
            surface: None,
            theme,
            backdrop,
            state: TrayPopoverState::default(),
            hit_map: HitMap::default(),
            dpi,
            visible: false,
            showing: false,
            scroll: 0.,
        }));
        let ptr = (&*inner as *const RefCell<PopoverInner>) as isize;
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

    pub fn set_theme(&self, theme: ThemeMode) {
        let mut inner = self.inner.borrow_mut();
        inner.theme = theme;
        inner.backdrop = apply_window_backdrop(self.hwnd, theme, resolve_backdrop());
        if inner.visible {
            render_popover(self.hwnd, &mut inner);
        }
    }

    pub fn show(&self, state: TrayPopoverState, anchor_override: Option<POINT>) {
        let anchor = anchor_override.unwrap_or_else(|| {
            let mut pt = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut pt);
            }
            pt
        });

        let work_area = work_area_at_point(anchor);
        #[cfg(feature = "panels-preview")]
        let hmon_dpi = crate::settings_window::controls::monitor_dpi(work_area, self.hwnd);
        #[cfg(not(feature = "panels-preview"))]
        let hmon_dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);
        let scale = DpiScale::from_dpi(hmon_dpi);
        #[cfg(feature = "panels-preview")]
        let quick = QuickRows::measure(
            &state,
            &self.inner.borrow().graphics,
            POPOVER_WIDTH_DIP
                .min(scale.to_dip((work_area.width - 2 * scale.to_px_i32(8.)).max(1) as f32)),
        );
        #[cfg(not(feature = "panels-preview"))]
        let quick = QuickRows::measure(&state, &self.inner.borrow().graphics);
        let desired_h_dip = compute_popover_height(&state, quick);
        let width_px = scale.to_px_i32(POPOVER_WIDTH_DIP);
        #[cfg(feature = "panels-preview")]
        let desired_h_dip = desired_h_dip.min(684.);
        let height_px = scale.to_px_i32(desired_h_dip);
        let rect = anchor_popover(
            anchor.x,
            anchor.y,
            work_area,
            width_px,
            height_px,
            scale.to_px_i32(8.0),
        );

        {
            let mut inner = self.inner.borrow_mut();
            #[cfg(feature = "panels-preview")]
            panels::cancel_press(self.hwnd, &mut inner);
            inner.showing = true;
            inner.scroll = 0.;
            inner.quick = quick;
            inner.state = state;
            inner.dpi = hmon_dpi;
            ensure_surface(&mut inner, self.hwnd, rect.width as u32, rect.height as u32);
            render_popover(self.hwnd, &mut inner);
        }

        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
            let _ = ShowWindow(self.hwnd, SW_SHOW);
        }
        crate::hotkeys::focus_keyboard_window(self.hwnd);

        let mut inner = self.inner.borrow_mut();
        inner.visible = true;
        inner.showing = false;
        let updated_dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);
        if updated_dpi != inner.dpi {
            inner.dpi = updated_dpi;
            ensure_surface(&mut inner, self.hwnd, rect.width as u32, rect.height as u32);
            render_popover(self.hwnd, &mut inner);
        }
    }

    pub fn hide(&self) {
        let mut inner = self.inner.borrow_mut();
        if !inner.visible {
            return;
        }
        #[cfg(feature = "panels-preview")]
        panels::cancel_press(self.hwnd, &mut inner);
        inner.visible = false;
        inner.state.hovered = None;
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
        inner.surface = None;
        inner.graphics.trim();
    }
}

impl Drop for TrayPopover {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn work_area_at_point(pt: POINT) -> paneset_protocol::Rect {
    let hmon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(hmon, &mut mi).as_bool() } {
        rect_to_protocol(mi.rcWork)
    } else {
        paneset_protocol::Rect::new(0, 0, 1920, 1040)
    }
}

#[cfg(not(feature = "panels-preview"))]
fn compute_popover_height(state: &TrayPopoverState, quick: QuickRows) -> f32 {
    let mut h = 2.0 + 49.0 + 28.0 + 58.0; // outer + footer + inset + header
    if !state.hotkey_conflicts.is_empty() {
        h += 24.0 + (state.hotkey_conflicts.len().min(4) as f32) * 18.0 + 10.0;
    }
    if state.last_notice.is_some() {
        h += 34.0 + 8.0;
    }
    h += 9.0
        + (0..ACTIONS.len())
            .map(|i| 38.0 + quick.extra(i))
            .sum::<f32>();
    h += 9.0 + 28.0; // div2 + snapshot header
    if state.snapshots.is_empty() {
        h += 38.0;
    } else {
        let count = state.snapshots.len().min(4) as f32;
        h += count * 44.0 + (count - 1.0) * 6.0;
    }
    h
}

fn ensure_surface(inner: &mut PopoverInner, hwnd: HWND, width_px: u32, height_px: u32) {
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

fn render_popover(_hwnd: HWND, inner: &mut PopoverInner) {
    let palette = Palette::for_mode(inner.theme)
        .with_transparency(inner.graphics.transparency.get(), inner.backdrop);
    let backdrop = inner.backdrop;
    let graphics = Rc::clone(&inner.graphics);
    let state = &inner.state;
    let hit_map = &mut inner.hit_map;
    hit_map.clear();

    let Some(surface) = &mut inner.surface else {
        return;
    };

    let _ = surface.render_panel(&graphics, |p| {
        paint_popover(
            p,
            &palette,
            backdrop,
            state,
            hit_map,
            inner.scroll,
            inner.quick,
        );
        hit_map.feedback(p, state.hovered, &palette);
    });
}

#[cfg(not(feature = "panels-preview"))]
fn paint_popover(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    backdrop: BackdropKind,
    state: &TrayPopoverState,
    hit_map: &mut HitMap,
    scroll: f32,
    quick: QuickRows,
) {
    p.draw_window_shell(pal, backdrop, POPOVER_RADIUS_DIP);
    let root = p.bounds_dip.inset(1.0, 1.0);
    let (main_area, footer) = root.split_bottom(48.0, 1.0);
    p.panel_background(footer, POPOVER_RADIUS_DIP - 1.0, pal.footer_bg);
    p.fill_rect(
        DipRect::new(root.x, footer.y - p.one_px(), root.w, p.one_px()),
        pal.divider,
    );

    p.push_clip(main_area);
    let overflow = (compute_popover_height(state, quick) - p.bounds_dip.h).max(0.);
    let content = DipRect::new(
        main_area.x,
        main_area.y - scroll,
        main_area.w,
        main_area.h + overflow,
    )
    .inset(16., 14.);
    let (header, mut rest) = content.split_top(48.0, 10.0);

    p.draw_paneset_mark(header.x + 6., header.y + 10., 28., pal.accent);
    p.draw_text(
        "PaneSet",
        header.split_left(44., 0.).1,
        TextStyle::Brand,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    let connected = state.status.is_some();
    p.draw_text(
        if connected {
            "●  运行中"
        } else {
            "●  未连接"
        },
        header.inset(8., 0.),
        TextStyle::Small,
        if connected { pal.accent } else { pal.crimson },
        TextAlign::Right,
        true,
    );
    if !state.hotkey_conflicts.is_empty() {
        let box_h = 24.0 + (state.hotkey_conflicts.len().min(4) as f32) * 18.0;
        let (conflict_box, next) = rest.split_top(box_h, 10.0);
        rest = next;
        p.fill_rounded_rect(conflict_box, 8.0, pal.amber_soft);
        p.stroke_rounded_rect(conflict_box, 8.0, p.one_px(), pal.amber_ring);
        let inner_box = conflict_box.inset(10.0, 6.0);
        let (c_hdr, mut c_rows) = inner_box.split_top(16.0, 2.0);
        p.draw_text(
            "部分全局快捷键冲突（可点击菜单触发）",
            c_hdr,
            TextStyle::Caption,
            pal.amber,
            TextAlign::Left,
            true,
        );
        for conflict in state.hotkey_conflicts.iter().take(4) {
            let (row, next_r) = c_rows.split_top(16.0, 2.0);
            c_rows = next_r;
            let line = format!("{} · {}", conflict.shortcut, conflict.action_label);
            p.draw_text_tabular(
                &line,
                row,
                TextStyle::Caption,
                pal.ink_primary,
                TextAlign::Left,
                true,
            );
        }
    }

    if let Some(notice) = &state.last_notice {
        let (n_box, next) = rest.split_top(34.0, 8.0);
        rest = next;
        let (bg, border, fg) = match notice.severity {
            NoticeSeverity::Info => (pal.accent_softer, pal.accent_ring, pal.accent),
            NoticeSeverity::Warning => (pal.amber_soft, pal.amber_ring, pal.amber),
            NoticeSeverity::Error => (pal.crimson_soft, pal.crimson_ring, pal.crimson),
        };
        p.fill_rounded_rect(n_box, 7.0, bg);
        p.stroke_rounded_rect(n_box, 7.0, p.one_px(), border);
        p.draw_text(
            &notice.text,
            n_box.inset(10.0, 0.0),
            TextStyle::Small,
            fg,
            TextAlign::Left,
            true,
        );
    }

    let (div1, next) = rest.split_top(1.0, 8.0);
    rest = next;
    p.fill_rect(div1, pal.divider);

    for (idx, (label, slot, target)) in ACTIONS.into_iter().enumerate() {
        let kbd = crate::hotkeys::shortcut_label(&state.hotkeys, &state.hotkey_conflicts, slot);
        let extra = quick.extra(idx);
        let (row, next) = rest.split_top(34.0 + extra, 4.0);
        rest = next;
        let hovered = state.hovered == Some(target);
        if hovered {
            let slider = p.motion.rect(crate::motion::Track::Hover, row);
            p.fill_rounded_rect(slider, 10., pal.elevated_hover);
        }
        let glyph = DipRect::new(row.x + 8., row.y + 9., 16., 16.);
        match target {
            HitTarget::TrayUndoLatest => p.draw_icon_undo(glyph, pal.ink_secondary),
            HitTarget::TraySummonHud => p.stroke_rounded_rect(glyph, 3., 1.5, pal.ink_secondary),
            _ => p.draw_layout_glyph(
                glyph,
                if target == HitTarget::TrayMru2 {
                    paneset_protocol::ArrangementKind::Columns
                } else {
                    paneset_protocol::ArrangementKind::Grid
                },
                pal.ink_secondary,
            ),
        }
        #[cfg(feature = "paper-ui")]
        let kbd_w = quick.widths[idx];
        #[cfg(not(feature = "paper-ui"))]
        let kbd_w = p.measure_text_width(&kbd, TextStyle::MonoSmall, 128.0) + 14.0;
        let kbd_x = if quick.wrapped[idx] {
            row.x + 36.
        } else {
            row.right() - kbd_w - 8.
        };
        let kbd_rect = DipRect::new(kbd_x, row.y + 6. + extra, kbd_w, 22.);
        let end = if quick.wrapped[idx] {
            row.right()
        } else {
            kbd_rect.x
        };
        p.draw_text(
            label,
            DipRect::new(
                row.x + 36.0,
                row.y,
                (end - row.x - 40.0).max(20.0),
                row.h - extra,
            ),
            TextStyle::BodyMedium,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );

        p.draw_text_tabular(
            &kbd,
            kbd_rect,
            TextStyle::shortcut(&kbd),
            pal.kbd_ink,
            TextAlign::Center,
            true,
        );
        hit_map.push(row, target);
    }

    let (div2, next) = rest.split_top(1.0, 8.0);
    rest = next;
    p.fill_rect(div2, pal.divider);

    let (snap_hdr, next) = rest.split_top(20.0, 8.0);
    rest = next;
    p.draw_text(
        "最近排布",
        snap_hdr,
        TextStyle::SmallMedium,
        pal.ink_secondary,
        TextAlign::Left,
        true,
    );
    let depth_text = format!("{} 步", state.snapshots.len());
    p.draw_text_tabular(
        &depth_text,
        snap_hdr,
        TextStyle::Caption,
        pal.ink_tertiary,
        TextAlign::Right,
        true,
    );

    if state.snapshots.is_empty() {
        let (empty_row, _) = rest.split_top(38.0, 0.0);
        p.fill_rounded_rect(empty_row, 7.0, pal.inset);
        p.stroke_rounded_rect(empty_row, 7.0, p.one_px(), pal.divider);
        p.draw_text(
            "暂无排布记录",
            empty_row,
            TextStyle::Small,
            pal.ink_tertiary,
            TextAlign::Center,
            true,
        );
    } else {
        for (idx, snap) in state.snapshots.iter().take(4).enumerate() {
            let (row, next) = rest.split_top(44.0, 6.0);
            rest = next;
            let target = HitTarget::TrayRestoreSnapshot(idx);
            let hovered = state.hovered == Some(target);
            p.fill_rounded_rect(
                row,
                7.0,
                if hovered {
                    pal.elevated_hover
                } else {
                    pal.elevated
                },
            );
            p.stroke_rounded_rect(
                row,
                7.0,
                p.one_px(),
                if hovered { pal.accent_ring } else { pal.border },
            );
            let text_w = row.w - 64.0;
            p.draw_text(
                &snap.label,
                DipRect::new(row.x + 10.0, row.y + 5.0, text_w, 17.0),
                TextStyle::SmallMedium,
                pal.ink_primary,
                TextAlign::Left,
                true,
            );
            let meta = if idx == 0 {
                format!("#{} · {} 窗 · 最近", snap.id, snap.window_count)
            } else {
                format!(
                    "#{} · {} 窗 · 回退 {} 步",
                    snap.id,
                    snap.window_count,
                    idx + 1
                )
            };
            p.draw_text_tabular(
                &meta,
                DipRect::new(row.x + 10.0, row.y + 23.0, text_w, 15.0),
                TextStyle::Caption,
                pal.ink_tertiary,
                TextAlign::Left,
                true,
            );
            p.draw_text(
                "恢复",
                DipRect::new(row.right() - 48.0, row.y, 38.0, row.h),
                TextStyle::SmallMedium,
                pal.accent,
                TextAlign::Right,
                true,
            );
            hit_map.push(row, target);
        }
    }

    p.pop_clip();
    hit_map.clip(main_area);
    if overflow > 1. {
        let h = main_area.h * main_area.h / (main_area.h + overflow);
        p.fill_rounded_rect(
            DipRect::new(
                main_area.right() - 6.,
                main_area.y + (main_area.h - h) * scroll / overflow,
                3.,
                h,
            ),
            1.5,
            pal.scrollbar_thumb,
        );
    }
    let foot_in = footer.inset(16.0, 9.0);
    let settings_btn = foot_in.grid_cell(3, 8., 0., foot_in.h, 0);
    let settings_hovered = state.hovered == Some(HitTarget::TrayOpenSettings);
    p.fill_rounded_rect(
        settings_btn,
        6.5,
        if settings_hovered {
            pal.elevated_hover
        } else {
            pal.elevated
        },
    );
    p.stroke_rounded_rect(settings_btn, 6.5, p.one_px(), pal.border);
    p.draw_text(
        "设置",
        settings_btn,
        TextStyle::SmallMedium,
        pal.ink_primary,
        TextAlign::Center,
        true,
    );
    hit_map.push(settings_btn, HitTarget::TrayOpenSettings);

    let refresh_btn = foot_in.grid_cell(3, 8., 0., foot_in.h, 1);
    let refresh_hovered = state.hovered == Some(HitTarget::TrayRefresh);
    p.fill_rounded_rect(
        refresh_btn,
        6.5,
        if refresh_hovered {
            pal.elevated_hover
        } else {
            pal.elevated
        },
    );
    p.stroke_rounded_rect(refresh_btn, 6.5, p.one_px(), pal.border);
    p.draw_text(
        "刷新",
        refresh_btn,
        TextStyle::SmallMedium,
        pal.ink_secondary,
        TextAlign::Center,
        true,
    );
    hit_map.push(refresh_btn, HitTarget::TrayRefresh);

    let quit_btn = foot_in.grid_cell(3, 8., 0., foot_in.h, 2);
    let quit_hovered = state.hovered == Some(HitTarget::TrayQuit);
    p.fill_rounded_rect(
        quit_btn,
        6.5,
        if quit_hovered {
            pal.crimson_soft
        } else {
            pal.elevated
        },
    );
    p.stroke_rounded_rect(
        quit_btn,
        6.5,
        p.one_px(),
        if quit_hovered {
            pal.crimson_ring
        } else {
            pal.border
        },
    );
    p.draw_text(
        "退出",
        quit_btn,
        TextStyle::SmallMedium,
        if quit_hovered {
            pal.crimson
        } else {
            pal.ink_primary
        },
        TextAlign::Center,
        true,
    );
    hit_map.push(quit_btn, HitTarget::TrayQuit);
}

unsafe extern "system" fn popover_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<PopoverInner>;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let cell = unsafe { &*ptr };

    match msg {
        WM_ERASEBKGND => LRESULT(1),
        windows::Win32::UI::WindowsAndMessaging::WM_TIMER if wparam.0 == crate::motion::TIMER => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                render_popover(hwnd, &mut inner);
            }
            LRESULT(0)
        }
        WM_PAINT => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                render_popover(hwnd, &mut inner);
            }
            let _ = unsafe { windows::Win32::Graphics::Gdi::ValidateRect(Some(hwnd), None) };
            LRESULT(0)
        }
        WM_CLOSE => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                #[cfg(feature = "panels-preview")]
                panels::cancel_press(hwnd, &mut inner);
                inner.visible = false;
                inner.state.hovered = None;
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                inner.surface = None;
                inner.graphics.trim();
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
                #[cfg(feature = "panels-preview")]
                panels::cancel_press(hwnd, &mut inner);
                inner.visible = false;
                inner.state.hovered = None;
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                inner.surface = None;
                inner.graphics.trim();
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            #[cfg(feature = "panels-preview")]
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                panels::cancel_press(hwnd, &mut inner);
                if matches!(vk, 0x09 | 0x0d | 0x20..=0x28) {
                    if !matches!(vk, 0x0d | 0x20) || lparam.0 & (1 << 30) == 0 {
                        panels::key(hwnd, &mut inner, vk);
                    }
                    return LRESULT(0);
                }
            }
            let ctrl_down = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
            if ctrl_down && vk == crate::settings::VK_OEM_COMMA_CODE as u16 {
                let host = if let Ok(mut inner) = cell.try_borrow_mut() {
                    inner.visible = false;
                    inner.state.hovered = None;
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    }
                    inner.surface = None;
                    inner.graphics.trim();
                    Some(inner.host_hwnd)
                } else {
                    None
                };
                if let Some(h) = host {
                    unsafe {
                        let _ = PostMessageW(
                            Some(h),
                            WM_APP_POPOVER_ACTION,
                            WPARAM(PopoverCommand::OpenSettings as usize),
                            LPARAM(0),
                        );
                    }
                }
                return LRESULT(0);
            }
            if vk == VK_ESCAPE.0
                && let Ok(mut inner) = cell.try_borrow_mut()
            {
                inner.visible = false;
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                inner.surface = None;
                inner.graphics.trim();
            }
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_MOUSEWHEEL => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && let Some(surface) = inner.surface.as_ref()
            {
                let limit = (compute_popover_height(&inner.state, inner.quick)
                    - surface.bounds_dip().h)
                    .max(0.);
                let next = (inner.scroll - ((wparam.0 >> 16) as i16 as f32) * 0.4).clamp(0., limit);
                if next != inner.scroll {
                    #[cfg(feature = "panels-preview")]
                    panels::cancel_press(hwnd, &mut inner);
                    inner.scroll = next;
                    inner.state.hovered = None;
                    render_popover(hwnd, &mut inner)
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x_px = (lparam.0 & 0xFFFF) as i16 as f32;
            let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            if let Ok(mut inner) = cell.try_borrow_mut() {
                let scale = DpiScale::from_dpi(inner.dpi);
                let target = inner
                    .hit_map
                    .hit_test(scale.to_dip(x_px), scale.to_dip(y_px));
                if target != inner.state.hovered {
                    inner.state.hovered = target;
                    render_popover(hwnd, &mut inner);
                }
            }
            LRESULT(0)
        }
        #[cfg(feature = "panels-preview")]
        windows::Win32::UI::WindowsAndMessaging::WM_CAPTURECHANGED
        | windows::Win32::UI::WindowsAndMessaging::WM_CANCELMODE => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                panels::cancel_press(hwnd, &mut inner);
            }
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_LBUTTONDOWN => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                #[cfg(feature = "panels-preview")]
                if inner.visible {
                    let scale = DpiScale::from_dpi(inner.dpi);
                    inner.pressed = inner.hit_map.hit_test(
                        scale.to_dip(lparam.0 as i16 as f32),
                        scale.to_dip((lparam.0 >> 16) as i16 as f32),
                    );
                    inner.state.hovered = inner.pressed;
                    if inner.pressed.is_some() {
                        unsafe {
                            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(hwnd);
                        }
                    }
                }
                render_popover(hwnd, &mut inner);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x_px = (lparam.0 & 0xFFFF) as i16 as f32;
            let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            #[cfg(feature = "panels-preview")]
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                let scale = DpiScale::from_dpi(inner.dpi);
                let pressed = inner.pressed;
                panels::cancel_press(hwnd, &mut inner);
                let target = inner
                    .hit_map
                    .hit_test(scale.to_dip(x_px), scale.to_dip(y_px));
                if let Some(target) = target.filter(|_| target == pressed) {
                    panels::activate(hwnd, &mut inner, target);
                }
            }
            #[cfg(not(feature = "panels-preview"))]
            let action = if let Ok(mut inner) = cell.try_borrow_mut() {
                let scale = DpiScale::from_dpi(inner.dpi);
                let hit = inner
                    .hit_map
                    .hit_test(scale.to_dip(x_px), scale.to_dip(y_px));
                let host = inner.host_hwnd;
                match hit {
                    Some(HitTarget::TrayRefresh) => Some((host, PopoverCommand::Refresh as usize)),
                    Some(other) => {
                        inner.visible = false;
                        inner.state.hovered = None;
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_HIDE);
                        }
                        let cmd = match other {
                            HitTarget::TraySummonHud => PopoverCommand::SummonHud as usize,
                            HitTarget::TrayMru2 => PopoverCommand::Mru2 as usize,
                            HitTarget::TraySelectScreen => PopoverCommand::SelectScreen as usize,
                            HitTarget::TrayArrangeScreen => PopoverCommand::ArrangeScreen as usize,
                            HitTarget::TrayUndoLatest => PopoverCommand::UndoLatest as usize,
                            HitTarget::TrayOpenSettings => PopoverCommand::OpenSettings as usize,
                            HitTarget::TrayQuit => PopoverCommand::Quit as usize,
                            HitTarget::TrayRestoreSnapshot(idx) => {
                                PopoverCommand::RestoreSnapshotBase as usize + idx
                            }
                            _ => 0,
                        };
                        (cmd != 0).then_some((host, cmd))
                    }
                    None => None,
                }
            } else {
                None
            };
            #[cfg(not(feature = "panels-preview"))]
            if let Some((host, cmd)) = action {
                unsafe {
                    let _ = PostMessageW(Some(host), WM_APP_POPOVER_ACTION, WPARAM(cmd), LPARAM(0));
                }
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                #[cfg(feature = "panels-preview")]
                panels::cancel_press(hwnd, &mut inner);
                inner.visible = false;
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn rect_center(r: RECT) -> POINT {
    POINT {
        x: (r.left + r.right) / 2,
        y: (r.top + r.bottom) / 2,
    }
}

#[cfg(all(test, feature = "panels-preview"))]
mod panel_surfaces;
