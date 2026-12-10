use std::cell::RefCell;
use std::rc::Rc;

use paneset_core::drag::{DragZoneView, ZoneTemplateCatalog};
use paneset_protocol::{Rect, ZoneTemplate};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea;
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
    GetWindowLongPtrW, HWND_TOPMOST, RegisterClassW, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_CLOSE, WM_PAINT, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::w;

use crate::d2d::{DCompSurface, FramePainter, GraphicsContext, TextAlign, TextStyle};
use crate::layout_box::{DipRect, DpiScale, drag_zone_label};
use crate::theme::{Palette, Rgba, ThemeMode};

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

struct OverlayInner {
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
        self.inner.borrow().visible
    }

    pub fn set_theme(&self, theme: ThemeMode) {
        let mut inner = self.inner.borrow_mut();
        inner.theme = theme;
        if inner.visible {
            render_overlay(&mut inner);
        }
    }

    pub fn show_or_update(&self, frame: DragOverlayFrame) {
        let mut inner = self.inner.borrow_mut();
        if inner.visible && inner.frame.as_ref() == Some(&frame) {
            return;
        }
        let work = frame.work_area;
        let dpi = frame.dpi.max(unsafe { GetDpiForWindow(self.hwnd) }).max(96);
        let needs_move = !inner.visible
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
        render_overlay(&mut inner);

        if needs_move {
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    work.x,
                    work.y,
                    work.width.max(1),
                    work.height.max(1),
                    SWP_SHOWWINDOW | SWP_NOACTIVATE,
                );
            }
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
    if !inner.visible && inner.surface.is_none() {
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

fn render_overlay(inner: &mut OverlayInner) {
    let Some(frame) = inner.frame.as_ref() else {
        return;
    };
    let Some(surface) = inner.surface.as_mut() else {
        return;
    };
    let palette = Palette::for_mode(inner.theme);
    let graphics = Rc::clone(&inner.graphics);
    let _ = surface.render(&graphics, |p| {
        paint_blueprint(p, &palette, frame);
    });
}

fn paint_blueprint(p: &mut FramePainter<'_>, pal: &Palette, frame: &DragOverlayFrame) {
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
        ThemeMode::Light => Rgba::from_hex(0x14181D, 0.28),
    };
    let active_fill = match pal.mode {
        ThemeMode::Dark => pal.jade.with_alpha(0.22),
        ThemeMode::Light => pal.jade.with_alpha(0.18),
    };

    for (idx, &zone) in frame.view.zones.iter().enumerate() {
        let rect = to_local_dip(zone).inset(4.0, 4.0);
        let is_hit = frame.hit_zone == Some(idx);
        if is_hit {
            p.fill_rounded_rect(rect, 9.0, active_fill);
            p.stroke_rounded_rect(rect, 9.0, (p.one_px() * 1.5).max(1.5), pal.jade);
            paint_reticle_corners(p, rect.inset(8.0, 8.0), pal.jade);

            let label = drag_zone_label(frame.active_template, idx);
            let dims = format!("{} × {} px", zone.width, zone.height);
            let pill_w = 196.0;
            let pill_h = 54.0;
            let pill = DipRect::new(
                rect.x + (rect.w - pill_w) * 0.5,
                rect.y + (rect.h - pill_h) * 0.5,
                pill_w,
                pill_h,
            );
            p.fill_rounded_rect(pill, 8.0, pal.hud_bg_solid.with_alpha(0.92));
            p.stroke_rounded_rect(pill, 8.0, p.one_px(), pal.jade_ring);
            p.draw_text(
                label,
                DipRect::new(pill.x + 8.0, pill.y + 8.0, pill.w - 16.0, 20.0),
                TextStyle::BodySemiBold,
                pal.ink_primary,
                TextAlign::Center,
                true,
            );
            p.draw_text_tabular(
                &dims,
                DipRect::new(pill.x + 8.0, pill.y + 28.0, pill.w - 16.0, 18.0),
                TextStyle::MonoSmall,
                pal.jade,
                TextAlign::Center,
                true,
            );
        } else {
            p.fill_rounded_rect(rect, 9.0, idle_fill);
            p.stroke_rounded_rect_dashed(rect, 9.0, p.one_px(), idle_border);
            let label = drag_zone_label(frame.active_template, idx);
            p.draw_text(
                label,
                rect,
                TextStyle::SmallMedium,
                pal.ink_secondary,
                TextAlign::Center,
                true,
            );
        }
    }

    if !frame.view.slots.is_empty() {
        let first = to_local_dip(frame.view.slots[0].rect);
        let last = to_local_dip(frame.view.slots[frame.view.slots.len() - 1].rect);
        let dock = DipRect::new(
            first.x - 10.0,
            first.y - 8.0,
            (last.right() - first.x) + 20.0,
            first.h + 16.0,
        );
        p.fill_rounded_rect(dock, 10.0, pal.hud_bg_solid.with_alpha(0.94));
        p.stroke_rounded_rect(dock, 10.0, p.one_px(), pal.border_strong);

        for slot in &frame.view.slots {
            let r = to_local_dip(slot.rect);
            let active = slot.template == frame.active_template;
            p.fill_rounded_rect(r, 6.0, if active { pal.jade_soft } else { pal.elevated });
            p.stroke_rounded_rect(
                r,
                6.0,
                if active { 1.5 } else { p.one_px() },
                if active { pal.jade } else { pal.border },
            );
            let glyph = DipRect::new(r.x + 12.0, r.y + 7.0, r.w - 24.0, 22.0);
            p.draw_drag_template_glyph(
                glyph,
                slot.template,
                if active { pal.jade } else { pal.ink_secondary },
            );
            p.draw_text(
                ZoneTemplateCatalog::label(slot.template),
                DipRect::new(r.x + 3.0, r.y + 31.0, r.w - 6.0, 16.0),
                TextStyle::Caption,
                if active { pal.jade } else { pal.ink_tertiary },
                TextAlign::Center,
                true,
            );
        }
    }

    let hint_text = if frame.source_title.is_empty() {
        format!(
            "松开鼠标投放至高亮分区 · 划过顶部切换模板 · 松开 {} 取消",
            frame.modifier_label
        )
    } else {
        format!(
            "正在投放「{}」· 松开鼠标落位 · 松开 {} 取消",
            frame.source_title, frame.modifier_label
        )
    };
    let pill_w = (p.measure_text_width(&hint_text, TextStyle::SmallMedium, 640.0) + 32.0)
        .clamp(280.0, (p.bounds_dip.w - 40.0).max(280.0));
    let hint_pill = DipRect::new(
        (p.bounds_dip.w - pill_w) * 0.5,
        p.bounds_dip.h - 48.0,
        pill_w,
        32.0,
    );
    p.fill_rounded_rect(hint_pill, 16.0, pal.hud_bg_solid.with_alpha(0.94));
    p.stroke_rounded_rect(hint_pill, 16.0, p.one_px(), pal.border_strong);
    p.draw_text(
        &hint_text,
        hint_pill.inset(14.0, 0.0),
        TextStyle::SmallMedium,
        pal.ink_primary,
        TextAlign::Center,
        true,
    );
}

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
        WM_PAINT => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                render_overlay(&mut inner);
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

    use crate::layout_box::compute_drag_thumb_slots;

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
        let slots = compute_drag_thumb_slots(work, DpiScale::from_dpi(96));
        overlay.show_or_update(DragOverlayFrame {
            work_area: work,
            dpi: 96,
            view: DragZoneView {
                work_area: work,
                zones: z,
                slots,
            },
            active_template: ZoneTemplate::MainAndSide,
            hit_zone: Some(0),
            source_title: "Contract.pdf".into(),
            modifier_label: "Shift".into(),
        });
        assert!(overlay.is_visible());
        assert!(unsafe { IsWindow(Some(overlay.hwnd())).as_bool() });
        overlay.hide();
        assert!(!overlay.is_visible());
    }
}
