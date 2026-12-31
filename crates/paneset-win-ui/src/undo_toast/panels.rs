use super::*;
use crate::panels::corner;
use crate::settings_window::controls::{Keycaps, lines};

const ROW: f32 = 54.;
const PAD: f32 = 98.;

fn shortcut<'a>(ctx: &GraphicsContext, label: &'a str) -> Keycaps<'a> {
    Keycaps::new(ctx, if label.contains('+') { label } else { "" })
}

fn action_width(keys: &Keycaps<'_>, width: f32) -> f32 {
    if keys.width > 0. {
        (keys.width + 78.).min((width - 24.).max(66.))
    } else {
        66.
    }
}

pub(super) fn size(
    ctx: &GraphicsContext,
    area: Rect,
    scale: DpiScale,
    message: &str,
    label: &str,
) -> (i32, i32) {
    let caps = shortcut(ctx, label);
    let text = ctx
        .measure_text_width(message, TextStyle::SmallMedium, 4096.)
        .ceil();
    let has_action = !label.is_empty();
    let action = if has_action {
        action_width(&caps, 640.)
    } else {
        0.
    };
    let desired = (PAD + text + action + 4.).clamp(340., 640.);
    let w = scale
        .to_px_i32(desired)
        .min(area.width - scale.to_px_i32(24.))
        .max(1);
    let width = scale.to_dip(w as f32);
    let height = if !has_action && text + PAD > width {
        74.
    } else if text + PAD + action <= width {
        ROW
    } else if text > width - PAD {
        116.
    } else {
        96.
    };
    (w, scale.to_px_i32(height))
}

pub(super) fn paint_toast(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    backdrop: BackdropKind,
    view: &ToastView<'_>,
    hits: &mut HitMap,
) {
    let bounds = p.bounds_dip;
    let stacked = bounds.h > 75.;
    let top = DipRect::new(
        0.,
        0.,
        bounds.w,
        if stacked { bounds.h - 42. } else { bounds.h },
    );
    let remaining = TOAST_DURATION.as_secs_f32() * view.remaining_frac;
    if p.motion.enabled() && remaining < 0.165 {
        p.opacity = crate::motion::ease(remaining / 0.165);
    }
    p.draw_window_shell(pal, backdrop, 12.);
    let cy = top.h / 2.;
    let cx = 24.;
    use crate::state::NoticeSeverity;
    let status_color = match view.severity {
        NoticeSeverity::Info => pal.accent,
        NoticeSeverity::Warning => pal.amber,
        NoticeSeverity::Error => pal.crimson,
    };
    p.stroke_circle(cx, cy, 8., 1.5, status_color);
    if view.severity == NoticeSeverity::Info {
        p.draw_line_round(cx - 4., cy, cx - 1., cy + 3., 1.7, status_color);
        p.draw_line_round(cx - 1., cy + 3., cx + 4., cy - 3., 1.7, status_color);
    } else {
        p.draw_line_round(cx, cy - 4., cx, cy + 0.5, 1.8, status_color);
        p.fill_capsule(DipRect::new(cx - 1., cy + 2.8, 2., 2.), status_color);
    }
    let close = DipRect::new(bounds.w - 42., cy - 17., 34., 34.);
    if view.hovered == Some(HitTarget::ToastDismiss) {
        p.fill_rounded_rect(close, corner::CONTROL, pal.elevated_hover);
    }
    p.draw_icon_close(close.inset_all(11.), pal.ink_secondary);
    hits.push(close, HitTarget::ToastDismiss);

    let mut right = close.x;
    if !view.undo_label.is_empty() {
        let keys = shortcut(p.ctx, view.undo_label);
        let w = action_width(&keys, bounds.w);
        let undo = if stacked {
            DipRect::new(bounds.w - 12. - w, bounds.h - 44., w, 34.)
        } else {
            DipRect::new(close.x - 6. - w, cy - 17., w, 34.)
        };
        let hovered = view.hovered == Some(HitTarget::ToastUndo);
        if hovered {
            p.fill_rounded_rect(undo, corner::CONTROL, pal.accent_soft);
        }
        let ink = if hovered {
            pal.accent_strong
        } else {
            pal.accent
        };
        let compact = keys.width + 76. > w && keys.width > 0.;
        let (label, caps) = if compact {
            undo.inset(4., 0.).split_left(30., 6.)
        } else {
            let (action, caps) = undo.inset(8., 0.).split_left(50., 10.);
            let (icon, label) = action.split_left(18., 4.);
            p.draw_icon_undo(icon, ink);
            (label, caps)
        };
        p.draw_text(
            "撤销",
            label,
            TextStyle::SmallMedium,
            ink,
            TextAlign::Center,
            true,
        );
        if keys.width > 0. {
            keys.draw(p, pal, caps, pal.kbd_ink);
        }
        hits.push(undo, HitTarget::ToastUndo);

        if !stacked {
            right = undo.x;
        }
    }
    let text = DipRect::new(44., 0., (right - 50.).max(1.), top.h);
    let parts = lines(p.ctx, view.message, TextStyle::SmallMedium, text.w);
    let count = parts.len().min(if top.h > 64. { 2 } else { 1 });
    let last = (parts.len() > count).then(|| {
        let tail = if count == 2 {
            view.message[parts[0].len()..].trim_start()
        } else {
            view.message
        };
        crate::d2d::titles::Titles::new(std::iter::once(("", tail))).label(
            p.ctx,
            0,
            tail,
            TextStyle::SmallMedium,
            text.w,
        )
    });
    for (i, line) in parts.iter().take(count).enumerate() {
        let row = DipRect::new(
            text.x,
            cy - 11. * count as f32 + 22. * i as f32,
            text.w,
            22.,
        );
        p.draw_text(
            if i + 1 == count {
                last.as_deref().unwrap_or(line)
            } else {
                line
            },
            row,
            TextStyle::SmallMedium,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );
    }
    if p.motion.enabled() {
        let bar = DipRect::new(
            16.,
            bounds.h - 4.,
            (bounds.w - 32.) * view.remaining_frac,
            2.,
        );
        p.fill_capsule(bar, status_color);
    }
}
