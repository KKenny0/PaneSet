use super::*;
use crate::panels::corner;
use crate::theme::Rgba;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

pub(crate) fn monitor_dpi(area: Rect, hwnd: HWND) -> u32 {
    let monitor = unsafe {
        MonitorFromPoint(
            POINT {
                x: area.x + area.width / 2,
                y: area.y + area.height / 2,
            },
            MONITOR_DEFAULTTONEAREST,
        )
    };
    let (mut x, mut y) = (0, 0);
    if unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) }.is_ok() && x > 0 {
        x
    } else {
        unsafe { GetDpiForWindow(hwnd) }.max(96)
    }
}

pub(crate) fn brand(p: &mut FramePainter<'_>, pal: &Palette, r: DipRect) {
    p.draw_paneset_mark(r.x, r.y + (r.h - 24.) / 2., 24., pal.accent);
    let name = r.split_left(30., 0.).1;
    p.draw_text(
        "PaneSet",
        name,
        TextStyle::Brand,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    let badge = DipRect::new(
        name.x
            + p.measure_text_width("PaneSet", TextStyle::Brand, 200.)
                .ceil()
            + 9.,
        r.y + (r.h - 24.) / 2.,
        54.,
        24.,
    );
    p.fill_rounded_rect(badge, corner::KEY, pal.accent_soft);
    p.draw_text(
        "预览版",
        badge,
        TextStyle::Caption,
        pal.accent_strong,
        TextAlign::Center,
        true,
    );
}

pub(crate) fn workspace(p: &FramePainter<'_>, pal: &Palette, fill: Rgba) {
    let edge = p.one_px();
    let body = p.bounds_dip.inset_all(edge / 2.);
    p.fill_rounded_rect(body, corner::WIDE, fill);
    p.stroke_rounded_rect(body, corner::WIDE, edge, pal.border);
}

pub(crate) fn scroll_thumb(
    p: &FramePainter<'_>,
    pal: &Palette,
    viewport: DipRect,
    scroll: f32,
    limit: f32,
) {
    if limit <= 0. {
        return;
    }
    let h = (viewport.h * viewport.h / (viewport.h + limit))
        .max(20.)
        .min(viewport.h);
    p.fill_capsule(
        DipRect::new(
            viewport.right() + 4.,
            viewport.y + (viewport.h - h) * scroll / limit,
            3.,
            h,
        ),
        pal.scrollbar_thumb,
    );
}

pub(crate) fn lines<'a>(
    ctx: &GraphicsContext,
    mut text: &'a str,
    style: TextStyle,
    width: f32,
) -> Vec<&'a str> {
    let mut result = Vec::new();
    while !text.is_empty() {
        if ctx.measure_text_width(text, style, 16384.) <= width {
            result.push(text);
            break;
        }
        let mut offsets = text
            .char_indices()
            .map(|(offset, _)| offset)
            .collect::<Vec<_>>();
        offsets.push(text.len());
        let n = offsets
            .partition_point(|&end| ctx.measure_text_width(&text[..end], style, 16384.) <= width);
        let end = offsets[n.saturating_sub(1).max(1)];
        result.push(text[..end].trim_end());
        text = text[end..].trim_start();
    }
    result
}

pub(crate) struct Keycaps<'a> {
    keys: Vec<(&'a str, f32)>,
    pub width: f32,
}

impl<'a> Keycaps<'a> {
    pub fn new(ctx: &GraphicsContext, label: &'a str) -> Self {
        let keys: Vec<_> = label
            .split('+')
            .filter(|s| !s.is_empty())
            .map(|s| {
                let w = (ctx
                    .measure_text_width(s, TextStyle::SmallMedium, 512.)
                    .ceil()
                    + 12.)
                    .max(22.);
                (s, w)
            })
            .collect();
        let width = keys.iter().map(|(_, w)| w + 4.).sum::<f32>() - 4.;
        Self {
            keys,
            width: width.max(0.),
        }
    }

    pub fn draw(&self, p: &FramePainter<'_>, pal: &Palette, r: DipRect, ink: Rgba) {
        let gap = if self.width > r.w { 2. } else { 4. };
        let cut = ((self.width - r.w).max(0.)
            - (4. - gap) * self.keys.len().saturating_sub(1) as f32)
            .max(0.)
            / self.keys.len().max(1) as f32;
        let mut right = r.right();
        for &(key, w) in self.keys.iter().rev() {
            let w = w - cut;
            let cap = DipRect::new(right - w, r.y + (r.h - 23.) / 2., w, 23.);
            p.fill_rounded_rect(cap, corner::KEY, pal.kbd_bg);
            p.stroke_rounded_rect(cap, corner::KEY, p.one_px(), pal.kbd_border);
            p.draw_text(
                key,
                cap,
                TextStyle::SmallMedium,
                ink,
                TextAlign::Center,
                true,
            );
            right = cap.x - gap;
        }
    }
}
