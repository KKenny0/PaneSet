use std::cell::RefCell;
use std::rc::Rc;

use paneset_core::drag::{DragZoneView, ZoneTemplateCatalog};
use paneset_protocol::{Rect, ZoneTemplate};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea;
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
    GetWindowLongPtrW, HWND_TOPMOST, IsWindowVisible, RegisterClassW, SW_HIDE, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_CLOSE, WM_ERASEBKGND, WM_PAINT,
    WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::w;

use crate::d2d::{DCompSurface, FramePainter, GraphicsContext, TextAlign, TextStyle};
use crate::layout_box::{DipRect, DpiScale, controls as dim, drag_zone_label};
#[cfg(not(feature = "panels-preview"))]
use crate::theme::Rgba;
use crate::theme::{Palette, ThemeMode};

pub const DRAG_OVERLAY_CLASS: windows::core::PCWSTR = w!("PaneSetDragOverlayWindow");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DragOverlayFrame {
    pub work_area: Rect,
    pub dpi: u32,
    pub view: DragZoneView,
    pub active_template: ZoneTemplate,
    pub hit_zone: Option<usize>,
    pub source_title: String,
    pub modifier_label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TemplateShortcuts {
    #[default]
    Hover,
    Wheel,
    DigitsAndWheel,
}

#[cfg(feature = "panels-preview")]
mod panels;

#[cfg(feature = "panels-preview")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReplacementPreview {
    pub members: Vec<Rect>,
    pub index: usize,
}

struct OverlayInner {
    #[cfg(feature = "panels-preview")]
    replacement: Option<ReplacementPreview>,
    shortcuts: TemplateShortcuts,
    graphics: Rc<GraphicsContext>,
    surface: Option<DCompSurface>,
    theme: ThemeMode,
    frame: Option<DragOverlayFrame>,
    visible: bool,
}

/// Click-through, non-activating Direct2D/DirectComposition Surface 2B blueprint overlay.
pub struct DragOverlay {
    hwnd: HWND,
    inner: Box<RefCell<OverlayInner>>,
}

impl DragOverlay {
    pub fn create(
        host_hwnd: HWND,
        graphics: Rc<GraphicsContext>,
        theme: ThemeMode,
    ) -> windows::core::Result<Self> {
        let hinstance = unsafe { GetModuleHandleW(None)? };
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(overlay_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: DRAG_OVERLAY_CLASS,
            ..Default::default()
        };
        unsafe {
            let _ = RegisterClassW(&wc);
        }

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                DRAG_OVERLAY_CLASS,
                w!("PaneSet Drag Blueprint"),
                WS_POPUP,
                0,
                0,
                100,
                100,
                Some(host_hwnd),
                None,
                Some(hinstance.into()),
                None,
            )?
        };

        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        unsafe {
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        }

        let inner = Box::new(RefCell::new(OverlayInner {
            graphics,
            surface: None,
            shortcuts: TemplateShortcuts::Hover,
            #[cfg(feature = "panels-preview")]
            replacement: None,
            theme,
            frame: None,
            visible: false,
        }));
        let ptr = (&*inner as *const RefCell<OverlayInner>) as isize;
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr);
        }
        Ok(Self { hwnd, inner })
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn is_visible(&self) -> bool {
        self.inner.borrow().visible && unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    pub fn set_theme(&self, theme: ThemeMode) {
        let mut inner = self.inner.borrow_mut();
        inner.theme = theme;
        if inner.visible && !render_overlay(&mut inner) {
            hide_overlay_inner(self.hwnd, &mut inner);
        }
    }

    pub fn show_or_update(&self, frame: DragOverlayFrame) {
        self.show_with_shortcuts(frame, TemplateShortcuts::Hover);
    }

    pub(crate) fn show_with_shortcuts(
        &self,
        frame: DragOverlayFrame,
        shortcuts: TemplateShortcuts,
    ) {
        self.show_drag(
            frame,
            shortcuts,
            #[cfg(feature = "panels-preview")]
            None,
        );
    }

    pub(crate) fn show_drag(
        &self,
        frame: DragOverlayFrame,
        shortcuts: TemplateShortcuts,
        #[cfg(feature = "panels-preview")] replacement: Option<ReplacementPreview>,
    ) {
        let visible = self.is_visible();
        let mut inner = self.inner.borrow_mut();
        #[cfg(feature = "panels-preview")]
        let same_target = inner.replacement == replacement;
        #[cfg(not(feature = "panels-preview"))]
        let same_target = true;
        if visible
            && same_target
            && inner.shortcuts == shortcuts
            && inner.frame.as_ref() == Some(&frame)
        {
            return;
        }
        let work = frame.work_area;
        let dpi = frame.dpi.max(96);
        inner.shortcuts = shortcuts;
        #[cfg(feature = "panels-preview")]
        {
            inner.replacement = replacement;
        }
        let needs_move = !visible
            || inner
                .frame
                .as_ref()
                .is_none_or(|prev| prev.work_area != work);

        let mut next_frame = frame;
        next_frame.dpi = dpi;
        inner.frame = Some(next_frame);

        let w = work.width.max(1) as u32;
        let h = work.height.max(1) as u32;
        match &mut inner.surface {
            Some(surface) => {
                if surface.resize(w, h, dpi).is_err() {
                    inner.surface = DCompSurface::new(&inner.graphics, self.hwnd, w, h, dpi).ok();
                }
            }
            None => {
                inner.surface = DCompSurface::new(&inner.graphics, self.hwnd, w, h, dpi).ok();
            }
        }
        if !render_overlay(&mut inner) {
            hide_overlay_inner(self.hwnd, &mut inner);
            return;
        }

        if needs_move
            && unsafe {
                SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    work.x,
                    work.y,
                    work.width.max(1),
                    work.height.max(1),
                    SWP_SHOWWINDOW | SWP_NOACTIVATE,
                )
                .is_err()
            }
        {
            hide_overlay_inner(self.hwnd, &mut inner);
            return;
        }
        inner.visible = true;
    }

    pub fn hide(&self) {
        let mut inner = self.inner.borrow_mut();
        hide_overlay_inner(self.hwnd, &mut inner);
    }
}

impl Drop for DragOverlay {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn hide_overlay_inner(hwnd: HWND, inner: &mut OverlayInner) {
    if !inner.visible && inner.frame.is_none() && inner.surface.is_none() {
        return;
    }
    inner.visible = false;
    inner.frame = None;
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
    inner.surface = None;
    inner.graphics.trim();
}

fn render_overlay(inner: &mut OverlayInner) -> bool {
    let (Some(frame), Some(surface)) = (&inner.frame, &mut inner.surface) else {
        return false;
    };
    let palette = Palette::for_mode(inner.theme);
    surface
        .render(&inner.graphics, |p| {
            #[cfg(feature = "panels-preview")]
            panels::draw(
                p,
                &palette,
                frame,
                inner.shortcuts,
                inner.replacement.as_ref(),
            );
            #[cfg(not(feature = "panels-preview"))]
            paint_blueprint(p, &palette, frame, inner.shortcuts);
        })
        .is_ok()
}

#[cfg(not(feature = "panels-preview"))]
fn fit_hint(ctx: &GraphicsContext, bounds: DipRect, text: String) -> Option<(String, DipRect)> {
    let width = ctx.measure_text_width(&text, TextStyle::SmallMedium, dim::SIZE_960);
    let w = width.ceil() + 2. * (dim::DRAG_HINT_INSET + dim::SPACE_2);
    if width <= 0. || w + 2. * dim::SPACE_20 > bounds.w {
        return None;
    }
    let pill = DipRect::new(
        (bounds.w - w) * 0.5,
        bounds.h - (dim::DRAG_HINT_HEIGHT + dim::SPACE_16),
        w,
        dim::DRAG_HINT_HEIGHT,
    );
    Some((text, pill))
}

#[cfg(not(feature = "panels-preview"))]
fn drag_hint(
    ctx: &GraphicsContext,
    bounds: DipRect,
    shortcuts: TemplateShortcuts,
    modifier: &str,
    hit: bool,
) -> Option<(String, DipRect)> {
    let (switch, compact) = match shortcuts {
        TemplateShortcuts::DigitsAndWheel => ("按 1–6、用滚轮或划过模板切换", "1–6 或滚轮切换"),
        TemplateShortcuts::Wheel => ("滚轮或划过模板切换", "滚轮切换模板"),
        TemplateShortcuts::Hover => ("划过模板切换", "划过模板切换"),
    };
    let action = if hit {
        "松开鼠标投放"
    } else {
        "移入分区后松开鼠标"
    };
    let fit = |text| fit_hint(ctx, bounds, text);
    fit(format!(
        "{switch} · {action} · 松开 {modifier} 继续移动 · Esc 或右键取消"
    ))
    .or_else(|| {
        fit(format!(
            "{compact} · {action} · 松开 {modifier} 继续移动 · Esc 取消"
        ))
    })
    .or_else(|| fit(format!("{compact} · {action} · Esc 取消")))
    .or_else(|| fit(format!("{action} · Esc 取消")))
    .or_else(|| fit("Esc 取消".into()))
}

fn label_area(zone: DipRect, dock: DipRect, hint: DipRect) -> Option<DipRect> {
    let mut top = zone.y;
    let mut bottom = zone.bottom();
    if zone.intersect(dock).is_some() {
        let gap = if cfg!(feature = "panels-preview")
            && bottom - dock.bottom() < dim::DRAG_LABEL_TITLE_HEIGHT + dim::SPACE_8
        {
            dim::SPACE_2
        } else {
            dim::SPACE_8
        };
        top = top.max(dock.bottom() + gap);
    }
    if zone.intersect(hint).is_some() {
        bottom = bottom.min(hint.y - dim::SPACE_8);
    }
    let available = bottom - top;
    if available < dim::DRAG_LABEL_TITLE_HEIGHT || zone.w <= 2. * dim::SPACE_4 {
        return None;
    }
    let w = (zone.w - 2. * dim::SPACE_4).min(dim::DRAG_LABEL_WIDTH);
    let h = available.min(dim::DRAG_LABEL_HEIGHT);
    let y = (zone.y + (zone.h - h) * 0.5).clamp(top, (bottom - h).max(top));
    Some(DipRect::new(zone.x + (zone.w - w) * 0.5, y, w, h))
}

#[cfg(not(feature = "panels-preview"))]
fn paint_blueprint(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    frame: &DragOverlayFrame,
    shortcuts: TemplateShortcuts,
) {
    let scale = DpiScale::from_dpi(frame.dpi);
    let origin_x = frame.work_area.x;
    let origin_y = frame.work_area.y;

    let to_local_dip = |r: Rect| -> DipRect {
        DipRect::new(
            scale.to_dip((r.x - origin_x) as f32),
            scale.to_dip((r.y - origin_y) as f32),
            scale.to_dip(r.width as f32),
            scale.to_dip(r.height as f32),
        )
    };

    let idle_fill = match pal.mode {
        ThemeMode::Dark => Rgba::from_hex(0x0E1217, 0.34),
        ThemeMode::Light => Rgba::from_hex(0xF5F6F3, 0.38),
    };
    let idle_border = match pal.mode {
        ThemeMode::Dark => Rgba::from_hex(0xF2F4F7, 0.28),
        ThemeMode::Light => Rgba::from_hex(0x1C1C25, 0.28),
    };
    let active_fill = match pal.mode {
        ThemeMode::Dark => pal.accent.with_alpha(0.22),
        ThemeMode::Light => pal.accent.with_alpha(0.18),
    };

    let dock = if frame.view.toolbar.slots.is_empty() {
        DipRect::default()
    } else {
        to_local_dip(frame.view.toolbar.bounds)
    };
    let hint = drag_hint(
        p.ctx,
        p.bounds_dip,
        shortcuts,
        &frame.modifier_label,
        frame.hit_zone.is_some(),
    )
    .filter(|(_, rect)| rect.y >= dock.bottom() + dim::SPACE_8);
    let hint_rect = hint.as_ref().map(|(_, rect)| *rect).unwrap_or_default();

    for (idx, &zone) in frame.view.zones.iter().enumerate() {
        let rect = to_local_dip(zone).inset_all(dim::DRAG_ZONE_INSET);
        let is_hit = frame.hit_zone == Some(idx);
        if is_hit {
            p.fill_rounded_rect(rect, dim::RADIUS_DRAG_ZONE, active_fill);
            p.stroke_rounded_rect(
                rect,
                dim::RADIUS_DRAG_ZONE,
                (p.one_px() * 1.5).max(1.5),
                pal.accent,
            );
            paint_reticle_corners(p, rect.inset(8.0, 8.0), pal.accent);
        } else {
            p.fill_rounded_rect(rect, dim::RADIUS_DRAG_ZONE, idle_fill);
            p.stroke_rounded_rect_dashed(rect, dim::RADIUS_DRAG_ZONE, p.one_px(), idle_border);
        }

        let Some(pill) = label_area(rect, dock, hint_rect) else {
            continue;
        };
        let label = drag_zone_label(frame.active_template, idx);
        if is_hit && pill.h >= dim::DRAG_LABEL_HEIGHT {
            let dims = format!("{} × {} px", zone.width, zone.height);
            p.fill_rounded_rect(
                pill,
                dim::RADIUS_DRAG_LABEL,
                pal.hud_bg_solid.with_alpha(0.92),
            );
            p.stroke_rounded_rect(pill, dim::RADIUS_DRAG_LABEL, p.one_px(), pal.accent_ring);
            let (title, details) = pill
                .inset_all(dim::DRAG_LABEL_INSET)
                .split_top(dim::DRAG_LABEL_TITLE_HEIGHT, 0.);
            p.draw_text(
                label,
                title,
                TextStyle::BodySemiBold,
                pal.ink_primary,
                TextAlign::Center,
                true,
            );
            p.draw_text_tabular(
                &dims,
                details,
                TextStyle::MonoSmall,
                pal.accent,
                TextAlign::Center,
                true,
            );
        } else {
            p.draw_text(
                label,
                pill,
                TextStyle::SmallMedium,
                if is_hit {
                    pal.ink_primary
                } else {
                    pal.ink_secondary
                },
                TextAlign::Center,
                true,
            );
        }
    }

    if !dock.is_empty() {
        p.fill_rounded_rect(
            dock,
            dim::RADIUS_DRAG_DOCK,
            pal.hud_bg_solid.with_alpha(0.94),
        );
        p.stroke_rounded_rect(dock, dim::RADIUS_DRAG_DOCK, p.one_px(), pal.border_strong);

        for slot in &frame.view.toolbar.slots {
            let r = to_local_dip(slot.rect);
            let active = slot.template == frame.active_template;
            p.fill_rounded_rect(
                r,
                dim::RADIUS_DRAG_TEMPLATE,
                if active {
                    pal.accent_soft
                } else {
                    pal.elevated
                },
            );
            p.stroke_rounded_rect(
                r,
                dim::RADIUS_DRAG_TEMPLATE,
                if active { 1.5 } else { p.one_px() },
                if active { pal.accent } else { pal.border },
            );
            let glyph = DipRect::new(
                r.x + dim::DRAG_ICON_INSET,
                r.y + dim::DRAG_ICON_TOP,
                r.w - 2. * dim::DRAG_ICON_INSET,
                dim::DRAG_ICON_HEIGHT,
            );
            p.draw_drag_template_glyph(
                glyph,
                slot.template,
                if active {
                    pal.accent
                } else {
                    pal.ink_secondary
                },
            );
            let label = ZoneTemplateCatalog::label(slot.template);
            let caption = if shortcuts == TemplateShortcuts::DigitsAndWheel {
                format!("{}  {label}", ZoneTemplateCatalog::number(slot.template))
            } else {
                label.to_owned()
            };
            p.draw_text(
                &caption,
                DipRect::new(
                    r.x + dim::DRAG_CAPTION_INSET,
                    r.y + dim::DRAG_CAPTION_TOP,
                    r.w - 2. * dim::DRAG_CAPTION_INSET,
                    dim::DRAG_CAPTION_HEIGHT,
                ),
                TextStyle::Caption,
                if active { pal.accent } else { pal.ink_tertiary },
                TextAlign::Center,
                true,
            );
        }
    }

    let Some((hint_text, hint_pill)) = hint else {
        return;
    };
    p.fill_rounded_rect(
        hint_pill,
        dim::RADIUS_DRAG_DOCK,
        pal.hud_bg_solid.with_alpha(0.94),
    );
    p.stroke_rounded_rect(
        hint_pill,
        dim::RADIUS_DRAG_DOCK,
        p.one_px(),
        pal.border_strong,
    );
    p.draw_text(
        &hint_text,
        hint_pill.inset(dim::DRAG_HINT_INSET, 0.0),
        TextStyle::SmallMedium,
        pal.ink_primary,
        TextAlign::Center,
        true,
    );
}

#[cfg(not(feature = "panels-preview"))]
fn paint_reticle_corners(p: &mut FramePainter<'_>, r: DipRect, color: Rgba) {
    let arm = 12.0f32.min(r.w * 0.25).min(r.h * 0.25);
    let sw = (p.one_px() * 2.0).max(2.0);
    p.draw_line(r.x, r.y, r.x + arm, r.y, sw, color);
    p.draw_line(r.x, r.y, r.x, r.y + arm, sw, color);
    p.draw_line(r.right(), r.y, r.right() - arm, r.y, sw, color);
    p.draw_line(r.right(), r.y, r.right(), r.y + arm, sw, color);
    p.draw_line(r.x, r.bottom(), r.x + arm, r.bottom(), sw, color);
    p.draw_line(r.x, r.bottom(), r.x, r.bottom() - arm, sw, color);
    p.draw_line(
        r.right(),
        r.bottom(),
        r.right() - arm,
        r.bottom(),
        sw,
        color,
    );
    p.draw_line(
        r.right(),
        r.bottom(),
        r.right(),
        r.bottom() - arm,
        sw,
        color,
    );
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<OverlayInner>;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let cell = unsafe { &*ptr };

    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
                && !render_overlay(&mut inner)
            {
                hide_overlay_inner(hwnd, &mut inner);
            }
            let _ = unsafe { ValidateRect(Some(hwnd), None) };
            LRESULT(0)
        }
        WM_CLOSE => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                hide_overlay_inner(hwnd, &mut inner);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paneset_core::layout::{DEFAULT_GAP, zones};
    use windows::Win32::UI::WindowsAndMessaging::{GWL_EXSTYLE, GetWindowLongPtrW, IsWindow};

    use crate::layout_box::compute_drag_toolbar;

    #[test]
    fn drag_overlay_is_click_through_non_activating_and_renders_cleanly() {
        let graphics = Rc::new(GraphicsContext::new().expect("d2d ctx"));
        let overlay =
            DragOverlay::create(HWND::default(), graphics, ThemeMode::Dark).expect("overlay");
        let ex_style = unsafe { GetWindowLongPtrW(overlay.hwnd(), GWL_EXSTYLE) } as u32;
        assert_ne!(ex_style & WS_EX_TRANSPARENT.0, 0);
        assert_ne!(ex_style & WS_EX_NOACTIVATE.0, 0);

        let work = Rect::new(0, 40, 1280, 720);
        let z = zones(work, ZoneTemplate::MainAndSide, DEFAULT_GAP).unwrap();
        let toolbar = compute_drag_toolbar(work, DpiScale::from_dpi(96));
        overlay.show_or_update(DragOverlayFrame {
            work_area: work,
            dpi: 96,
            view: DragZoneView {
                work_area: work,
                zones: z,
                toolbar,
            },
            active_template: ZoneTemplate::MainAndSide,
            hit_zone: Some(0),
            source_title: "Contract.pdf".into(),
            modifier_label: "Shift".into(),
        });
        for dpi in [144, 192, 120, 96] {
            let mut frame = overlay.inner.borrow().frame.clone().unwrap();
            frame.dpi = dpi;
            frame.view.toolbar = compute_drag_toolbar(work, DpiScale::from_dpi(dpi));
            overlay.show_or_update(frame);
            let inner = overlay.inner.borrow();
            let bounds = inner.surface.as_ref().unwrap().bounds_dip();
            assert!((bounds.w - DpiScale::from_dpi(dpi).to_dip(work.width as f32)).abs() < 0.01);
        }
        assert!(overlay.is_visible());
        assert!(unsafe { IsWindow(Some(overlay.hwnd())).as_bool() });
        overlay.hide();
        assert!(!overlay.is_visible());
    }

    fn check_label_area(zone: DipRect, dock: DipRect, hint: DipRect, scale: DpiScale) {
        let Some(label) = label_area(zone, dock, hint) else {
            assert!(zone.h < dock.bottom() + dim::DRAG_LABEL_TITLE_HEIGHT);
            return;
        };
        assert!(label.intersect(dock).is_none() && label.intersect(hint).is_none());
        assert!(label.x > zone.x && label.right() < zone.right());
        assert!(label.y >= zone.y && label.bottom() <= zone.bottom() + scale.one_px_dip());
    }

    #[test]
    fn drop_labels_and_cancel_hint_fit_the_visible_work_area() {
        use crate::drag_monitor::DragTemplateInput;
        use crate::settings::DragModifier;

        let ctx = Rc::new(GraphicsContext::new().unwrap());
        let overlay = DragOverlay::create(HWND::default(), ctx.clone(), ThemeMode::Dark).unwrap();
        for (w, h, dpi) in [
            (800, 600, 192),
            (1024, 768, 192),
            (1280, 720, 240),
            (1280, 720, 192),
            (1920, 1080, 144),
        ] {
            let scale = DpiScale::from_dpi(dpi);
            let work = Rect::new(0, 0, w, h);
            let local = |r: Rect| {
                DipRect::new(
                    scale.to_dip(r.x as f32),
                    scale.to_dip(r.y as f32),
                    scale.to_dip(r.width as f32),
                    scale.to_dip(r.height as f32),
                )
            };
            let bounds = local(work);
            let toolbar = compute_drag_toolbar(work, scale);
            let dock = local(toolbar.bounds);
            let labels = ZoneTemplateCatalog::ORDER
                .into_iter()
                .flat_map(|template| zones(work, template, DEFAULT_GAP).unwrap())
                .map(|zone| local(zone).inset_all(dim::DRAG_ZONE_INSET))
                .collect::<Vec<_>>();
            for (modifier, ime) in [
                (DragModifier::CtrlShift, false),
                (DragModifier::CtrlAltShift, false),
                (DragModifier::CtrlAltShiftWin, false),
                (DragModifier::CtrlAltShiftWin, true),
            ] {
                let keys = DragTemplateInput::shortcuts(modifier, ime);
                for hit in [false, true] {
                    #[cfg(not(feature = "panels-preview"))]
                    let hint = {
                        let (text, hint) =
                            drag_hint(&ctx, bounds, keys, modifier.label(), hit).unwrap();
                        let width = ctx.measure_text_width(&text, TextStyle::SmallMedium, bounds.w);
                        assert!(width + 2. * dim::DRAG_HINT_INSET <= hint.w, "{text}");
                        assert!(text.contains("Esc") && text.contains("松开鼠标"), "{text}");
                        assert_eq!(
                            text.contains("1–6"),
                            keys == TemplateShortcuts::DigitsAndWheel
                        );
                        assert_eq!(text.contains("滚轮"), keys != TemplateShortcuts::Hover);
                        assert!(hint.x >= 0. && hint.right() <= bounds.w);
                        assert!(hint.y >= dock.bottom() && hint.bottom() <= bounds.h);

                        hint
                    };
                    #[cfg(feature = "panels-preview")]
                    let hint = {
                        assert!(dock.h > 0. && dock.w > 0. && dock.bottom() < bounds.bottom());
                        let guide = panels::guide::Guide::fit(
                            &ctx,
                            dock.w,
                            modifier.label(),
                            keys,
                            hit,
                            false,
                        );
                        assert!(guide.width > 0. && guide.width + 16. <= dock.w);
                        let probe = paneset_protocol::Point::new(
                            toolbar.bounds.x + toolbar.bounds.width / 2,
                            toolbar.bounds.y + toolbar.bounds.height - 1,
                        );
                        assert!(toolbar.bounds.contains(probe));
                        assert!(toolbar.slots.iter().all(|slot| !slot.rect.contains(probe)));
                        DipRect::default()
                    };

                    let template = ZoneTemplate::MainAndSide;
                    overlay.show_with_shortcuts(
                        DragOverlayFrame {
                            work_area: work,
                            dpi,
                            view: DragZoneView {
                                work_area: work,
                                zones: zones(work, template, DEFAULT_GAP).unwrap(),
                                toolbar: toolbar.clone(),
                            },
                            active_template: template,
                            hit_zone: hit.then_some(1),
                            source_title: "项目资料".into(),
                            modifier_label: modifier.label().into(),
                        },
                        keys,
                    );
                    assert!(overlay.is_visible());
                    for zone in &labels {
                        check_label_area(*zone, dock, hint, scale);
                    }
                }
            }
        }
        overlay.hide();
    }
}
