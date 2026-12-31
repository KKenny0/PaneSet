use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use paneset_protocol::Rect;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
    GetWindowLongPtrW, HCURSOR, HWND_TOPMOST, IDC_ARROW, KillTimer, LoadCursorW, PostMessageW,
    RegisterClassW, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetTimer, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, WM_CLOSE, WM_ERASEBKGND, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT,
    WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

use crate::d2d::{
    DCompSurface, FramePainter, GraphicsContext, TextAlign, TextStyle, apply_window_backdrop,
    resolve_backdrop,
};
use crate::layout_box::{DipRect, DpiScale};
use crate::state::{HitMap, HitTarget};
use crate::theme::{BackdropKind, Palette, ThemeMode};

pub const UNDO_TOAST_CLASS: windows::core::PCWSTR = w!("PaneSetUndoToastWindow");
pub const WM_APP_TOAST_UNDO: u32 = 0x8000 + 0x46;

#[cfg(feature = "panels-preview")]
mod panels;
#[cfg(feature = "panels-preview")]
use panels::paint_toast;
#[cfg(not(feature = "panels-preview"))]
const TOAST_W_DIP: f32 = 448.0;
#[cfg(not(feature = "panels-preview"))]
const TOAST_H_DIP: f32 = 52.0;
#[cfg(not(feature = "panels-preview"))]
const TOAST_RADIUS_DIP: f32 = 14.0;
const TOAST_TIMER_ID: usize = 71;
const TOAST_DURATION: Duration = Duration::from_secs(5);

struct ToastInner {
    host_hwnd: HWND,
    graphics: Rc<GraphicsContext>,
    surface: Option<DCompSurface>,
    theme: ThemeMode,
    backdrop: BackdropKind,
    message: String,
    #[cfg(feature = "panels-preview")]
    severity: crate::state::NoticeSeverity,
    undo_label: String,
    started_at: Option<Instant>,
    hovered: Option<HitTarget>,
    hit_map: HitMap,
    dpi: u32,
    visible: bool,
}

/// Non-blocking 5-second glass Undo Toast (`WS_EX_NOACTIVATE`) shown after drag placement.
pub struct UndoToast {
    hwnd: HWND,
    inner: Box<RefCell<ToastInner>>,
}

impl UndoToast {
    pub fn create(
        host_hwnd: HWND,
        graphics: Rc<GraphicsContext>,
        theme: ThemeMode,
    ) -> windows::core::Result<Self> {
        let hinstance = unsafe { GetModuleHandleW(None)? };
        let cursor = unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or(HCURSOR::default()) };
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(toast_wnd_proc),
            hInstance: hinstance.into(),
            hCursor: cursor,
            lpszClassName: UNDO_TOAST_CLASS,
            ..Default::default()
        };
        unsafe {
            let _ = RegisterClassW(&wc);
        }

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                UNDO_TOAST_CLASS,
                w!("PaneSet Undo Toast"),
                WS_POPUP,
                0,
                0,
                424,
                46,
                Some(host_hwnd),
                None,
                Some(hinstance.into()),
                None,
            )?
        };

        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let backdrop = apply_window_backdrop(hwnd, theme, resolve_backdrop());

        let inner = Box::new(RefCell::new(ToastInner {
            host_hwnd,
            graphics,
            surface: None,
            theme,
            backdrop,
            message: String::new(),
            #[cfg(feature = "panels-preview")]
            severity: crate::state::NoticeSeverity::Info,
            undo_label: "Ctrl+Alt+Z".into(),
            started_at: None,
            hovered: None,
            hit_map: HitMap::default(),
            dpi,
            visible: false,
        }));
        let ptr = (&*inner as *const RefCell<ToastInner>) as isize;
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
            render_toast(&mut inner);
        }
    }

    pub fn show(&self, work_area: Rect, dpi: u32, message: String, undo_label: String) {
        #[cfg(feature = "panels-preview")]
        self.present(
            work_area,
            dpi,
            message,
            undo_label,
            crate::state::NoticeSeverity::Info,
        );
        #[cfg(not(feature = "panels-preview"))]
        self.present(work_area, dpi, message, undo_label);
    }

    #[cfg(feature = "panels-preview")]
    pub fn show_notice(
        &self,
        area: Rect,
        dpi: u32,
        notice: &crate::state::HudNotice,
        undo_label: String,
    ) {
        self.present(area, dpi, notice.text.clone(), undo_label, notice.severity);
    }

    fn present(
        &self,
        work_area: Rect,
        dpi: u32,
        message: String,
        undo_label: String,
        #[cfg(feature = "panels-preview")] severity: crate::state::NoticeSeverity,
    ) {
        let resolved_dpi = dpi.max(96);
        let scale = DpiScale::from_dpi(resolved_dpi);
        #[cfg(feature = "panels-preview")]
        let (width_px, height_px) = panels::size(
            &self.inner.borrow().graphics,
            work_area,
            scale,
            &message,
            &undo_label,
        );
        #[cfg(not(feature = "panels-preview"))]
        let msg_w = {
            let inner = self.inner.borrow();
            let mw = inner
                .graphics
                .measure_text_width(&message, TextStyle::SmallMedium, 460.0)
                .ceil();
            let undo_text = format!("撤销  {undo_label}");
            #[cfg(feature = "paper-ui")]
            let uw = crate::d2d::typography::toast_width(&inner.graphics, &undo_text);
            #[cfg(not(feature = "paper-ui"))]
            let uw = (inner
                .graphics
                .measure_text_width(&undo_text, TextStyle::Caption, 160.0)
                .ceil()
                + 20.0)
                .clamp(78.0, 158.0);
            (mw + uw + 104.0).clamp(TOAST_W_DIP, 560.0)
        };
        #[cfg(not(feature = "panels-preview"))]
        let width_px = scale.to_px_i32(msg_w).min(work_area.width - 24);
        #[cfg(not(feature = "panels-preview"))]
        let height_px = scale.to_px_i32(TOAST_H_DIP);
        let x = work_area.x + (work_area.width - width_px) / 2;
        let y = work_area.y + work_area.height - height_px - scale.to_px_i32(18.0);

        {
            let mut inner = self.inner.borrow_mut();
            inner.dpi = resolved_dpi;
            inner.message = message;
            #[cfg(feature = "panels-preview")]
            {
                inner.severity = severity;
            }
            inner.undo_label = undo_label;
            inner.started_at = Some(Instant::now());
            inner.hovered = None;
            let w = width_px.max(1) as u32;
            let h = height_px.max(1) as u32;
            match &mut inner.surface {
                Some(surface) => {
                    if surface.resize(w, h, resolved_dpi).is_err() {
                        inner.surface =
                            DCompSurface::new(&inner.graphics, self.hwnd, w, h, resolved_dpi).ok();
                    }
                }
                None => {
                    inner.surface =
                        DCompSurface::new(&inner.graphics, self.hwnd, w, h, resolved_dpi).ok();
                }
            }
            render_toast(&mut inner);
            inner.visible = true;
        }

        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                width_px.max(1),
                height_px.max(1),
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
            let _ = SetTimer(Some(self.hwnd), TOAST_TIMER_ID, 16, None);
        }
    }

    pub fn hide(&self) {
        let mut inner = self.inner.borrow_mut();
        hide_toast_inner(self.hwnd, &mut inner);
    }
}

impl Drop for UndoToast {
    fn drop(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TOAST_TIMER_ID);
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn hide_toast_inner(hwnd: HWND, inner: &mut ToastInner) {
    if !inner.visible && inner.surface.is_none() {
        return;
    }
    inner.visible = false;
    inner.started_at = None;
    inner.hovered = None;
    inner.hit_map.clear();
    unsafe {
        let _ = KillTimer(Some(hwnd), TOAST_TIMER_ID);
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
    inner.surface = None;
    inner.graphics.trim();
}

struct ToastView<'a> {
    #[cfg(feature = "panels-preview")]
    severity: crate::state::NoticeSeverity,
    message: &'a str,
    undo_label: &'a str,
    remaining_frac: f32,
    hovered: Option<HitTarget>,
}

fn render_toast(inner: &mut ToastInner) {
    let Some(surface) = inner.surface.as_mut() else {
        return;
    };
    let palette = Palette::for_mode(inner.theme)
        .with_transparency(inner.graphics.transparency.get(), inner.backdrop);
    let backdrop = inner.backdrop;
    let graphics = Rc::clone(&inner.graphics);
    let progress = inner.started_at.map_or(0.0, |t| {
        let frac = t.elapsed().as_secs_f32() / TOAST_DURATION.as_secs_f32();
        (1.0 - frac).clamp(0.0, 1.0)
    });
    let view = ToastView {
        #[cfg(feature = "panels-preview")]
        severity: inner.severity,
        message: inner.message.as_str(),
        undo_label: inner.undo_label.as_str(),
        remaining_frac: progress,
        hovered: inner.hovered,
    };
    let hit_map = &mut inner.hit_map;
    hit_map.clear();

    let _ = surface.render_panel(&graphics, |p| {
        paint_toast(p, &palette, backdrop, &view, hit_map);
        hit_map.feedback(p, view.hovered, &palette);
    });
}

#[cfg(not(feature = "panels-preview"))]
fn paint_toast(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    backdrop: BackdropKind,
    view: &ToastView<'_>,
    hit_map: &mut HitMap,
) {
    let message = view.message;
    let undo_label = view.undo_label;
    let remaining_frac = view.remaining_frac;
    let hovered = view.hovered;
    let remaining = TOAST_DURATION.as_secs_f32() * remaining_frac;
    let elapsed = TOAST_DURATION.as_secs_f32() - remaining;
    let animate = p.motion.enabled();
    if animate && remaining < 0.165 {
        p.opacity = crate::motion::ease(remaining / 0.165);
    }
    p.draw_window_shell(pal, backdrop, TOAST_RADIUS_DIP);
    let row = p.bounds_dip.inset(14.0, 9.0);

    let dot = DipRect::new(row.x + 2., row.y + (row.h - 18.) / 2., 18., 18.);
    let (cx, cy) = (dot.x + 9., dot.y + 9.);
    p.stroke_circle(cx, cy, 8., 1.5, pal.accent);
    let progress = if animate {
        crate::motion::ease((elapsed / 0.165).clamp(0., 1.))
    } else {
        1.
    };
    let first = (progress / 0.35).min(1.);
    p.draw_line(
        cx - 4.,
        cy,
        cx - 4. + 3. * first,
        cy + 3. * first,
        1.6,
        pal.accent,
    );
    if progress > 0.35 {
        let second = (progress - 0.35) / 0.65;
        p.draw_line(
            cx - 1.,
            cy + 3.,
            cx - 1. + 5. * second,
            cy + 3. - 6. * second,
            1.6,
            pal.accent,
        );
    }
    let close_btn = DipRect::new(row.right() - 24.0, row.y + 1.0, 24.0, row.h - 2.0);
    if hovered == Some(HitTarget::ToastDismiss) {
        p.fill_rounded_rect(close_btn, (row.h - 2.0) * 0.5, pal.elevated_hover);
    }
    p.draw_icon_close(
        close_btn.inset_all(7.0),
        if hovered == Some(HitTarget::ToastDismiss) {
            pal.ink_primary
        } else {
            pal.ink_tertiary
        },
    );
    hit_map.push(close_btn, HitTarget::ToastDismiss);

    let undo_text = format!("撤销  {undo_label}");
    #[cfg(feature = "paper-ui")]
    let undo_w = crate::d2d::typography::toast_width(p.ctx, &undo_text);
    #[cfg(not(feature = "paper-ui"))]
    let undo_w =
        (p.measure_text_width(&undo_text, TextStyle::Caption, 156.0) + 20.0).clamp(78.0, 158.0);
    let undo_btn = DipRect::new(close_btn.x - undo_w - 6.0, row.y + 1.0, undo_w, row.h - 2.0);
    let undo_hover = hovered == Some(HitTarget::ToastUndo);
    p.fill_rounded_rect(
        undo_btn,
        (row.h - 2.0) * 0.5,
        if undo_hover {
            pal.accent_soft
        } else {
            pal.accent_softer
        },
    );
    p.stroke_rounded_rect(undo_btn, (row.h - 2.0) * 0.5, p.one_px(), pal.accent_ring);
    p.draw_text(
        &undo_text,
        undo_btn,
        if cfg!(feature = "paper-ui") {
            TextStyle::Mono
        } else {
            TextStyle::Caption
        },
        pal.accent,
        TextAlign::Center,
        true,
    );
    hit_map.push(undo_btn, HitTarget::ToastUndo);

    let msg_x = dot.right() + 9.0;
    let msg_w = (undo_btn.x - msg_x - 10.0).max(40.0);
    p.draw_text(
        message,
        DipRect::new(msg_x, row.y, msg_w, row.h),
        TextStyle::SmallMedium,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );

    if !p.motion.enabled() {
        return;
    }
    let bar_w = (p.bounds_dip.w - 56.0) * remaining_frac;
    if bar_w > 1.0 {
        p.fill_rounded_rect(
            DipRect::new(28.0, p.bounds_dip.h - 4.0, bar_w, 2.0),
            1.0,
            pal.accent.with_alpha(0.72),
        );
    }
}

unsafe extern "system" fn toast_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<ToastInner>;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let cell = unsafe { &*ptr };

    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                render_toast(&mut inner);
            }
            let _ = unsafe { ValidateRect(Some(hwnd), None) };
            LRESULT(0)
        }
        WM_CLOSE => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                hide_toast_inner(hwnd, &mut inner);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if (wparam.0 == TOAST_TIMER_ID || wparam.0 == crate::motion::TIMER)
                && let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                if inner
                    .started_at
                    .is_some_and(|t| t.elapsed() >= TOAST_DURATION)
                {
                    hide_toast_inner(hwnd, &mut inner);
                } else {
                    if wparam.0 == TOAST_TIMER_ID
                        && let Some(start) = inner.started_at
                    {
                        let elapsed = start.elapsed().as_millis();
                        let remaining = TOAST_DURATION.as_millis().saturating_sub(elapsed);
                        let interval = if elapsed < 165 || remaining < 225 {
                            16
                        } else {
                            60
                        };
                        unsafe {
                            let _ = SetTimer(Some(hwnd), TOAST_TIMER_ID, interval, None);
                        }
                    }
                    render_toast(&mut inner);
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
                if hit != inner.hovered {
                    inner.hovered = hit;
                    render_toast(&mut inner);
                }
            }
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_LBUTTONDOWN => {
            if let Ok(mut inner) = cell.try_borrow_mut() {
                render_toast(&mut inner);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x_px = (lparam.0 & 0xFFFF) as i16 as f32;
            let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let mut send_undo_host: Option<HWND> = None;
            if let Ok(mut inner) = cell.try_borrow_mut()
                && inner.visible
            {
                let scale = DpiScale::from_dpi(inner.dpi);
                let hit = inner
                    .hit_map
                    .hit_test(scale.to_dip(x_px), scale.to_dip(y_px));
                match hit {
                    Some(HitTarget::ToastUndo) => {
                        send_undo_host = Some(inner.host_hwnd);
                        hide_toast_inner(hwnd, &mut inner);
                    }
                    Some(HitTarget::ToastDismiss) => {
                        hide_toast_inner(hwnd, &mut inner);
                    }
                    _ => {}
                }
            }
            if let Some(host) = send_undo_host {
                unsafe {
                    let _ = PostMessageW(Some(host), WM_APP_TOAST_UNDO, WPARAM(0), LPARAM(0));
                }
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{GWL_EXSTYLE, GetWindowLongPtrW, IsWindow};

    #[test]
    fn undo_toast_is_non_activating_and_renders_cleanly() {
        let graphics = Rc::new(GraphicsContext::new().expect("d2d ctx"));
        let toast = UndoToast::create(HWND::default(), graphics, ThemeMode::Dark).expect("toast");
        let ex_style = unsafe { GetWindowLongPtrW(toast.hwnd(), GWL_EXSTYLE) } as u32;
        assert_ne!(ex_style & WS_EX_NOACTIVATE.0, 0);

        toast.show(
            Rect::new(0, 40, 1280, 720),
            96,
            "已投放「Spec.md」至 主工作区 · 2/3".into(),
            "Ctrl+Shift+Z".into(),
        );
        assert!(toast.is_visible());
        assert!(unsafe { IsWindow(Some(toast.hwnd())).as_bool() });
        toast.hide();
        assert!(!toast.is_visible());
    }
}

#[cfg(all(test, feature = "panels-preview"))]
mod panel_surfaces;
