use super::*;
use crate::panels::corner;

pub(in crate::live_group_chrome) fn render_strips(inner: &mut ChromeInner) {
    let Some(group) = &inner.group else {
        return;
    };
    let pal = Palette::for_mode(inner.theme);
    let active = inner.gutters.iter().any(|g| g.dragging);
    let scale = DpiScale::from_dpi(inner.dpi);
    let frame = group.bounding_box;
    for strip in &mut inner.strips {
        let Some(surface) = &mut strip.surface else {
            continue;
        };
        let rect = strip.rect;
        let _ = surface.render(&inner.graphics, |p| {
            let b = p.bounds_dip;
            let stroke = if active { 2. } else { p.one_px() };
            let ink = if active {
                pal.accent
            } else {
                pal.accent.with_alpha(0.48)
            };
            match strip.side {
                StripSide::Top | StripSide::Bottom => {
                    let outline = DipRect::new(
                        0.,
                        scale.to_dip((frame.y - rect.y) as f32),
                        b.w,
                        scale.to_dip(frame.height as f32),
                    );
                    p.stroke_rounded_rect(
                        outline.inset_all(stroke * 0.5),
                        corner::TILE,
                        stroke,
                        ink,
                    );
                }
                StripSide::Left | StripSide::Right => {
                    let x = if strip.side == StripSide::Left {
                        stroke * 0.5
                    } else {
                        b.w - stroke * 0.5
                    };
                    p.draw_line(x, 0., x, b.h, stroke, ink);
                }
            }
        });
    }
}

pub(in crate::live_group_chrome) fn render_gutters(inner: &mut ChromeInner) {
    let Some(group) = &inner.group else {
        return;
    };
    let pal = Palette::for_mode(inner.theme);
    for gutter in inner.gutters.iter_mut().take(group.seams.len()) {
        let Some(surface) = &mut gutter.surface else {
            continue;
        };
        let active = gutter.dragging || gutter.hovered || inner.sync_pulse;
        let _ = surface.render(&inner.graphics, |p| {
            let b = p.bounds_dip;
            let cx = b.w * 0.5;
            let cy = b.h * 0.5;
            let stroke = if active { 2. } else { p.one_px() };
            let color = if active {
                pal.accent
            } else {
                pal.accent.with_alpha(0.45)
            };
            p.draw_line_round(cx, 10., cx, b.h - 10., stroke, color);
            let w = b.w.min(10.);
            let handle = DipRect::new(cx - w * 0.5, cy - 20., w, 40.);
            let (fill, ink) = if active {
                (pal.accent, pal.hud_bg_solid)
            } else {
                (pal.hud_bg_solid, pal.ink_secondary)
            };
            p.fill_rounded_rect(handle, w * 0.5, fill);
            p.stroke_rounded_rect(
                handle.inset_all(p.one_px() * 0.5),
                w * 0.5,
                p.one_px(),
                color,
            );
            for y in [cy - 5., cy, cy + 5.] {
                p.fill_capsule(DipRect::new(cx - 1., y - 1., 2., 2.), ink);
            }
        });
    }
}

pub(in crate::live_group_chrome) fn render_badge(inner: &mut ChromeInner) {
    let Some(surface) = &mut inner.badge_surface else {
        return;
    };
    let pal = Palette::for_mode(inner.theme);
    let _ = surface.render(&inner.graphics, |p| {
        let b = p.bounds_dip;
        let mut label = b;
        if let Some(tag) = &inner.badge_detent {
            let width = p.measure_text_width(tag, TextStyle::Caption, 140.).ceil() + 18.;
            if b.w >= width + 126. {
                let (main, marker) = b.split_right(width, 6.);
                label = main;
                p.fill_rounded_rect(main, corner::TILE, pal.hud_bg_solid);
                p.fill_rounded_rect(marker, corner::TILE, pal.hud_bg_solid);
                p.panel_joint(main, marker, Relation::Tight, pal.hud_bg_solid);
                p.fill_rounded_rect(marker.inset_all(4.), corner::CONTROL, pal.accent_soft);
                p.draw_text(
                    tag,
                    marker,
                    TextStyle::Caption,
                    pal.accent,
                    TextAlign::Center,
                    true,
                );
            }
        }
        if label == b {
            p.fill_rounded_rect(label, corner::TILE, pal.hud_bg_solid);
        }
        p.draw_text_tabular(
            &inner.badge_text,
            label,
            TextStyle::SmallMedium,
            pal.ink_primary,
            TextAlign::Center,
            true,
        );
    });
}
