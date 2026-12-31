use super::*;
use crate::panels::{
    color,
    paneset_tokens::{dark, light, radius},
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
    let hint = if replacement.is_some() {
        replacement_hint(p, shortcuts, &frame.modifier_label)
    } else {
        drag_hint(
            p.ctx,
            p.bounds_dip,
            shortcuts,
            &frame.modifier_label,
            frame.hit_zone.is_some(),
        )
    }
    .filter(|(_, rect)| rect.y >= dock.bottom() + dim::SPACE_8);
    let footer = hint.as_ref().map(|(_, r)| *r).unwrap_or_default();
    let zones = replacement.map_or(&frame.view.zones, |r| &r.members);
    for (index, &zone) in zones.iter().enumerate() {
        let rect = local(zone).inset_all(dim::DRAG_ZONE_INSET);
        if rect.is_empty() {
            continue;
        }
        let label = label_area(rect, dock, footer);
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
        let corner = radius::RADIUS_PANEL as f32;
        if hit {
            p.fill_rounded_rect(rect, corner, pal.accent.with_alpha(0.18));
            p.stroke_rounded_rect(rect, corner, 2., pal.accent);
        } else {
            p.fill_rounded_rect(rect, corner, pal.hud_bg_solid.with_alpha(0.32));
            p.stroke_rounded_rect_dashed(
                rect,
                corner,
                p.one_px(),
                pal.ink_secondary.with_alpha(0.60),
            );
        }
        let Some(area) = label else { continue };
        let title = drag_zone_label(frame.active_template, index);
        let details = hit && area.h >= dim::DRAG_LABEL_HEIGHT && area.w >= 126.;
        let w = area.w.min(if details { 156. } else { 84. });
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
            if hit {
                TextStyle::BodySemiBold
            } else {
                TextStyle::SmallMedium
            },
            pal.ink_primary,
            TextAlign::Center,
            true,
        );
    }
    if !dock.is_empty() {
        p.fill_rounded_rect(dock, radius::RADIUS_PANEL as f32, pal.hud_bg_solid);
        p.stroke_rounded_rect(dock, radius::RADIUS_PANEL as f32, p.one_px(), pal.border);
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
            let glyph = DipRect::new(
                r.x + dim::DRAG_ICON_INSET,
                r.y + dim::DRAG_ICON_TOP,
                r.w - 2. * dim::DRAG_ICON_INSET,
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
    if let Some((text, pill)) = hint {
        p.fill_rounded_rect(pill, radius::RADIUS_TRAY as f32, pal.hud_bg_solid);
        p.stroke_rounded_rect(pill, radius::RADIUS_TRAY as f32, p.one_px(), pal.border);
        p.draw_text(
            &text,
            pill.inset(dim::DRAG_HINT_INSET, 0.),
            TextStyle::SmallMedium,
            pal.ink_primary,
            TextAlign::Center,
            true,
        );
    }
}

fn replacement_hint(
    p: &FramePainter<'_>,
    shortcuts: TemplateShortcuts,
    modifier: &str,
) -> Option<(String, DipRect)> {
    let switch = match shortcuts {
        TemplateShortcuts::DigitsAndWheel => "1–6 或滚轮切换为分区投放",
        TemplateShortcuts::Wheel => "滚轮切换为分区投放",
        TemplateShortcuts::Hover => "划过模板切换为分区投放",
    };
    let fit = |s| fit_hint(p.ctx, p.bounds_dip, s);
    fit(format!(
        "原窗口将回到排布前的位置  ·  {switch}  ·  松开 {modifier} 继续移动  ·  Esc 取消"
    ))
    .or_else(|| fit(format!("原窗口归位  ·  {switch}  ·  Esc 取消")))
    .or_else(|| fit("原窗口归位  ·  Esc 取消".into()))
    .or_else(|| fit("Esc 取消".into()))
}

fn replace(
    p: &FramePainter<'_>,
    pal: &Palette,
    frame: &DragOverlayFrame,
    rect: DipRect,
    label: Option<DipRect>,
    dock: DipRect,
) {
    let fill = color(pal.mode, light::TARGET, dark::TARGET);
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
