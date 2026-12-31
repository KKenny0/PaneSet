pub(super) mod guide;
use super::*;
use crate::panels::{
    color,
    paneset_tokens::{dark, light, paper, radius},
};

pub(super) fn draw(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    frame: &DragOverlayFrame,
    shortcuts: TemplateShortcuts,
    replacement: Option<&ReplacementPreview>,
) {
    let scale = DpiScale::from_dpi(frame.dpi);
    let local = |r: Rect| {
        DipRect::new(
            scale.to_dip((r.x - frame.work_area.x) as f32),
            scale.to_dip((r.y - frame.work_area.y) as f32),
            scale.to_dip(r.width as f32),
            scale.to_dip(r.height as f32),
        )
    };
    let dock = if frame.view.toolbar.slots.is_empty() {
        DipRect::default()
    } else {
        local(frame.view.toolbar.bounds)
    };
    let zones = replacement.map_or(&frame.view.zones, |r| &r.members);
    for (index, &zone) in zones.iter().enumerate() {
        let rect = local(zone).inset_all(dim::DRAG_ZONE_INSET);
        if rect.is_empty() {
            continue;
        }
        let label = label_area(rect, dock, DipRect::default());
        if let Some(choice) = replacement {
            if index == choice.index {
                replace(p, pal, frame, rect, label, dock);
            } else if let Some(area) = label.filter(|r| r.w >= 82. && r.h >= 26.) {
                let note = DipRect::new(
                    area.x + (area.w - 80.) * 0.5,
                    area.y + (area.h - 26.) * 0.5,
                    80.,
                    26.,
                );
                p.fill_rounded_rect(note, radius::RADIUS_CONTROL as f32, pal.hud_bg_solid);
                p.draw_text(
                    &format!("{}  保留", index + 1),
                    note,
                    TextStyle::SmallMedium,
                    pal.ink_primary,
                    TextAlign::Center,
                    true,
                );
            }
            continue;
        }
        let hit = frame.hit_zone == Some(index);
        let corner = radius::RADIUS_CONTROL as f32;
        if hit {
            p.fill_rounded_rect(rect, corner, pal.accent.with_alpha(0.14));
            p.stroke_rounded_rect(rect, corner, 2., pal.accent);
        } else {
            p.fill_rounded_rect(rect, corner, pal.hud_bg_solid.with_alpha(0.32));
            p.stroke_rounded_rect(rect, corner, p.one_px(), pal.hud_bg_solid.with_alpha(0.88));
        }
        let Some(area) = label else { continue };
        let title = drag_zone_label(frame.active_template, index);
        let style = if hit {
            TextStyle::BodySemiBold
        } else {
            TextStyle::SmallMedium
        };
        let details = hit && area.h >= dim::DRAG_LABEL_HEIGHT && area.w >= 126.;
        let desired = if details {
            156.
        } else {
            p.ctx
                .measure_text_width(title, style, dim::DRAG_LABEL_WIDTH)
                .ceil()
                + 24.
        };
        let w = area.w.min(desired);
        let title = if w < desired && !details {
            title.split_once(" · ").map_or(title, |(name, _)| name)
        } else {
            title
        };
        let h = if details { area.h } else { area.h.min(30.) };
        let note = DipRect::new(
            area.x + (area.w - w) * 0.5,
            area.y + (area.h - h) * 0.5,
            w,
            h,
        );
        p.fill_rounded_rect(note, radius::RADIUS_TILE as f32, pal.hud_bg_solid);
        let caption = if details {
            let (top, sub) = note.inset(8., 6.).split_top(22., 0.);
            p.draw_text_tabular(
                &format!("{} × {} px", zone.width, zone.height),
                sub,
                TextStyle::MonoSmall,
                pal.accent,
                TextAlign::Center,
                true,
            );
            top
        } else {
            note
        };
        p.draw_text(
            title,
            caption,
            style,
            pal.ink_primary,
            TextAlign::Center,
            true,
        );
    }
    if !dock.is_empty() {
        guide::toolbar(p, pal, dock, frame, shortcuts, replacement.is_some());
        for slot in &frame.view.toolbar.slots {
            let r = local(slot.rect);
            let selected = replacement.is_none() && slot.template == frame.active_template;
            let ink = if selected {
                pal.ink_inverse
            } else {
                pal.ink_secondary
            };
            if selected {
                p.fill_rounded_rect(r, radius::RADIUS_TILE as f32, pal.primary);
            }
            let glyph_width = (r.w - 2. * dim::DRAG_ICON_INSET).clamp(18., 40.);
            let glyph = DipRect::new(
                r.x + (r.w - glyph_width) * 0.5,
                r.y + dim::DRAG_ICON_TOP,
                glyph_width,
                dim::DRAG_ICON_HEIGHT,
            );
            p.draw_drag_template_glyph(glyph, slot.template, ink);
            let label = ZoneTemplateCatalog::label(slot.template);
            let text = if shortcuts == TemplateShortcuts::DigitsAndWheel {
                format!("{}  {label}", ZoneTemplateCatalog::number(slot.template))
            } else {
                label.to_owned()
            };
            let caption = DipRect::new(
                r.x + 2.,
                r.y + dim::DRAG_CAPTION_TOP,
                r.w - 4.,
                dim::DRAG_CAPTION_HEIGHT,
            );
            p.draw_text(
                &text,
                caption,
                TextStyle::Caption,
                ink,
                TextAlign::Center,
                true,
            );
        }
    }
}

fn replace(
    p: &FramePainter<'_>,
    pal: &Palette,
    frame: &DragOverlayFrame,
    rect: DipRect,
    label: Option<DipRect>,
    dock: DipRect,
) {
    let fill = color(pal.mode, light::TARGET, dark::TARGET, paper::TARGET);
    p.fill_rounded_rect(rect, radius::RADIUS_PANEL as f32, fill);
    p.stroke_rounded_rect(rect, radius::RADIUS_PANEL as f32, 2., pal.accent);
    let Some(area) = label else {
        return;
    };
    let name = DipRect::new(
        rect.x + 12.,
        area.y,
        (rect.w - 24.).max(0.),
        area.h.min(26.),
    );
    if name.y - rect.y >= 32. {
        let icon = DipRect::new(rect.x + (rect.w - 22.) * 0.5, name.y - 28., 22., 22.);
        if icon.intersect(dock).is_none() {
            p.draw_icon_swap(icon, pal.ink_primary);
        }
    }
    p.draw_text(
        &format!("换入 {}", frame.source_title),
        name,
        TextStyle::BodySemiBold,
        pal.ink_primary,
        TextAlign::Center,
        true,
    );
    if area.h >= 48. {
        p.draw_text(
            "松开鼠标确认",
            area.split_bottom(22., 0.).1,
            TextStyle::Small,
            pal.ink_secondary,
            TextAlign::Center,
            true,
        );
    }
}
