use super::*;
use crate::d2d::FramePainter;
use crate::panels::Relation;
use crate::panels::corner;
use paneset_core::live_group::compute_live_group_layout;

mod feedback;
pub(super) use feedback::{render_badge, render_gutters, render_strips};
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Gesture {
    Move(i32, i32),
    Press(HitTarget),
}

pub(super) fn cancel_gesture(inner: &mut ChromeInner) {
    inner.capsule_drag = None;
    inner.capsule_hovered = None;
    inner.capsule_tracking_leave = false;
    inner.capsule_mouse_inside = false;
    unsafe {
        if GetCapture() == inner.capsule_hwnd {
            let _ = ReleaseCapture();
        }
    }
}

fn compute_capsule_x(group: &LiveGroupInfo, width: i32) -> i32 {
    group.work_area.x + group.work_area.width / 2 - width / 2
}

fn compute_capsule_y(group: &LiveGroupInfo, height: i32) -> i32 {
    let work = group.work_area;
    let frame = group.bounding_box;
    let gap = height / 6;
    let bottom = work.y + work.height;
    if frame.y + frame.height + gap + height <= bottom {
        return frame.y + frame.height + gap;
    }
    if frame.y - gap - height >= work.y {
        return frame.y - gap - height;
    }
    let margin = (height + gap).min((work.height - height).max(0) / 2);
    bottom - height - margin
}

pub(super) fn clamp_position(area: Rect, x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    (
        x.clamp(area.x, area.x + (area.width - w).max(0)),
        y.clamp(area.y, area.y + (area.height - h).max(0)),
    )
}

pub(super) fn position(
    group: &LiveGroupInfo,
    bar: Rect,
    moved: bool,
    scale: DpiScale,
) -> (i32, i32) {
    let (x, y) = if moved {
        (bar.x, bar.y)
    } else {
        (
            compute_capsule_x(group, bar.width),
            compute_capsule_y(group, scale.to_px_i32(CAPSULE_H_DIP)),
        )
    };
    park(group, Rect { x, y, ..bar }, scale)
}

pub(super) fn move_capsule(inner: &mut ChromeInner, x: i32, y: i32) {
    if (x, y) == (inner.capsule_rect.x, inner.capsule_rect.y) {
        return;
    }
    let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
    if unsafe { SetWindowPos(inner.capsule_hwnd, None, x, y, 0, 0, flags) }.is_ok() {
        inner.capsule_rect.x = x;
        inner.capsule_rect.y = y;
    }
}

pub(super) fn park(group: &LiveGroupInfo, bar: Rect, scale: DpiScale) -> (i32, i32) {
    let area = group.work_area;
    let (x, y) = clamp_position(area, bar.x, bar.y, bar.width, bar.height);
    let radius = scale.to_px_i32(24.);
    let half_width = gutter_width(group.gap, scale) / 2 + scale.to_px_i32(4.);
    for seam in &group.seams {
        let middle = seam.y + seam.height / 2;
        if x >= seam.x + half_width
            || x + bar.width <= seam.x - half_width
            || y >= middle + radius
            || y + bar.height <= middle - radius
        {
            continue;
        }
        let above = middle - radius - bar.height;
        let below = middle + radius;
        let nearest = [above, below]
            .into_iter()
            .filter(|&top| top >= area.y && top + bar.height <= area.y + area.height)
            .min_by_key(|&top| top.abs_diff(y));
        if let Some(top) = nearest {
            return (x, top);
        }
    }
    (x, y)
}

pub(super) fn badge_position(inner: &ChromeInner, x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    let Some(group) = &inner.group else {
        return (x, y);
    };
    let area = group.work_area;
    let scale = DpiScale::from_dpi(inner.dpi);
    let (x, y) = clamp_position(area, x, y - scale.to_px_i32(48.), w, h);
    let bar = inner.capsule_rect;
    if x + w <= bar.x || x >= bar.x + bar.width || y + h <= bar.y || y >= bar.y + bar.height {
        return (x, y);
    }
    let gap = scale.to_px_i32(8.);
    let above = bar.y - gap - h;
    let y = if above >= area.y {
        above
    } else {
        bar.y + bar.height + gap
    };
    clamp_position(area, x, y, w, h)
}

pub(super) fn gutter_width(gap: i32, scale: DpiScale) -> i32 {
    if gap >= scale.to_px_i32(6.) {
        gap.min(scale.to_px_i32(16.))
    } else {
        scale.to_px_i32(10.)
    }
}

pub(super) fn preview_seam(group: &LiveGroupInfo, index: usize, x: i32) -> Option<LiveGroupSeam> {
    let area = group.work_area;
    let gap = group.gap;
    let available = (area.width - gap * group.seams.len() as i32).max(1);
    let offset = area.x + gap * index as i32 + gap / 2;
    let pos = (x - offset).clamp(0, available) as u64;
    let raw = ((pos * BPS_SCALE as u64 + available as u64 / 2) / available as u64) as u16;
    let min = (MIN_PANE_WIDTH as u64 * BPS_SCALE as u64)
        .div_ceil(available as u64)
        .clamp(1, 4999) as u16;
    let mut splits: Vec<_> = group.seams.iter().map(|s| s.ratio_bps).collect();
    let left = index
        .checked_sub(1)
        .and_then(|i| splits.get(i))
        .copied()
        .unwrap_or(0);
    let right = splits.get(index + 1).copied().unwrap_or(BPS_SCALE as u16);
    *splits.get_mut(index)? =
        apply_magnetic_detent(raw, left.saturating_add(min), right.saturating_sub(min)).0;
    let (_, seams, _) =
        compute_live_group_layout(area, group.member_ids.len(), group.kind, gap, &splits).ok()?;
    seams.into_iter().nth(index)
}

fn ratio(group: &LiveGroupInfo, preview: Option<&LiveGroupSeam>) -> String {
    let percent = |s: &LiveGroupSeam| {
        let bps = preview
            .filter(|p| p.index == s.index)
            .unwrap_or(s)
            .ratio_bps;
        ((bps as u32 + 50) / 100).clamp(1, 99)
    };
    match &group.seams[..] {
        [a, b] => {
            let (a, b) = (percent(a), percent(b));
            format!("{a} : {} : {}", b.saturating_sub(a), 100 - b)
        }
        [a] => {
            let a = percent(a);
            format!("{a} : {}", 100 - a)
        }
        _ => match group.member_bounds.as_slice() {
            [left, right]
                if left.right() <= i64::from(right.x) && left.width > 0 && right.width > 0 =>
            {
                let total = i64::from(left.width) + i64::from(right.width);
                let pct = (i64::from(left.width) * 100 + total / 2) / total;
                format!("{pct} : {}", 100 - pct)
            }
            _ => format!("{} 窗", group.member_ids.len()),
        },
    }
}

pub(super) fn readout(group: &LiveGroupInfo, seam: &LiveGroupSeam) -> String {
    format!(
        "{}    {} · {} px",
        ratio(group, Some(seam)),
        seam.left_width,
        seam.right_width
    )
}

struct Toolbar {
    status: DipRect,
    actions: DipRect,
    grip: DipRect,
    caption: DipRect,
    buttons: [(DipRect, HitTarget); 3],
}

impl Toolbar {
    fn new(bounds: DipRect) -> Self {
        let narrow = bounds.w < 192.;
        let (status, actions) = if narrow {
            bounds.split_right(68., 0.)
        } else {
            bounds.split_right((bounds.w * 0.39).min(88.), 6.)
        };
        let (grip, rest) = status.split_left(
            if narrow {
                12.
            } else {
                (bounds.w * 0.105).min(24.)
            },
            0.,
        );
        let (sync, caption) = rest.split_left(
            (bounds.w * 0.16).clamp(28., 36.),
            if narrow { 0. } else { 2. },
        );
        let right = actions.inset(if narrow { 4. } else { 6. }, 6.);
        let (swap, undo) = right.split_left(((right.w - 4.) * 0.5).max(0.), 4.);
        Self {
            status,
            actions,
            grip,
            caption: caption.inset(if narrow { 0. } else { 3. }, 3.),
            buttons: [
                (sync.inset(0., 6.), HitTarget::LiveGroupSyncScroll),
                (swap, HitTarget::LiveGroupSwap),
                (undo, HitTarget::LiveGroupDissolve),
            ],
        }
    }
    fn contains(&self, x: f32, y: f32) -> bool {
        let rounded = |r: DipRect| {
            let radius = corner::TRAY.min(r.w * 0.5).min(r.h * 0.5);
            let dx = (x - r.x - r.w * 0.5).abs() - r.w * 0.5 + radius;
            let dy = (y - r.y - r.h * 0.5).abs() - r.h * 0.5 + radius;
            r.contains(x, y) && dx.max(0.).hypot(dy.max(0.)) <= radius
        };
        if self.status.right() == self.actions.x {
            return rounded(DipRect {
                w: self.status.w + self.actions.w,
                ..self.status
            });
        }
        rounded(self.status)
            || rounded(self.actions)
            || (x >= self.status.right()
                && x < self.actions.x
                && (y - self.status.h * 0.5).abs() <= 10.)
    }
}

pub(super) fn contains(inner: &ChromeInner, x: i32, y: i32) -> bool {
    let scale = DpiScale::from_dpi(inner.dpi);
    let r = inner.capsule_rect;
    let bounds = DipRect::new(
        0.,
        0.,
        scale.to_dip(r.width as f32),
        scale.to_dip(r.height as f32),
    );
    Toolbar::new(bounds).contains(scale.to_dip(x as f32), scale.to_dip(y as f32))
}

pub(super) fn gesture(inner: &ChromeInner, x: i32, y: i32) -> Option<Gesture> {
    if !contains(inner, x, y) {
        return None;
    }
    let scale = DpiScale::from_dpi(inner.dpi);
    let target = inner
        .capsule_hit_map
        .hit_test(scale.to_dip(x as f32), scale.to_dip(y as f32));
    Some(target.map_or(Gesture::Move(x, y), Gesture::Press))
}

pub(super) fn action(
    group: &LiveGroupInfo,
    pressed: Option<Gesture>,
    released: Option<Gesture>,
) -> Option<LiveGroupAction> {
    let Gesture::Press(target) = pressed.filter(|press| Some(*press) == released)? else {
        return None;
    };
    match target {
        HitTarget::LiveGroupSyncScroll if group.sync_scroll_eligible || group.sync_scroll => {
            Some(LiveGroupAction::ToggleSyncScroll)
        }
        HitTarget::LiveGroupSwap => Some(LiveGroupAction::Swap),
        HitTarget::LiveGroupDissolve => Some(LiveGroupAction::Dissolve { restore: true }),
        _ => None,
    }
}

pub(super) fn render_capsule(inner: &mut ChromeInner) {
    let (Some(group), Some(surface)) = (&inner.group, &mut inner.capsule_surface) else {
        return;
    };
    let pal = Palette::for_mode(inner.theme);
    let hits = &mut inner.capsule_hit_map;
    hits.clear();
    let _ = surface.render(&inner.graphics, |p| {
        paint_toolbar(p, &pal, group, inner.capsule_hovered, hits)
    });
}

fn paint_toolbar(
    p: &FramePainter<'_>,
    pal: &Palette,
    group: &LiveGroupInfo,
    hover: Option<HitTarget>,
    hits: &mut HitMap,
) {
    let bar = Toolbar::new(p.bounds_dip);
    if bar.status.right() == bar.actions.x {
        p.fill_rounded_rect(p.bounds_dip, corner::TRAY, pal.hud_bg_solid);
    } else {
        for r in [bar.status, bar.actions] {
            p.fill_rounded_rect(r, corner::TRAY, pal.hud_bg_solid);
        }
        p.panel_joint(bar.status, bar.actions, Relation::Tight, pal.hud_bg_solid);
    }
    for x in [-2.5, 2.5] {
        for y in [-5., 0., 5.] {
            let dot = DipRect::new(bar.grip.w * 0.5 + x - 1., bar.grip.h * 0.5 + y - 1., 2., 2.);
            p.fill_capsule(dot, pal.ink_secondary);
        }
    }
    let compact = bar.caption.w < 72.;
    let caption = match hover {
        Some(HitTarget::LiveGroupSyncScroll) if group.sync_scroll => "关闭同步",
        Some(HitTarget::LiveGroupSyncScroll) if !group.sync_scroll_eligible && !compact => {
            "不支持同步"
        }
        Some(HitTarget::LiveGroupSyncScroll) if !group.sync_scroll_eligible => "暂不支持",
        Some(HitTarget::LiveGroupSyncScroll) => "同步滚动",
        Some(HitTarget::LiveGroupSwap) => "交换位置",
        Some(HitTarget::LiveGroupDissolve) if group.origin_snapshot_id.is_none() => "保留位置",
        Some(HitTarget::LiveGroupDissolve) => "恢复原位",
        _ if group.sync_scroll && compact => "同步中",
        _ if group.sync_scroll => "同步滚动中",
        _ => "已联动",
    };
    let (readout, hint) = bar.caption.split_top(22., 0.);
    let unlink = hover == Some(HitTarget::LiveGroupDissolve);
    let mut value = if unlink {
        "解除联动".into()
    } else {
        ratio(group, None)
    };
    if compact {
        value.retain(|c| c != ' ');
    }
    let ink = if unlink {
        pal.crimson
    } else if hover == Some(HitTarget::LiveGroupSyncScroll)
        && !group.sync_scroll_eligible
        && !group.sync_scroll
    {
        pal.ink_secondary
    } else {
        pal.accent_strong
    };
    p.draw_text_tabular(
        &value,
        readout,
        if compact {
            TextStyle::Caption
        } else {
            TextStyle::SmallMedium
        },
        if unlink { pal.crimson } else { pal.ink_primary },
        TextAlign::Center,
        true,
    );
    p.draw_text(
        caption,
        hint,
        TextStyle::Caption,
        ink,
        TextAlign::Center,
        true,
    );
    for (rect, target) in bar.buttons {
        hits.push(rect, target);
        let hovered = hover == Some(target);
        let sync = target == HitTarget::LiveGroupSyncScroll;
        let ink = if sync && group.sync_scroll {
            p.fill_rounded_rect(rect, corner::CONTROL, pal.accent_soft);
            pal.accent
        } else if sync && !group.sync_scroll_eligible {
            pal.ink_tertiary
        } else if hovered && target == HitTarget::LiveGroupDissolve {
            p.fill_rounded_rect(rect, corner::CONTROL, pal.crimson_soft);
            pal.crimson
        } else {
            if hovered {
                p.fill_rounded_rect(rect, corner::CONTROL, pal.elevated_hover);
            }
            pal.ink_primary
        };
        let glyph = rect.inset(
            ((rect.w - 18.) * 0.5).max(0.),
            ((rect.h - 18.) * 0.5).max(0.),
        );
        match target {
            HitTarget::LiveGroupSyncScroll => p.draw_icon_link(glyph, ink),
            HitTarget::LiveGroupSwap => p.draw_icon_swap(glyph, ink),
            _ => {
                p.draw_icon_link(glyph, ink);
                let bg = if hovered {
                    pal.crimson_soft
                } else {
                    pal.hud_bg_solid
                };
                for (width, color) in [(4., bg), (1.5, ink)] {
                    p.draw_line_round(
                        glyph.x + 3.,
                        glyph.y + 3.,
                        glyph.right() - 3.,
                        glyph.bottom() - 3.,
                        width,
                        color,
                    );
                }
            }
        }
    }
}
