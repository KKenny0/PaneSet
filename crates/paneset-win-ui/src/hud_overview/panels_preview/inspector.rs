use super::*;
use crate::panels::corner;
use crate::panels::{
    color,
    paneset_tokens::{dark, light},
};
use paneset_core::OverviewPreview;

pub(super) fn paint(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    rail: DipRect,
    state: &mut Surface1State,
    hits: &mut HitMap,
    preview: &OverviewPreview,
    ordered: &[usize],
) {
    let compact = rail.h < 398. || rail.w < 278.;
    let pad = if compact { 8. } else { 14. };
    let inside = rail.inset_all(pad);
    let height = (inside.h * 0.59).min(if compact { 198. } else { 230. });
    let (top, bottom) = inside.split_top(height.floor().min((inside.h - 72.).max(64.)), 8.);
    p.fill_rounded_rect(rail, corner::PANEL, pal.rail_bg);
    p.fill_rounded_rect(top, corner::TRAY, pal.hud_bg_solid);
    p.fill_rounded_rect(bottom, corner::TRAY, pal.hud_bg_solid);
    p.panel_joint(top, bottom, Relation::Child, pal.hud_bg_solid);
    if let Some(choices) = &state.replacement {
        paint_replacement(p, pal, [top, bottom], state, hits, choices);
        return;
    }
    let short = top.h < 140.;
    let content = top.inset(pad, if short { 4. } else { pad });
    let stacked = top.h < 116.;
    let (head, rest) = if top.h < 88. {
        (DipRect::default(), content)
    } else {
        content.split_top(20., if short { 4. } else { 10. })
    };
    let (canvas, layout) = if stacked {
        rest.split_right((rest.w * 0.46).clamp(80., 104.), 6.)
    } else {
        rest.split_bottom(if short { 28. } else { 34. }, if short { 4. } else { 10. })
    };
    p.draw_text(
        "排布预览",
        head,
        TextStyle::SmallMedium,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    let target = display_label(state, state.target_display);
    p.draw_text_tabular(
        &format!("{} · 已选 {} 窗", target, ordered.len()),
        head.split_left(60., 0.).1,
        TextStyle::Small,
        pal.ink_secondary,
        TextAlign::Right,
        true,
    );
    if canvas.h >= 16. {
        miniature(p, pal, canvas, state, preview);
    }
    layouts(p, pal, layout, state, hits, stacked);
    let queue = bottom.inset(pad, if compact { 4. } else { 10. });
    let (toggle, rows) = queue.split_top(28., if compact { 0. } else { 6. });
    let summary = head
        .is_empty()
        .then(|| format!("{} · {} 窗 · 联动", target, ordered.len()));
    controls(
        p,
        pal,
        toggle,
        state,
        hits,
        ordered.len(),
        summary.as_deref(),
    );
    order_list(p, pal, rows, state, hits, ordered);
}

fn layouts(
    p: &FramePainter<'_>,
    pal: &Palette,
    row: DipRect,
    state: &Surface1State,
    hits: &mut HitMap,
    stacked: bool,
) {
    p.fill_rounded_rect(row, corner::CONTROL, pal.rail_bg);
    let options = [
        (ArrangementKind::Automatic, "自动"),
        (ArrangementKind::Columns, "等分"),
        (ArrangementKind::MainAndOthers, "主辅"),
        (ArrangementKind::Grid, "网格"),
    ];
    for (i, (kind, name)) in options.into_iter().enumerate() {
        let btn = if stacked {
            row.grid_cell(2, 0., 0., row.h * 0.5, i)
        } else {
            row.grid_cell(4, 0., 0., row.h, i)
        };
        let ink = segment(p, pal, btn, kind == state.layout_kind);
        let text = if btn.w >= 58. {
            let (icon, text) = centered(btn, 48., btn.h).split_left(15., 4.);
            p.draw_layout_glyph(centered(icon, 15., 13.), kind, ink);
            text
        } else {
            btn
        };
        p.draw_text(
            name,
            text,
            TextStyle::SmallMedium,
            ink,
            TextAlign::Center,
            true,
        );
        hits.push(btn, HitTarget::LayoutKind(kind));
    }
}

fn miniature(
    p: &FramePainter<'_>,
    pal: &Palette,
    canvas: DipRect,
    state: &Surface1State,
    preview: &OverviewPreview,
) {
    let areas = &preview.areas;
    let Some(display) = state.target_display_area().filter(|_| !areas.is_empty()) else {
        p.fill_rounded_rect(canvas, corner::CONTROL, pal.inset);
        let message = if !state.selected().is_empty() {
            &preview.message
        } else if state.focus_zone == FocusZone::Search {
            "↓ 进入列表"
        } else if canvas.w < 152. {
            "请先选窗"
        } else {
            "点选窗口或按左上角字母键"
        };
        p.draw_text(
            message,
            canvas.inset(4., 0.),
            TextStyle::Small,
            pal.ink_secondary,
            TextAlign::Center,
            true,
        );
        return;
    };
    let fill = pal.hud_bg_solid;
    p.panel_scene(canvas, pal.mode);
    let padding = if canvas.h < 64. {
        4.
    } else {
        (canvas.h * 0.125).min(16.)
    };
    let board = canvas.inset_all(padding);
    let windows = areas
        .iter()
        .map(|&area| {
            let raw = project_rect_into(area, display.work_area, board.inset_all(-3.));
            let gap = state.gap_px as f32;
            let dx = (6. - gap * board.w / display.work_area.width as f32).clamp(0., raw.w * 0.45);
            let dy = (6. - gap * board.h / display.work_area.height as f32).clamp(0., raw.h * 0.45);
            raw.inset(dx * 0.5, dy * 0.5)
        })
        .collect::<Vec<_>>();
    for &slot in &windows {
        p.fill_rounded_rect(slot, (slot.w.min(slot.h) * 0.25).min(5.), fill);
    }
    if state.create_live_group {
        for (first, second) in neighbors(areas, state.gap_px) {
            p.panel_joint(windows[first], windows[second], Relation::Tight, fill);
        }
    }
    for (idx, &slot) in windows.iter().enumerate() {
        if slot.w >= 14. && slot.h >= 16. {
            p.draw_text_tabular(
                &(idx + 1).to_string(),
                slot,
                TextStyle::SmallMedium,
                pal.ink_primary,
                TextAlign::Center,
                true,
            );
        }
    }
}

pub(super) fn neighbors(areas: &[Rect], gap: i32) -> impl Iterator<Item = (usize, usize)> + '_ {
    let gap = i64::from(gap);
    areas.iter().enumerate().flat_map(move |(i, a)| {
        areas
            .iter()
            .enumerate()
            .skip(i + 1)
            .filter_map(move |(j, b)| {
                let horizontal = a.right() + gap == i64::from(b.x)
                    && i64::from(a.y.max(b.y)) < a.bottom().min(b.bottom());
                let vertical = a.bottom() + gap == i64::from(b.y)
                    && i64::from(a.x.max(b.x)) < a.right().min(b.right());
                (horizontal || vertical).then_some((i, j))
            })
    })
}

fn controls(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    row: DipRect,
    state: &Surface1State,
    hits: &mut HitMap,
    count: usize,
    summary: Option<&str>,
) {
    let (title, switch) = row.split_right(36., 6.);
    let (title, rotate) = title.split_right(
        if count < 2 {
            0.
        } else if row.w >= 224. && summary.is_none() {
            64.
        } else {
            28.
        },
        4.,
    );
    if count >= 2 {
        let (icon, label) = rotate.split_left(28., 0.);
        p.draw_icon_swap(centered(icon, 14., 14.), pal.ink_secondary);
        p.draw_text(
            if count == 2 { "交换" } else { "轮换" },
            label,
            TextStyle::Small,
            pal.ink_secondary,
            TextAlign::Left,
            true,
        );
        hits.push(rotate, HitTarget::RotateSelected);
    }
    p.draw_text(
        summary.unwrap_or(if count < 2 {
            "多窗时联动"
        } else {
            "排布后联动"
        }),
        title,
        TextStyle::SmallMedium,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    let track = centered(switch, 36., 20.);
    let level = p.motion.value(
        Track::Toggle(0),
        if state.create_live_group { 1. } else { 0. },
    );
    p.fill_capsule(track, pal.border_strong.mix(pal.accent, level));
    p.fill_rounded_rect(
        DipRect::new(track.x + 3. + level * 16., track.y + 3., 14., 14.),
        corner::CONTROL,
        pal.hud_bg_solid,
    );
    hits.push(title, HitTarget::ToggleLiveGroup);
    hits.push(switch, HitTarget::ToggleLiveGroup);
}

fn order_list(
    p: &FramePainter<'_>,
    pal: &Palette,
    mut rows: DipRect,
    state: &mut Surface1State,
    hits: &mut HitMap,
    ordered: &[usize],
) {
    let stride = if rows.h >= 100. { 34. } else { 28. };
    let limit = ((rows.h + 1.) / stride).floor() as usize;
    state.queue_limit = ordered.len().saturating_sub(limit);
    if let Some(order) = state.reveal_selected.take()
        && limit > 0
    {
        state.queue_offset = state
            .queue_offset
            .clamp(order.saturating_sub(limit), order - 1);
    }
    state.queue_offset = state.queue_offset.min(state.queue_limit);
    if state.queue_limit > 0 && limit > 0 {
        let (list, bar) = rows.split_right(3., 4.);
        rows = list;
        let h = (bar.h * limit as f32 / ordered.len() as f32).max(12.);
        let y = bar.y + (bar.h - h) * state.queue_offset as f32 / state.queue_limit as f32;
        p.fill_capsule(DipRect::new(bar.x, y, 3., h), pal.scrollbar_thumb);
    }
    let focus = state
        .focused_candidate()
        .filter(|_| state.focus_zone == FocusZone::Grid);
    for (i, &candidate) in ordered
        .iter()
        .enumerate()
        .skip(state.queue_offset)
        .take(limit)
    {
        let row = rows.grid_cell(1, 0., 0., stride, i - state.queue_offset);
        let item = &state.candidates()[candidate];
        let width = if i >= 99 { 32. } else { 22. };
        let (index, rest) = row.split_left(width, 8.);
        let (text, actions) = rest.split_right(84., 4.);
        let badge = centered(index, width, 22.);
        crate::badges::order(p, badge, i + 1, pal);
        let title = if item.info.title.is_empty() {
            &item.info.app_name
        } else {
            &item.info.title
        };
        let ink = if !item.valid {
            pal.crimson
        } else if focus == Some(candidate) {
            pal.accent
        } else {
            pal.ink_primary
        };
        p.draw_text(
            &state
                .titles
                .label(p.ctx, candidate, title, TextStyle::Caption, text.w),
            text,
            TextStyle::Caption,
            ink,
            TextAlign::Left,
            true,
        );
        let buttons = [
            (HitTarget::MoveSelected(candidate, -1), i > 0),
            (HitTarget::MoveSelected(candidate, 1), i + 1 < ordered.len()),
            (HitTarget::RemoveSelected(candidate), true),
        ];
        for (col, (action, enabled)) in buttons.into_iter().enumerate() {
            let button = actions.grid_cell(3, 0., 0., actions.h, col);
            let color = if enabled {
                pal.ink_primary
            } else {
                pal.ink_tertiary.with_alpha(0.48)
            };
            if col == 2 {
                p.draw_icon_close(centered(button, 11., 11.), color);
            } else {
                p.draw_icon_chevron(centered(button, 11., 11.), col == 0, color);
            }
            if enabled {
                hits.push(button, action);
            }
        }
    }
}

fn paint_replacement(
    p: &FramePainter<'_>,
    pal: &Palette,
    [top, bottom]: [DipRect; 2],
    state: &Surface1State,
    hits: &mut HitMap,
    choices: &crate::replacement::Choices,
) {
    let group = &choices.group;
    let active = choices.targets[choices.selected];
    let (header, canvas) = if top.h < 98. {
        top.inset(8., 4.).split_top(20., 2.)
    } else {
        top.inset_all(10.).split_top(22., 8.)
    };
    p.draw_text(
        "原位换窗",
        header,
        TextStyle::BodySemiBold,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    let label = format!("第 {} 窗", choices.selected + 1);
    p.draw_text(
        &label,
        header,
        TextStyle::SmallMedium,
        pal.accent,
        TextAlign::Right,
        true,
    );
    if canvas.h >= 16. {
        p.panel_scene(canvas, pal.mode);
        let board = canvas.inset_all((canvas.h * 0.12).min(12.));
        let windows = group
            .member_bounds
            .iter()
            .map(|&r| {
                let place = project_rect_into(r, group.work_area, board);
                place.inset_all((place.w.min(place.h) * 0.2).min(2.))
            })
            .collect::<Vec<_>>();
        for &r in &windows {
            p.fill_rounded_rect(r, corner::KEY, pal.hud_bg_solid);
        }
        for (a, b) in neighbors(&group.member_bounds, group.gap) {
            p.panel_joint(windows[a], windows[b], Relation::Tight, pal.hud_bg_solid);
        }
        for (i, &r) in windows.iter().enumerate() {
            let selected = i == choices.selected;
            if selected {
                p.fill_rounded_rect(r, corner::KEY, color(pal.mode, light::TARGET, dark::TARGET));
                p.stroke_rounded_rect(r, corner::KEY, 1.5, pal.accent);
            }
            if r.w >= 16. && r.h >= 16. {
                let text = if r.w >= 62. {
                    format!("{}  {}", i + 1, if selected { "换入" } else { "保留" })
                } else {
                    (i + 1).to_string()
                };
                p.draw_text_tabular(
                    &text,
                    r,
                    TextStyle::SmallMedium,
                    if selected {
                        pal.accent
                    } else {
                        pal.ink_primary
                    },
                    TextAlign::Center,
                    true,
                );
            }
            hits.push(r, HitTarget::SelectReplacement(i));
        }
    }
    let title = |id| {
        state
            .candidates()
            .iter()
            .find(|c| c.info.identity.id == id)
            .map_or("窗口已关闭", |c| c.info.title.as_str())
    };
    let body = bottom.inset(10., 6.);
    let h = (body.h / 2.).min(30.);
    let (first, rest) = body.split_top(h, 0.);
    let (second, note) = rest.split_top(h, 0.);
    for (row, label, id) in [
        (first, "换入", active.source_id),
        (second, "归位", active.target_id),
    ] {
        let (kind, text) = row.split_left(36., 6.);
        p.draw_text(
            label,
            kind,
            TextStyle::Small,
            pal.ink_secondary,
            TextAlign::Left,
            true,
        );
        p.draw_text(
            title(id),
            text,
            TextStyle::SmallMedium,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );
    }
    if note.h >= 20. {
        p.draw_text(
            "原窗口将回到排布前的位置",
            note,
            TextStyle::Small,
            pal.ink_secondary,
            TextAlign::Left,
            true,
        );
    }
}
