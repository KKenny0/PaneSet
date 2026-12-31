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
    unsafe {
        if GetCapture() == inner.capsule_hwnd {
            let _ = ReleaseCapture();
        }
    }
}

pub(super) fn compute_capsule_x(group: &LiveGroupInfo, width: i32) -> i32 {
    group.work_area.x + group.work_area.width / 2 - width / 2
}

pub(super) fn compute_capsule_y(group: &LiveGroupInfo, height: i32) -> i32 {
    let work = group.work_area;
    let margin = (height / 3).min((work.height - height).max(0));
    work.y + (work.height - height - margin).max(0)
}

pub(super) fn clamp_position(area: Rect, x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    (
        x.clamp(area.x, area.x + (area.width - w).max(0)),
        y.clamp(area.y, area.y + (area.height - h).max(0)),
    )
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
    gap.clamp(scale.to_px_i32(10.), scale.to_px_i32(16.))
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
        let (status, actions) = bounds.split_right((bounds.w * 0.39).min(88.), 6.);
        let (grip, rest) = status.split_left((bounds.w * 0.105).min(24.), 0.);
        let (sync, caption) = rest.split_left((bounds.w * 0.16).min(36.), 2.);
        let right = actions.inset_all(6.);
        let (swap, undo) = right.split_left(((right.w - 4.) * 0.5).max(0.), 4.);
        Self {
            status,
            actions,
            grip,
            caption: caption.inset(3., 3.),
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
    for r in [bar.status, bar.actions] {
        p.fill_rounded_rect(r, corner::TRAY, pal.hud_bg_solid);
    }
    p.panel_joint(bar.status, bar.actions, Relation::Tight, pal.hud_bg_solid);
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
        Some(HitTarget::LiveGroupDissolve) if group.origin_snapshot_id.is_none() => "解散活组",
        Some(HitTarget::LiveGroupDissolve) if compact => "解散恢复",
        Some(HitTarget::LiveGroupDissolve) => "解散并恢复",
        _ if group.sync_scroll && compact => "已同步",
        _ if group.sync_scroll => "同步滚动中",
        _ => "已联动",
    };
    let (readout, hint) = bar.caption.split_top(22., 0.);
    let mut value = ratio(group, None);
    if compact {
        value.retain(|c| c != ' ');
    }
    let ink = if hover == Some(HitTarget::LiveGroupDissolve) {
        pal.crimson
    } else {
        pal.ink_secondary
    };
    p.draw_text_tabular(
        &value,
        readout,
        if compact {
            TextStyle::Caption
        } else {
            TextStyle::SmallMedium
        },
        pal.ink_primary,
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
            _ => p.draw_icon_undo(glyph, ink),
        }
    }
}
