use super::*;
use paneset_core::OverviewPreview;

pub(super) struct Selection<'a> {
    pub state: &'a Surface1State,
    pub ordered: &'a [usize],
    pub preview: &'a OverviewPreview,
    pub hidden: usize,
}

impl Selection<'_> {
    pub fn paint(&self, p: &mut FramePainter<'_>, pal: &Palette, row: DipRect, hits: &mut HitMap) {
        let small = row.w < 650.;
        let gap = if small { 4. } else { 12. };
        let (rest, button) = row.split_right(if small { 82. } else { 126. }, gap);
        let (rest, toggle) = rest.split_right(if small { 68. } else { 78. }, gap);
        let width = if small { 136. } else { 208. };
        let left = ((row.w - width) * 0.5)
            .max(186.)
            .min(rest.w - width - gap)
            .max(0.);
        let (selection, options) = rest.split_left(left - gap, gap);
        let options = options.split_left(width, 0.).0;
        let selection = selection.split_left(230. + gap * 2., 0.).0;
        let (selection, swap) = selection.split_right(30., gap);
        let (canvas, summary) = selection.split_right(if row.w < 520. { 70. } else { 86. }, gap);
        let count = self.ordered.len();
        self.miniature(p, pal, centered(canvas, 114., 52_f32.min(row.h - 8.)), hits);
        let summary = centered(summary, summary.w, 46.);
        let (label, screen) = summary.split_top(24., 0.);
        p.draw_text_tabular(
            &format!("已选 {count} 窗 ›"),
            label,
            TextStyle::SmallMedium,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );
        let target = display_label(self.state, self.state.target_display);
        p.draw_text(
            &target,
            screen,
            TextStyle::Caption,
            pal.ink_secondary,
            TextAlign::Left,
            true,
        );
        hits.push(summary, HitTarget::ToggleOrder);
        rotate(p, pal, centered(swap, 30., 34.), count, hits);
        inspector::layouts(
            p,
            pal,
            centered(options, options.w, if small { 34. } else { 52. }),
            self.state,
            hits,
            false,
        );
        link(p, pal, centered(toggle, toggle.w, 36.), self.state, hits);
        self.confirm(
            p,
            pal,
            centered(button, button.w, if small { 34. } else { 42. }),
            hits,
        );
    }

    fn miniature(
        &self,
        p: &mut FramePainter<'_>,
        pal: &Palette,
        canvas: DipRect,
        hits: &mut HitMap,
    ) {
        if canvas.w < 26. {
            return;
        }
        let Some(display) = self.state.target_display_area() else {
            return;
        };
        if self.ordered.is_empty() {
            p.fill_rounded_rect(canvas, corner::CONTROL, pal.inset);
            return;
        }
        let board = canvas.inset_all(-1.);
        let areas = &self.preview.areas;
        for (i, &candidate) in self.ordered.iter().enumerate() {
            let area = if areas.len() == self.ordered.len() && areas.len() > 1 {
                project_rect_into(areas[i], display.work_area, board)
            } else {
                board.grid_cell(self.ordered.len(), 0., 0., board.h, i)
            };
            let slot = area.inset_all(1.);
            if slot.is_empty() {
                continue;
            }
            let info = &self.state.candidates()[candidate].info;
            p.fill_rounded_rect(
                slot,
                corner::CONTROL.min(slot.w.min(slot.h) * 0.25),
                pal.inset,
            );
            if slot.w >= 30. && slot.h >= 34. {
                let icon = centered(slot.split_top(10., 0.).1, 16., 16.);
                p.app_icon(info.identity.id.0, &info.app_name, icon, pal);
            }
            if slot.w >= 10. && slot.h >= 14. {
                let r = if slot.h >= 34. && slot.w >= 30. {
                    slot.inset(4., 1.).split_top(16., 0.).0
                } else {
                    slot
                };
                p.draw_text_tabular(
                    &(i + 1).to_string(),
                    r,
                    TextStyle::Caption,
                    pal.ink_primary,
                    if r == slot {
                        TextAlign::Center
                    } else {
                        TextAlign::Left
                    },
                    true,
                );
            }
            hits.push(slot, HitTarget::PreviewWindow(candidate));
        }
    }

    pub fn confirm(&self, p: &FramePainter<'_>, pal: &Palette, button: DipRect, hits: &mut HitMap) {
        let state = self.state;
        let (label, action) = if state.replacement.is_some() {
            ("确认替换".to_owned(), Some(HitTarget::ConfirmReplacement))
        } else if state.replacement_source().is_some() {
            ("原位换窗".to_owned(), Some(HitTarget::BeginReplacement))
        } else {
            let label = if self.hidden > 0 && button.w < 100. {
                format!("全部 {} 窗", self.ordered.len())
            } else if self.hidden > 0 {
                format!("排布全部 {} 窗", self.ordered.len())
            } else {
                "确认排布".to_owned()
            };
            (
                label,
                self.preview.can_confirm.then_some(HitTarget::CommitArrange),
            )
        };
        let (fill, ink) = if action.is_some() {
            (pal.primary, pal.ink_inverse)
        } else {
            (pal.rail_bg, pal.ink_secondary)
        };
        let enter = state.replacement.is_some()
            || matches!(state.focus_zone, FocusZone::Grid | FocusZone::Initial)
            || matches!(state.focus_zone, FocusZone::Control(t) if Some(t) == action);
        let title = if enter && button.w >= 118. && self.hidden == 0 {
            format!("{label}   Enter")
        } else {
            label
        };
        p.fill_rounded_rect(button, corner::CONTROL, fill);
        p.draw_text(
            &title,
            button,
            TextStyle::SmallMedium,
            ink,
            TextAlign::Center,
            true,
        );
        if let Some(target) = action {
            hits.push(button, target);
        }
    }
}

pub(super) fn rotate(
    p: &FramePainter<'_>,
    pal: &Palette,
    row: DipRect,
    count: usize,
    hits: &mut HitMap,
) {
    let ink = if count >= 2 {
        pal.ink_secondary
    } else {
        pal.ink_tertiary
    };
    let (icon, label) = row.split_left(28., 0.);
    p.draw_icon_swap(centered(icon, 16., 16.), ink);
    if label.w >= 28. {
        p.draw_text(
            if count == 2 { "交换" } else { "轮换" },
            label,
            TextStyle::Small,
            ink,
            TextAlign::Left,
            true,
        );
    }
    if count >= 2 {
        hits.push(row, HitTarget::RotateSelected);
    }
}

pub(super) fn link(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    row: DipRect,
    state: &Surface1State,
    hits: &mut HitMap,
) {
    let (label, switch) = row.split_right(36., 4.);
    p.draw_text(
        "联动",
        label,
        TextStyle::SmallMedium,
        pal.ink_primary,
        TextAlign::Right,
        true,
    );
    let track = centered(switch, 36., 20.);
    p.switch(pal, track, state.create_live_group, 0);
    hits.push(row, HitTarget::ToggleLiveGroup);
}
