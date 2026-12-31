#[cfg(any(not(feature = "paper-ui"), feature = "panels-preview"))]
use crate::d2d::{TextAlign, TextStyle};
#[cfg(not(feature = "paper-ui"))]
use crate::theme::Rgba;
use crate::{
    d2d::{DCompSurface, GraphicsContext},
    layout_box::{DipRect, DpiScale, PxRect},
};
use windows::{
    Win32::{
        Foundation::*, Graphics::Gdi::ClientToScreen, System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
    core::{Result, w},
};

#[derive(Clone, Copy, PartialEq)]
pub enum Label {
    Order(Option<usize>),
    Key(u8, usize),
}

#[derive(Clone, Copy, PartialEq)]
pub struct Badge {
    pub id: u64,
    pub rect: DipRect,
    pub label: Label,
    pub alpha: f32,
    pub mode: crate::theme::ThemeMode,
}

#[cfg(feature = "panels-preview")]
pub(crate) fn order(
    p: &crate::d2d::FramePainter<'_>,
    r: DipRect,
    n: usize,
    pal: &crate::theme::Palette,
) {
    p.fill_rounded_rect(r, r.h * 0.5, pal.accent);
    p.draw_text_tabular(
        &n.to_string(),
        r,
        TextStyle::SmallMedium,
        pal.hud_bg_solid,
        TextAlign::Center,
        true,
    );
}

pub struct BadgeLayer {
    owner: HWND,
    hwnd: HWND,
    surface: Option<DCompSurface>,
    area: Option<PxRect>,
    last: Vec<Badge>,
    shown: bool,
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        _ => unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
}
impl BadgeLayer {
    pub fn new(owner: HWND) -> Result<Self> {
        unsafe {
            let instance = GetModuleHandleW(None)?;
            let class = w!("PaneSetSelectionNumbers");
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance.into(),
                lpszClassName: class,
                ..Default::default()
            });
            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP,
                class,
                None,
                WS_POPUP,
                0,
                0,
                1,
                1,
                Some(owner),
                None,
                Some(instance.into()),
                None,
            )?;
            Ok(Self {
                owner,
                hwnd,
                surface: None,
                area: None,
                last: vec![],
                shown: false,
            })
        }
    }
    pub fn reposition(&mut self) {
        let Some(area) = self.area else { return };
        if self.last.is_empty() || !unsafe { IsWindowVisible(self.owner) }.as_bool() {
            return;
        }
        let mut origin = POINT {
            x: area.left,
            y: area.top,
        };
        unsafe {
            if ClientToScreen(self.owner, &mut origin).as_bool() {
                self.shown = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    origin.x,
                    origin.y,
                    area.width(),
                    area.height(),
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                )
                .is_ok();
            }
        }
    }
    fn hide(&mut self) {
        if self.shown {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.shown = false;
        }
        self.last.clear();
    }
    pub fn clear(&mut self) {
        self.hide();
        self.surface = None;
        self.area = None;
    }
    pub fn candidate_for_key(&self, key: u8) -> Option<usize> {
        self.last.iter().find_map(|b| match b.label {
            Label::Key(k, index) if self.shown && k == key => Some(index),
            _ => None,
        })
    }

    pub fn update(
        &mut self,
        ctx: &GraphicsContext,
        dpi: u32,
        viewport: DipRect,
        mut badges: Vec<Badge>,
    ) -> Result<()> {
        if badges.is_empty() {
            self.hide();
            return Ok(());
        }
        for b in &mut badges {
            if b.label == Label::Order(None)
                && let Some(old) = self
                    .last
                    .iter()
                    .find(|old| old.id == b.id && matches!(old.label, Label::Order(_)))
            {
                b.label = old.label;
            }
        }

        let scale = DpiScale::from_dpi(dpi);
        let area = viewport.to_px(scale);
        let moved = self.area != Some(area);
        if !moved && self.shown && self.last == badges {
            return Ok(());
        }
        let (w, h) = (area.width() as u32, area.height() as u32);
        if self.surface.is_none() {
            self.surface = Some(DCompSurface::new(ctx, self.hwnd, w, h, dpi)?);
        }
        let surface = self.surface.as_mut().unwrap();
        surface.resize(w, h, dpi)?;
        surface.render(ctx, |p| {
            for b in &badges {
                let mut r = b.rect;
                r.x -= scale.to_dip(area.left as f32);
                r.y -= scale.to_dip(area.top as f32);
                p.opacity = b.alpha;
                let number = match b.label {
                    Label::Key(key, _) => {
                        let pal = crate::theme::Palette::for_mode(b.mode);
                        #[cfg(not(feature = "panels-preview"))]
                        let pal = {
                            let mut pal = pal;
                            pal.kbd_bg = pal.hud_bg_solid;
                            pal
                        };
                        #[cfg(feature = "panels-preview")]
                        p.fill_rounded_rect(DipRect { y: r.y + 1., ..r }, 5., pal.shell_shadow);
                        let label = char::from(key).to_string();
                        #[cfg(feature = "paper-ui")]
                        crate::paper::keycap(p, r, &label, &pal);
                        #[cfg(not(feature = "paper-ui"))]
                        {
                            p.fill_rounded_rect(
                                r,
                                crate::layout_box::controls::RADIUS_KEY,
                                pal.kbd_bg,
                            );
                            p.stroke_rounded_rect(
                                r,
                                crate::layout_box::controls::RADIUS_KEY,
                                p.one_px(),
                                pal.kbd_border,
                            );
                            p.draw_text(
                                &label,
                                r,
                                TextStyle::Mono,
                                pal.kbd_ink,
                                TextAlign::Center,
                                true,
                            );
                        }
                        continue;
                    }
                    Label::Order(n) => n,
                };
                #[cfg(feature = "panels-preview")]
                if let Some(n) = number {
                    order(p, r, n, &crate::theme::Palette::for_mode(b.mode));
                }
                #[cfg(all(feature = "paper-ui", not(feature = "panels-preview")))]
                if let Some(n) = number {
                    crate::paper::badge(p, r, n, b.mode);
                }
                #[cfg(not(feature = "paper-ui"))]
                {
                    let mut shadow = r.inset_all(-3.);
                    shadow.y += 1.;
                    p.fill_rounded_rect(shadow, shadow.h / 2., Rgba::from_hex(0x24184b, 0.22));
                    p.fill_rounded_rect(
                        r.inset_all(-2.),
                        r.h / 2. + 2.,
                        Rgba::from_hex(0xffffff, 0.94),
                    );
                    p.fill_rounded_rect(r, r.h / 2., Rgba::from_hex(0x6262e7, 1.));
                    if let Some(n) = number {
                        p.draw_text_tabular(
                            &n.to_string(),
                            r,
                            TextStyle::Badge,
                            Rgba::from_hex(0xffffff, 1.),
                            TextAlign::Center,
                            true,
                        );
                    }
                }
            }
        })?;
        self.last = badges;
        self.area = Some(area);
        if moved || !self.shown {
            self.reposition();
        }
        Ok(())
    }
}
impl Drop for BadgeLayer {
    fn drop(&mut self) {
        self.clear();
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
