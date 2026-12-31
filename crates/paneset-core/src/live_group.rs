use paneset_protocol::{
    ArrangementKind, DisplayId, LiveGroupInfo, LiveGroupSeam, Rect, WindowId, WindowIdentity,
    WindowInfo,
};

use crate::layout::{LayoutError, MIN_PANE_HEIGHT, MIN_PANE_WIDTH, arrange, validate_min_size};

pub const COACTIVATE_GUARD_MS: u64 = 80;
pub const SELF_OP_SUPPRESS_MS: u64 = 200;
pub const DRIFT_TOLERANCE_PX: i32 = 24;

pub const BPS_SCALE: u32 = 10_000;
pub const DETENT_50_BPS: u16 = 5000;
pub const DETENT_33_BPS: u16 = 3333;
pub const DETENT_67_BPS: u16 = 6667;
pub const DETENT_50_TOLERANCE_BPS: u16 = 180;
pub const DETENT_THIRD_TOLERANCE_BPS: u16 = 160;

/// Verified unfocused mouse-wheel delivery strategy for a `(app_name, class_name)` target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncScrollStrategy {
    /// Post `WM_MOUSEWHEEL` to the deepest child window under the partner's client center.
    ChildAtCenter,
    /// Post `WM_MOUSEWHEEL` directly to the partner's top-level `HWND`.
    TopLevel,
}

/// Returns the empirically verified unfocused sync-scroll strategy for a window, or `None` if
/// the application has not passed live verification on Windows.
///
/// Populated strictly from Stage 2c empirical probe results (`.scratch/milestone-c/sync-scroll-probe.md`):
/// - `chrome` (`Chrome_WidgetWin_1`): PASS (97.75% viewport diff, 0 focus theft)
/// - `msedge` (`Chrome_WidgetWin_1`, incl. Edge PDF): PASS (99.98% viewport diff, 0 focus theft)
/// - `notepad` (`Notepad`/`Edit`): FAIL (0% diff) -> excluded
/// - Acrobat / Word / Excel: absent on build host -> excluded until empirically verified.
pub fn sync_scroll_strategy_for(app_name: &str, class_name: &str) -> Option<SyncScrollStrategy> {
    if class_name != "Chrome_WidgetWin_1" {
        return None;
    }
    let normalized = app_name
        .trim()
        .trim_end_matches(".exe")
        .to_ascii_lowercase();
    match normalized.as_str() {
        "chrome" | "google chrome" | "msedge" | "microsoft edge" => {
            Some(SyncScrollStrategy::ChildAtCenter)
        }
        _ => None,
    }
}

/// Checks whether a set of LiveGroup members can safely enable unfocused sync-scroll.
pub fn evaluate_sync_scroll_eligibility(members: &[&WindowInfo]) -> (bool, Option<String>) {
    if members.len() < 2 {
        return (false, Some("活组成员不足两扇，无法开启同步滚动。".into()));
    }
    let mut unsupported: Vec<String> = Vec::new();
    for win in members {
        if win.elevated {
            unsupported.push(format!("{} (UIPI 提权)", win.app_name));
            continue;
        }
        if sync_scroll_strategy_for(&win.app_name, &win.identity.class_name).is_none() {
            unsupported.push(win.app_name.clone());
        }
    }
    if unsupported.is_empty() {
        (true, None)
    } else {
        unsupported.dedup();
        (
            false,
            Some(format!(
                "同步滚动仅支持已实测白名单应用（当前含未验证项：{}）",
                unsupported.join("、")
            )),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoActivateDecision {
    NotMember,
    SuppressedByGuard,
    RaiseFollowers {
        leader: WindowId,
        followers: Vec<WindowId>,
    },
}

/// Clamps `raw_bps` into `[min_bps, max_bps]` and snaps to 33.3% / 50% / 66.7% magnetic detents
/// when the detent itself is within the valid bounds.
pub fn apply_magnetic_detent(
    raw_bps: u16,
    min_bps: u16,
    max_bps: u16,
) -> (u16, Option<&'static str>) {
    if min_bps >= max_bps {
        return (min_bps, None);
    }
    let clamped = raw_bps.clamp(min_bps, max_bps);
    if (min_bps..=max_bps).contains(&DETENT_50_BPS)
        && clamped.abs_diff(DETENT_50_BPS) <= DETENT_50_TOLERANCE_BPS
    {
        return (DETENT_50_BPS, Some("50 : 50 居中"));
    }
    if (min_bps..=max_bps).contains(&DETENT_33_BPS)
        && clamped.abs_diff(DETENT_33_BPS) <= DETENT_THIRD_TOLERANCE_BPS
    {
        return (DETENT_33_BPS, Some("1 : 2 辅主"));
    }
    if (min_bps..=max_bps).contains(&DETENT_67_BPS)
        && clamped.abs_diff(DETENT_67_BPS) <= DETENT_THIRD_TOLERANCE_BPS
    {
        return (DETENT_67_BPS, Some("2 : 1 主辅"));
    }
    (clamped, None)
}

pub fn detent_label_for(bps: u16) -> Option<String> {
    if bps == DETENT_50_BPS {
        Some("50 : 50 居中".into())
    } else if bps == DETENT_33_BPS {
        Some("1 : 2 辅主".into())
    } else if bps == DETENT_67_BPS {
        Some("2 : 1 主辅".into())
    } else {
        None
    }
}

pub fn default_splits_for(count: usize, kind: ArrangementKind) -> Vec<u16> {
    let resolved = resolve_kind(count, kind);
    match (resolved, count) {
        (ArrangementKind::MainAndOthers, n) if n >= 2 => vec![DETENT_67_BPS],
        (ArrangementKind::Columns, 2) => vec![DETENT_50_BPS],
        (ArrangementKind::Columns, 3) => vec![DETENT_33_BPS, DETENT_67_BPS],
        (ArrangementKind::Grid, 4) => vec![DETENT_50_BPS],
        _ => Vec::new(),
    }
}

fn resolve_kind(count: usize, kind: ArrangementKind) -> ArrangementKind {
    match kind {
        ArrangementKind::Automatic => {
            if count <= 3 {
                ArrangementKind::Columns
            } else {
                ArrangementKind::Grid
            }
        }
        other => other,
    }
}

fn min_bps_for_width(avail_width: i32) -> u16 {
    if avail_width <= 0 {
        return 5000;
    }
    let raw = ((MIN_PANE_WIDTH as u64 * BPS_SCALE as u64).div_ceil(avail_width as u64)) as u32;
    raw.clamp(1, 4999) as u16
}

fn partition_vertical(
    area_y: i32,
    area_height: i32,
    parts: usize,
    gap: i32,
) -> Result<Vec<(i32, i32)>, LayoutError> {
    if parts == 0 {
        return Err(LayoutError::InvalidArea);
    }
    let parts_i64 = parts as i64;
    let gap_i64 = gap as i64;
    let avail = (area_height as i64) - gap_i64 * (parts_i64 - 1);
    if avail < parts_i64 {
        return Err(LayoutError::TooManyWindows);
    }
    let mut out = Vec::with_capacity(parts);
    for i in 0..parts {
        let idx = i as i64;
        let start = avail * idx / parts_i64 + gap_i64 * idx;
        let end = avail * (idx + 1) / parts_i64 + gap_i64 * idx;
        let y = (area_y as i64)
            .checked_add(start)
            .and_then(|v| i32::try_from(v).ok())
            .ok_or(LayoutError::CoordinateOverflow)?;
        let h = i32::try_from(end - start).map_err(|_| LayoutError::CoordinateOverflow)?;
        if h < MIN_PANE_HEIGHT {
            return Err(LayoutError::BelowMinSize);
        }
        out.push((y, h));
    }
    Ok(out)
}

pub type LiveGroupLayout = (Vec<Rect>, Vec<LiveGroupSeam>, Vec<u16>);

/// Computes exact integer member rectangles and shared vertical seam geometry for a LiveGroup.
pub fn compute_live_group_layout(
    work_area: Rect,
    count: usize,
    kind: ArrangementKind,
    gap: i32,
    split_bps: &[u16],
) -> Result<LiveGroupLayout, LayoutError> {
    if count < 2
        || gap < 0
        || work_area.width <= 0
        || work_area.height <= 0
        || work_area.right() > i32::MAX as i64
        || work_area.bottom() > i32::MAX as i64
    {
        return Err(LayoutError::InvalidArea);
    }

    let resolved = resolve_kind(count, kind);
    match (resolved, count) {
        (ArrangementKind::Columns, 2) => {
            let avail = work_area.width - gap;
            if avail < MIN_PANE_WIDTH * 2 || work_area.height < MIN_PANE_HEIGHT {
                return Err(LayoutError::BelowMinSize);
            }
            let min_b = min_bps_for_width(avail);
            let max_b = (BPS_SCALE as u16).saturating_sub(min_b);
            let raw = split_bps.first().copied().unwrap_or(DETENT_50_BPS);
            let ratio = raw.clamp(min_b, max_b);
            let left_w = (((avail as i64) * (ratio as i64) + (BPS_SCALE as i64 / 2))
                / (BPS_SCALE as i64)) as i32;
            let left_w = left_w.clamp(MIN_PANE_WIDTH, avail - MIN_PANE_WIDTH);
            let right_w = avail - left_w;
            let rects = vec![
                Rect::new(work_area.x, work_area.y, left_w, work_area.height),
                Rect::new(
                    work_area.x + left_w + gap,
                    work_area.y,
                    right_w,
                    work_area.height,
                ),
            ];
            let seam = LiveGroupSeam {
                index: 0,
                x: work_area.x + left_w + gap / 2,
                y: work_area.y,
                height: work_area.height,
                ratio_bps: ratio,
                left_width: left_w,
                right_width: right_w,
                detent_label: detent_label_for(ratio),
            };
            Ok((rects, vec![seam], vec![ratio]))
        }
        (ArrangementKind::MainAndOthers, n) if n >= 2 => {
            let avail = work_area.width - gap;
            if avail < MIN_PANE_WIDTH * 2 || work_area.height < MIN_PANE_HEIGHT {
                return Err(LayoutError::BelowMinSize);
            }
            let min_b = min_bps_for_width(avail);
            let max_b = (BPS_SCALE as u16).saturating_sub(min_b);
            let raw = split_bps.first().copied().unwrap_or(DETENT_67_BPS);
            let ratio = raw.clamp(min_b, max_b);
            let left_w = (((avail as i64) * (ratio as i64) + (BPS_SCALE as i64 / 2))
                / (BPS_SCALE as i64)) as i32;
            let left_w = left_w.clamp(MIN_PANE_WIDTH, avail - MIN_PANE_WIDTH);
            let right_w = avail - left_w;
            let side_x = work_area.x + left_w + gap;
            let side_rows = partition_vertical(work_area.y, work_area.height, n - 1, gap)?;

            let mut rects = Vec::with_capacity(n);
            rects.push(Rect::new(
                work_area.x,
                work_area.y,
                left_w,
                work_area.height,
            ));
            for (y, h) in side_rows {
                rects.push(Rect::new(side_x, y, right_w, h));
            }
            let seam = LiveGroupSeam {
                index: 0,
                x: work_area.x + left_w + gap / 2,
                y: work_area.y,
                height: work_area.height,
                ratio_bps: ratio,
                left_width: left_w,
                right_width: right_w,
                detent_label: detent_label_for(ratio),
            };
            Ok((rects, vec![seam], vec![ratio]))
        }
        (ArrangementKind::Columns, 3) => {
            let avail = work_area.width - gap * 2;
            if avail < MIN_PANE_WIDTH * 3 || work_area.height < MIN_PANE_HEIGHT {
                return Err(LayoutError::BelowMinSize);
            }
            let min_col_bps = min_bps_for_width(avail);
            let raw1 = split_bps.first().copied().unwrap_or(DETENT_33_BPS);
            let raw2 = split_bps.get(1).copied().unwrap_or(DETENT_67_BPS);
            let r1 = raw1.clamp(
                min_col_bps,
                (BPS_SCALE as u16).saturating_sub(min_col_bps * 2),
            );
            let r2 = raw2.clamp(
                r1.saturating_add(min_col_bps),
                (BPS_SCALE as u16).saturating_sub(min_col_bps),
            );

            let w0 = (((avail as i64) * (r1 as i64) + (BPS_SCALE as i64 / 2)) / (BPS_SCALE as i64))
                as i32;
            let w0 = w0.clamp(MIN_PANE_WIDTH, avail - MIN_PANE_WIDTH * 2);
            let col2_end = (((avail as i64) * (r2 as i64) + (BPS_SCALE as i64 / 2))
                / (BPS_SCALE as i64)) as i32;
            let col2_end = col2_end.clamp(w0 + MIN_PANE_WIDTH, avail - MIN_PANE_WIDTH);
            let w1 = col2_end - w0;
            let w2 = avail - col2_end;

            let x0 = work_area.x;
            let x1 = x0 + w0 + gap;
            let x2 = x1 + w1 + gap;
            let rects = vec![
                Rect::new(x0, work_area.y, w0, work_area.height),
                Rect::new(x1, work_area.y, w1, work_area.height),
                Rect::new(x2, work_area.y, w2, work_area.height),
            ];
            let seams = vec![
                LiveGroupSeam {
                    index: 0,
                    x: x0 + w0 + gap / 2,
                    y: work_area.y,
                    height: work_area.height,
                    ratio_bps: r1,
                    left_width: w0,
                    right_width: w1,
                    detent_label: detent_label_for(r1),
                },
                LiveGroupSeam {
                    index: 1,
                    x: x1 + w1 + gap / 2,
                    y: work_area.y,
                    height: work_area.height,
                    ratio_bps: r2,
                    left_width: w1,
                    right_width: w2,
                    detent_label: detent_label_for(r2),
                },
            ];
            Ok((rects, seams, vec![r1, r2]))
        }
        (ArrangementKind::Grid, 4) => {
            let avail = work_area.width - gap;
            if avail < MIN_PANE_WIDTH * 2 {
                return Err(LayoutError::BelowMinSize);
            }
            let rows = partition_vertical(work_area.y, work_area.height, 2, gap)?;
            let min_b = min_bps_for_width(avail);
            let max_b = (BPS_SCALE as u16).saturating_sub(min_b);
            let raw = split_bps.first().copied().unwrap_or(DETENT_50_BPS);
            let ratio = raw.clamp(min_b, max_b);
            let left_w = (((avail as i64) * (ratio as i64) + (BPS_SCALE as i64 / 2))
                / (BPS_SCALE as i64)) as i32;
            let left_w = left_w.clamp(MIN_PANE_WIDTH, avail - MIN_PANE_WIDTH);
            let right_w = avail - left_w;
            let right_x = work_area.x + left_w + gap;

            let rects = vec![
                Rect::new(work_area.x, rows[0].0, left_w, rows[0].1),
                Rect::new(right_x, rows[0].0, right_w, rows[0].1),
                Rect::new(work_area.x, rows[1].0, left_w, rows[1].1),
                Rect::new(right_x, rows[1].0, right_w, rows[1].1),
            ];
            let seam = LiveGroupSeam {
                index: 0,
                x: work_area.x + left_w + gap / 2,
                y: work_area.y,
                height: work_area.height,
                ratio_bps: ratio,
                left_width: left_w,
                right_width: right_w,
                detent_label: detent_label_for(ratio),
            };
            Ok((rects, vec![seam], vec![ratio]))
        }
        _ => {
            let rects = arrange(work_area, count, kind, gap)?;
            validate_min_size(&rects)?;
            Ok((rects, Vec::new(), Vec::new()))
        }
    }
}

pub fn bounding_box(rects: &[Rect]) -> Rect {
    if rects.is_empty() {
        return Rect::default();
    }
    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut max_r = i64::MIN;
    let mut max_b = i64::MIN;
    for r in rects {
        min_x = min_x.min(r.x);
        min_y = min_y.min(r.y);
        max_r = max_r.max(r.right());
        max_b = max_b.max(r.bottom());
    }
    Rect::new(
        min_x,
        min_y,
        (max_r - min_x as i64).clamp(0, i32::MAX as i64) as i32,
        (max_b - min_y as i64).clamp(0, i32::MAX as i64) as i32,
    )
}

#[derive(Debug, Clone)]
pub struct LiveGroup {
    pub id: u64,
    pub display_id: DisplayId,
    pub work_area: Rect,
    pub kind: ArrangementKind,
    pub gap: i32,
    pub members: Vec<WindowIdentity>,
    pub member_bounds: Vec<Rect>,
    pub split_bps: Vec<u16>,
    pub seams: Vec<LiveGroupSeam>,
    pub sync_scroll: bool,
    pub origin_snapshot_id: Option<u64>,
    pub last_coactivate_at_ms: Option<u64>,
    pub last_self_op_at_ms: Option<u64>,
}

impl LiveGroup {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: u64,
        display_id: DisplayId,
        work_area: Rect,
        kind: ArrangementKind,
        gap: i32,
        members: Vec<WindowIdentity>,
        origin_snapshot_id: Option<u64>,
        now_ms: u64,
    ) -> Result<Self, LayoutError> {
        let initial_splits = default_splits_for(members.len(), kind);
        let (member_bounds, seams, split_bps) =
            compute_live_group_layout(work_area, members.len(), kind, gap, &initial_splits)?;
        Ok(Self {
            id,
            display_id,
            work_area,
            kind,
            gap,
            members,
            member_bounds,
            split_bps,
            seams,
            sync_scroll: false,
            origin_snapshot_id,
            last_coactivate_at_ms: None,
            last_self_op_at_ms: Some(now_ms),
        })
    }

    pub fn contains(&self, id: WindowId) -> bool {
        self.members.iter().any(|m| m.id == id)
    }

    pub fn member_ids(&self) -> Vec<WindowId> {
        self.members.iter().map(|m| m.id).collect()
    }

    pub fn evaluate_coactivate(&mut self, focused: WindowId, now_ms: u64) -> CoActivateDecision {
        if !self.contains(focused) {
            return CoActivateDecision::NotMember;
        }
        if let Some(prev) = self.last_coactivate_at_ms
            && now_ms.saturating_sub(prev) < COACTIVATE_GUARD_MS
        {
            return CoActivateDecision::SuppressedByGuard;
        }
        self.last_coactivate_at_ms = Some(now_ms);
        let followers = self
            .members
            .iter()
            .map(|m| m.id)
            .filter(|&id| id != focused)
            .collect();
        CoActivateDecision::RaiseFollowers {
            leader: focused,
            followers,
        }
    }

    pub fn detect_drift(&self, live_bounds: &[(WindowId, Rect)], now_ms: u64) -> bool {
        if let Some(last_op) = self.last_self_op_at_ms
            && now_ms.saturating_sub(last_op) < SELF_OP_SUPPRESS_MS
        {
            return false;
        }
        for (member, expected) in self.members.iter().zip(self.member_bounds.iter()) {
            let Some((_, actual)) = live_bounds.iter().find(|(id, _)| *id == member.id) else {
                return true;
            };
            if (actual.x - expected.x).abs() > DRIFT_TOLERANCE_PX
                || (actual.y - expected.y).abs() > DRIFT_TOLERANCE_PX
                || (actual.width - expected.width).abs() > DRIFT_TOLERANCE_PX
                || (actual.height - expected.height).abs() > DRIFT_TOLERANCE_PX
            {
                return true;
            }
        }
        false
    }

    /// Resizes the specified vertical seam with magnetic detent snapping and min-pane clamping.
    pub fn resize_seam(
        &mut self,
        seam_index: usize,
        raw_ratio_bps: u16,
        now_ms: u64,
    ) -> Result<&[Rect], LayoutError> {
        if seam_index >= self.split_bps.len() {
            return Err(LayoutError::InvalidArea);
        }
        let seam_count = self.split_bps.len();
        let avail = self.work_area.width - self.gap * seam_count as i32;
        let min_col_bps = min_bps_for_width(avail);

        let (min_b, max_b) = if seam_count == 1 {
            (min_col_bps, (BPS_SCALE as u16).saturating_sub(min_col_bps))
        } else if seam_index == 0 {
            let next = self.split_bps[1];
            (min_col_bps, next.saturating_sub(min_col_bps))
        } else {
            let prev = self.split_bps[seam_index - 1];
            (
                prev.saturating_add(min_col_bps),
                (BPS_SCALE as u16).saturating_sub(min_col_bps),
            )
        };

        let (snapped, detent) = apply_magnetic_detent(raw_ratio_bps, min_b, max_b);
        let mut next_splits = self.split_bps.clone();
        next_splits[seam_index] = snapped;

        let (rects, mut seams, normalized_splits) = compute_live_group_layout(
            self.work_area,
            self.members.len(),
            self.kind,
            self.gap,
            &next_splits,
        )?;
        if let Some(seam) = seams.get_mut(seam_index)
            && detent.is_some()
        {
            seam.detent_label = detent.map(String::from);
        }
        self.member_bounds = rects;
        self.seams = seams;
        self.split_bps = normalized_splits;
        self.last_self_op_at_ms = Some(now_ms);
        Ok(&self.member_bounds)
    }

    /// Swaps member positions (2 windows: swap 0<->1; 3+ windows: rotate first to end)
    /// while preserving the current split ratios.
    pub fn swap_members(&mut self, now_ms: u64) -> Result<&[Rect], LayoutError> {
        if self.members.len() < 2 {
            return Err(LayoutError::InvalidArea);
        }
        self.members.rotate_left(1);
        let (rects, seams, splits) = compute_live_group_layout(
            self.work_area,
            self.members.len(),
            self.kind,
            self.gap,
            &self.split_bps,
        )?;
        self.member_bounds = rects;
        self.seams = seams;
        self.split_bps = splits;
        self.last_self_op_at_ms = Some(now_ms);
        Ok(&self.member_bounds)
    }

    /// Reconciles stored bounds and seam positions against actual OS-reported window bounds
    /// (e.g. if an app enforced a minimum width larger than 240 px).
    pub fn reconcile_actual_bounds(&mut self, actual_bounds: &[Rect]) {
        if actual_bounds.len() != self.members.len() {
            return;
        }
        self.member_bounds = actual_bounds.to_vec();
        let resolved = resolve_kind(self.members.len(), self.kind);
        match (resolved, self.members.len()) {
            (ArrangementKind::Columns, 2) | (ArrangementKind::MainAndOthers, _) => {
                let left = actual_bounds[0];
                let right = actual_bounds[1];
                let total_w = (left.width + right.width).max(1);
                let ratio = (((left.width as u64) * (BPS_SCALE as u64)) / (total_w as u64))
                    .clamp(1, 9999) as u16;
                let seam_x = ((left.right() + right.x as i64) / 2) as i32;
                self.split_bps = vec![ratio];
                if let Some(seam) = self.seams.first_mut() {
                    seam.x = seam_x;
                    seam.y = self.work_area.y;
                    seam.height = self.work_area.height;
                    seam.ratio_bps = ratio;
                    seam.left_width = left.width;
                    seam.right_width = right.width;
                    seam.detent_label = detent_label_for(ratio);
                }
            }
            (ArrangementKind::Columns, 3) => {
                let a = actual_bounds[0];
                let b = actual_bounds[1];
                let c = actual_bounds[2];
                let total_w = (a.width + b.width + c.width).max(1);
                let r1 = (((a.width as u64) * (BPS_SCALE as u64)) / (total_w as u64)).clamp(1, 9998)
                    as u16;
                let r2 = ((((a.width + b.width) as u64) * (BPS_SCALE as u64)) / (total_w as u64))
                    .clamp(r1 as u64 + 1, 9999) as u16;
                self.split_bps = vec![r1, r2];
                if let Some(s0) = self.seams.get_mut(0) {
                    s0.x = ((a.right() + b.x as i64) / 2) as i32;
                    s0.ratio_bps = r1;
                    s0.left_width = a.width;
                    s0.right_width = b.width;
                    s0.detent_label = detent_label_for(r1);
                }
                if let Some(s1) = self.seams.get_mut(1) {
                    s1.x = ((b.right() + c.x as i64) / 2) as i32;
                    s1.ratio_bps = r2;
                    s1.left_width = b.width;
                    s1.right_width = c.width;
                    s1.detent_label = detent_label_for(r2);
                }
            }
            (ArrangementKind::Grid, 4) => {
                let left = actual_bounds[0];
                let right = actual_bounds[1];
                let total_w = (left.width + right.width).max(1);
                let ratio = (((left.width as u64) * (BPS_SCALE as u64)) / (total_w as u64))
                    .clamp(1, 9999) as u16;
                let seam_x = ((left.right() + right.x as i64) / 2) as i32;
                self.split_bps = vec![ratio];
                if let Some(seam) = self.seams.first_mut() {
                    seam.x = seam_x;
                    seam.ratio_bps = ratio;
                    seam.left_width = left.width;
                    seam.right_width = right.width;
                    seam.detent_label = detent_label_for(ratio);
                }
            }
            _ => {}
        }
    }

    pub fn to_info(&self, live_members: &[&WindowInfo]) -> LiveGroupInfo {
        let (eligible, reason) = evaluate_sync_scroll_eligibility(live_members);
        LiveGroupInfo {
            id: self.id,
            display_id: self.display_id,
            work_area: self.work_area,
            kind: self.kind,
            gap: self.gap,
            member_ids: self.member_ids(),
            member_bounds: self.member_bounds.clone(),
            bounding_box: bounding_box(&self.member_bounds),
            seams: self.seams.clone(),
            sync_scroll: self.sync_scroll && eligible,
            sync_scroll_eligible: eligible,
            sync_scroll_reason: reason,
            origin_snapshot_id: self.origin_snapshot_id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u64) -> WindowIdentity {
        WindowIdentity {
            id: WindowId(n),
            pid: n as u32 * 10,
            thread_id: 1,
            started_ticks: 1000,
            class_name: "TestWin".into(),
            generation: 1,
        }
    }

    #[test]
    fn magnetic_detents_snap_and_clamp() {
        assert_eq!(
            apply_magnetic_detent(5120, 1000, 9000),
            (DETENT_50_BPS, Some("50 : 50 居中"))
        );
        assert_eq!(
            apply_magnetic_detent(3400, 1000, 9000),
            (DETENT_33_BPS, Some("1 : 2 辅主"))
        );
        assert_eq!(
            apply_magnetic_detent(6550, 1000, 9000),
            (DETENT_67_BPS, Some("2 : 1 主辅"))
        );
        assert_eq!(apply_magnetic_detent(4200, 1000, 9000), (4200, None));
        assert_eq!(apply_magnetic_detent(100, 1000, 9000), (1000, None));
    }

    #[test]
    fn two_col_three_col_main_and_grid_preserve_exact_pixels() {
        let area = Rect::new(0, 40, 2560, 1400);

        let (r2, s2, _) =
            compute_live_group_layout(area, 2, ArrangementKind::Columns, 12, &[5000]).unwrap();
        assert_eq!(r2.len(), 2);
        assert_eq!(s2.len(), 1);
        assert_eq!(r2[0].width + 12 + r2[1].width, 2560);
        assert_eq!(r2[0].width, 1274);
        assert_eq!(r2[1].width, 1274);
        assert_eq!(s2[0].x, 1280);

        let (r3, s3, _) =
            compute_live_group_layout(area, 3, ArrangementKind::Columns, 12, &[3333, 6667])
                .unwrap();
        assert_eq!(r3.len(), 3);
        assert_eq!(s3.len(), 2);
        assert_eq!(r3[0].width + r3[1].width + r3[2].width + 24, 2560);

        let (rm, sm, _) =
            compute_live_group_layout(area, 3, ArrangementKind::MainAndOthers, 12, &[6667])
                .unwrap();
        assert_eq!(rm.len(), 3);
        assert_eq!(sm.len(), 1);
        assert_eq!(rm[0].width + 12 + rm[1].width, 2560);
        assert_eq!(rm[1].x, rm[2].x);
        assert_eq!(rm[1].height + 12 + rm[2].height, 1400);

        let (rg, sg, _) =
            compute_live_group_layout(area, 4, ArrangementKind::Grid, 12, &[5000]).unwrap();
        assert_eq!(rg.len(), 4);
        assert_eq!(sg.len(), 1);
        assert_eq!(rg[0].width + 12 + rg[1].width, 2560);
        assert_eq!(rg[2].width, rg[0].width);
        assert_eq!(rg[3].width, rg[1].width);
    }

    #[test]
    fn coactivate_enforces_80ms_recursion_guard() {
        let area = Rect::new(0, 40, 2560, 1400);
        let mut group = LiveGroup::new(
            1,
            DisplayId(1),
            area,
            ArrangementKind::Columns,
            12,
            vec![id(1), id(2)],
            Some(9),
            0,
        )
        .unwrap();

        assert_eq!(
            group.evaluate_coactivate(WindowId(99), 100),
            CoActivateDecision::NotMember
        );
        assert_eq!(
            group.evaluate_coactivate(WindowId(1), 100),
            CoActivateDecision::RaiseFollowers {
                leader: WindowId(1),
                followers: vec![WindowId(2)],
            }
        );
        // 50ms later -> suppressed by 80ms guard
        assert_eq!(
            group.evaluate_coactivate(WindowId(2), 150),
            CoActivateDecision::SuppressedByGuard
        );
        // 80ms later -> allowed
        assert_eq!(
            group.evaluate_coactivate(WindowId(2), 180),
            CoActivateDecision::RaiseFollowers {
                leader: WindowId(2),
                followers: vec![WindowId(1)],
            }
        );
    }

    #[test]
    fn drift_detection_suppresses_self_ops_and_catches_manual_drag() {
        let area = Rect::new(0, 40, 2560, 1400);
        let group = LiveGroup::new(
            1,
            DisplayId(1),
            area,
            ArrangementKind::Columns,
            12,
            vec![id(1), id(2)],
            None,
            1000,
        )
        .unwrap();

        let moved = vec![
            (WindowId(1), Rect::new(500, 40, 1274, 1400)),
            (WindowId(2), group.member_bounds[1]),
        ];
        // Within 200ms of self-op -> suppressed
        assert!(!group.detect_drift(&moved, 1150));
        // After 200ms -> detected
        assert!(group.detect_drift(&moved, 1250));
    }

    #[test]
    fn resize_swap_and_actual_bounds_reconcile() {
        let area = Rect::new(0, 40, 2560, 1400);
        let mut group = LiveGroup::new(
            1,
            DisplayId(1),
            area,
            ArrangementKind::Columns,
            12,
            vec![id(1), id(2)],
            Some(1),
            0,
        )
        .unwrap();

        // Drag near 67% detent
        let rects = group.resize_seam(0, 6600, 100).unwrap().to_vec();
        assert_eq!(group.split_bps[0], DETENT_67_BPS);
        assert_eq!(rects[0].width + 12 + rects[1].width, 2560);

        // Swap keeps split_bps and flips member order
        group.swap_members(300).unwrap();
        assert_eq!(group.member_ids(), vec![WindowId(2), WindowId(1)]);
        assert_eq!(group.split_bps[0], DETENT_67_BPS);

        // Simulate app clamping left pane to 900px
        group.reconcile_actual_bounds(&[
            Rect::new(0, 40, 900, 1400),
            Rect::new(912, 40, 1648, 1400),
        ]);
        assert_eq!(group.seams[0].x, 906);
        assert_eq!(group.seams[0].left_width, 900);
    }

    #[test]
    fn sync_scroll_whitelist_allows_only_empirically_verified_apps() {
        assert_eq!(
            sync_scroll_strategy_for("chrome", "Chrome_WidgetWin_1"),
            Some(SyncScrollStrategy::ChildAtCenter)
        );
        assert_eq!(
            sync_scroll_strategy_for("msedge.exe", "Chrome_WidgetWin_1"),
            Some(SyncScrollStrategy::ChildAtCenter)
        );
        assert_eq!(sync_scroll_strategy_for("notepad", "Notepad"), None);
        assert_eq!(sync_scroll_strategy_for("WINWORD", "OpusApp"), None);
        assert_eq!(sync_scroll_strategy_for("EXCEL", "XLMAIN"), None);
        assert_eq!(
            sync_scroll_strategy_for("Acrobat", "AcrobatSDIWindow"),
            None
        );
    }
}
