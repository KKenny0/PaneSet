use std::collections::HashSet;

use paneset_protocol::{
    ArrangementKind, DisplayArea, DisplayId, LiveGroupInfo, OperationReport, PreDragSnapshot, Rect,
    SnapshotEntry, SnapshotKind, WindowId, WindowInfo, WindowOutcome, WindowStateSnapshot,
    ZoneTemplate,
};
use thiserror::Error;

use crate::index::WindowIndex;
use crate::layout::{DEFAULT_GAP, LayoutError, arrange, validate_min_size, zones};
use crate::live_group::{CoActivateDecision, LiveGroup};
use crate::snapshots::SnapshotStack;

mod replacement;
pub use replacement::PlannedReplacement;

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("{0}")]
    Layout(#[from] LayoutError),
    #[error("{0}")]
    Validation(String),
}

/// Atomic platform window operation emitted by `PaneSetEngine`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowOp {
    pub window_id: WindowId,
    pub pid: u32,
    pub target_bounds: Rect,
    pub current_bounds: Rect,
    pub normal_bounds: Option<Rect>,
    pub source_display: DisplayId,
    pub target_display: DisplayId,
    pub unmaximize: bool,
    pub restore_maximized: bool,
    pub raise: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowOpResult {
    pub window_id: WindowId,
    pub success: bool,
    pub elevated: bool,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct PlannedBatch {
    pub label: String,
    pub kind: SnapshotKind,
    pub ops: Vec<WindowOp>,
    pub snapshots: Vec<WindowStateSnapshot>,
}

#[derive(Debug, Clone)]
pub struct PlannedUndo {
    pub entry: SnapshotEntry,
    pub ops: Vec<WindowOp>,
    pub skipped: Vec<WindowOutcome>,
    pub replacement: Option<Box<PlannedReplacement>>,
}

/// Pure coordinator combining `WindowIndex`, `SnapshotStack`, `LayoutEngine`, and `LiveGroup`.
pub struct PaneSetEngine {
    pub index: WindowIndex,
    pub snapshots: SnapshotStack,
    pub live_group: Option<LiveGroup>,
    next_live_group_id: u64,
}

impl PaneSetEngine {
    pub fn new(index: WindowIndex, snapshots: SnapshotStack) -> Self {
        Self {
            index,
            snapshots,
            live_group: None,
            next_live_group_id: 1,
        }
    }

    pub fn resolve_display(
        &self,
        display_id: Option<DisplayId>,
    ) -> Result<DisplayArea, EngineError> {
        if let Some(id) = display_id {
            return self.index.display(id).cloned().ok_or_else(|| {
                EngineError::Validation("指定的显示器不可用，请刷新显示器列表。".into())
            });
        }
        if let Some(fg) = self.index.foreground()
            && let Some(win) = self.index.window(fg)
            && let Some(display) = self.index.display(win.display_id)
        {
            return Ok(display.clone());
        }
        self.index
            .primary_display()
            .cloned()
            .ok_or_else(|| EngineError::Validation("未检测到可用显示器。".into()))
    }

    pub fn plan_arrange(
        &self,
        window_ids: &[WindowId],
        display_id: Option<DisplayId>,
        kind: ArrangementKind,
        gap: Option<i32>,
    ) -> Result<PlannedBatch, EngineError> {
        if window_ids.len() < 2 {
            return Err(EngineError::Validation("请选择至少两扇不同的窗口。".into()));
        }
        let unique: HashSet<WindowId> = window_ids.iter().copied().collect();
        if unique.len() != window_ids.len() {
            return Err(EngineError::Validation("窗口列表中存在重复窗口。".into()));
        }
        let display = self.resolve_display(display_id)?;
        let mut targets = Vec::with_capacity(window_ids.len());
        for &id in window_ids {
            let win = self.index.window(id).ok_or_else(|| {
                EngineError::Validation(format!("窗口 {} 已关闭或不可用，请刷新。", id.0))
            })?;
            if win.minimized {
                return Err(EngineError::Validation(format!(
                    "窗口「{}」处于最小化状态，暂不参与排布。",
                    win.title
                )));
            }
            targets.push(win.clone());
        }
        self.build_group_plan(
            &targets,
            &display,
            kind,
            gap.unwrap_or(DEFAULT_GAP),
            SnapshotKind::Arrange,
            format!("排布 {} 扇窗口", targets.len()),
        )
    }

    pub fn plan_mru(
        &self,
        count: usize,
        display_id: Option<DisplayId>,
        kind: ArrangementKind,
        gap: Option<i32>,
    ) -> Result<PlannedBatch, EngineError> {
        if count < 2 {
            return Err(EngineError::Validation(
                "MRU 对照至少需要 2 扇窗口。".into(),
            ));
        }
        let display = self.resolve_display(display_id)?;
        let targets = self.index.mru_targets(count, display_id);
        if targets.len() < 2 {
            return Err(EngineError::Validation(
                "当前可用窗口不足两扇，无法执行 MRU 对照。".into(),
            ));
        }
        self.build_group_plan(
            &targets,
            &display,
            kind,
            gap.unwrap_or(DEFAULT_GAP),
            SnapshotKind::MruPair,
            format!("MRU 对照（{} 扇）", targets.len()),
        )
    }

    pub fn current_screen(
        &self,
        foreground: Option<WindowId>,
        fallback_display: DisplayId,
    ) -> DisplayId {
        foreground
            .and_then(|id| self.index.window(id))
            .filter(|w| !w.elevated && !w.minimized && !w.hidden_by_paneset)
            .map(|w| w.display_id)
            .filter(|&id| self.index.display(id).is_some())
            .unwrap_or(fallback_display)
    }

    pub fn plan_screen(
        &self,
        display_id: Option<DisplayId>,
        kind: ArrangementKind,
        gap: Option<i32>,
    ) -> Result<PlannedBatch, EngineError> {
        let display = self.resolve_display(display_id)?;
        let targets = self.index.screen_targets(display.id);
        if targets.len() < 2 {
            return Err(EngineError::Validation(
                "本屏可用窗口不足两扇，未修改布局。".into(),
            ));
        }
        self.build_group_plan(
            &targets,
            &display,
            kind,
            gap.unwrap_or(DEFAULT_GAP),
            SnapshotKind::Arrange,
            format!("本屏全部排布（{} 扇）", targets.len()),
        )
    }

    pub fn plan_place(
        &self,
        window_id: WindowId,
        display_id: DisplayId,
        template: ZoneTemplate,
        zone_index: usize,
    ) -> Result<PlannedBatch, EngineError> {
        self.plan_place_with_options(window_id, display_id, template, zone_index, None, None)
    }

    pub fn plan_place_with_options(
        &self,
        window_id: WindowId,
        display_id: DisplayId,
        template: ZoneTemplate,
        zone_index: usize,
        gap: Option<i32>,
        pre_drag: Option<PreDragSnapshot>,
    ) -> Result<PlannedBatch, EngineError> {
        let display = self.resolve_display(Some(display_id))?;
        let win = self
            .index
            .window(window_id)
            .ok_or_else(|| EngineError::Validation("目标窗口已关闭或不可用。".into()))?;
        let rects = zones(display.work_area, template, gap.unwrap_or(DEFAULT_GAP))?;
        validate_min_size(&rects)?;
        let &target_rect = rects.get(zone_index).ok_or_else(|| {
            EngineError::Validation(format!("分区索引 {zone_index} 超出模板范围。"))
        })?;

        let snap = before_drag(win, pre_drag);
        let op = WindowOp {
            window_id: win.identity.id,
            pid: win.identity.pid,
            target_bounds: target_rect,
            current_bounds: win.bounds,
            normal_bounds: win.normal_bounds,
            source_display: win.display_id,
            target_display: display.id,
            unmaximize: win.maximized,
            restore_maximized: false,
            raise: true,
        };
        Ok(PlannedBatch {
            label: format!("单窗投放：{}", win.title),
            kind: SnapshotKind::SingleDrop,
            ops: vec![op],
            snapshots: vec![snap],
        })
    }

    pub fn commit_operation(
        &mut self,
        plan: PlannedBatch,
        results: &[WindowOpResult],
    ) -> OperationReport {
        let mut outcomes = Vec::with_capacity(plan.snapshots.len());
        let mut affected = Vec::new();
        let mut partial_drop = false;

        for snap in &plan.snapshots {
            let res = results.iter().find(|r| r.window_id == snap.identity.id);
            match res {
                Some(r) if r.success => {
                    affected.push(snap.clone());
                    outcomes.push(WindowOutcome {
                        window_id: snap.identity.id,
                        title: snap.title.clone(),
                        success: true,
                        message: if r.message.is_empty() {
                            "已排布".into()
                        } else {
                            r.message.clone()
                        },
                    });
                }
                Some(r) => {
                    let msg = if !r.elevated
                        && plan.kind == SnapshotKind::SingleDrop
                        && let [op] = plan.ops.as_slice()
                        && self.index.identity_matches(&snap.identity)
                        && let Some(now) = self.index.window(snap.identity.id)
                        && (now.bounds != op.current_bounds || now.maximized != op.unmaximize)
                    {
                        partial_drop = true;
                        affected.push(snap.clone());
                        r.message.clone()
                    } else if r.elevated {
                        "该窗口以管理员权限运行，PaneSet 无法移动它，已跳过。".into()
                    } else if r.message.is_empty() {
                        "窗口移动失败。".into()
                    } else {
                        r.message.clone()
                    };
                    outcomes.push(WindowOutcome {
                        window_id: snap.identity.id,
                        title: snap.title.clone(),
                        success: false,
                        message: msg,
                    });
                }
                None => outcomes.push(WindowOutcome {
                    window_id: snap.identity.id,
                    title: snap.title.clone(),
                    success: false,
                    message: "未收到窗口操作结果。".into(),
                }),
            }
        }

        let snapshot_id = if !affected.is_empty() {
            self.snapshots.push(plan.label, plan.kind, affected).ok()
        } else {
            None
        };

        let ok_count = outcomes.iter().filter(|o| o.success).count();
        let notice = if partial_drop && snapshot_id.is_some() {
            "窗口未按分区放置，可撤销本次移动。".into()
        } else if partial_drop {
            "窗口未按分区放置，未能保存本次移动的恢复记录。".into()
        } else if ok_count == outcomes.len() && ok_count > 0 {
            format!("已排布 {ok_count} 扇窗口，可用 undo 复原。")
        } else if ok_count > 0 {
            format!(
                "已排布 {ok_count}/{} 扇窗口，部分窗口受限已跳过。",
                outcomes.len()
            )
        } else {
            "没有窗口完成排布，原恢复栈保留。".into()
        };

        OperationReport {
            outcomes,
            snapshot_id,
            notice,
        }
    }

    pub fn plan_live_group_create(
        &self,
        window_ids: &[WindowId],
        display_id: Option<DisplayId>,
        kind: ArrangementKind,
        gap: Option<i32>,
    ) -> Result<(PlannedBatch, DisplayArea, i32), EngineError> {
        if window_ids.len() < 2 {
            return Err(EngineError::Validation(
                "建立活组至少需要两扇不同的窗口。".into(),
            ));
        }
        let unique: HashSet<WindowId> = window_ids.iter().copied().collect();
        if unique.len() != window_ids.len() {
            return Err(EngineError::Validation("窗口列表中存在重复窗口。".into()));
        }
        let display = self.resolve_display(display_id)?;
        let mut targets = Vec::with_capacity(window_ids.len());
        for &id in window_ids {
            let win = self.index.window(id).ok_or_else(|| {
                EngineError::Validation(format!("窗口 {} 已关闭或不可用，请刷新。", id.0))
            })?;
            if win.minimized {
                return Err(EngineError::Validation(format!(
                    "窗口「{}」处于最小化状态，暂不能加入活组。",
                    win.title
                )));
            }
            targets.push(win.clone());
        }
        let resolved_gap = gap.unwrap_or(DEFAULT_GAP);
        let plan = self.build_group_plan(
            &targets,
            &display,
            kind,
            resolved_gap,
            SnapshotKind::LiveGroup,
            format!("活组对照（{} 扇）", targets.len()),
        )?;
        Ok((plan, display, resolved_gap))
    }

    pub fn commit_live_group_create(
        &mut self,
        plan: PlannedBatch,
        results: &[WindowOpResult],
        display: &DisplayArea,
        kind: ArrangementKind,
        gap: i32,
        now_ms: u64,
    ) -> (OperationReport, Option<LiveGroupInfo>) {
        let mut succeeded_identities = Vec::new();
        for snap in &plan.snapshots {
            if results
                .iter()
                .any(|r| r.window_id == snap.identity.id && r.success)
            {
                succeeded_identities.push(snap.identity.clone());
            }
        }
        let mut report = self.commit_operation(plan, results);
        if succeeded_identities.len() >= 2 {
            let id = self.next_live_group_id;
            self.next_live_group_id = self.next_live_group_id.saturating_add(1);
            match LiveGroup::new(
                id,
                display.id,
                display.work_area,
                kind,
                gap,
                succeeded_identities,
                report.snapshot_id,
                now_ms,
            ) {
                Ok(group) => {
                    report.notice = format!(
                        "已建立 {} 扇窗口的活组，可拖动中缝联动缩放或一键解散复原。",
                        group.members.len()
                    );
                    self.live_group = Some(group);
                }
                Err(_) => {
                    self.live_group = None;
                }
            }
        } else {
            self.live_group = None;
        }
        let info = self.live_group_info();
        (report, info)
    }

    pub fn live_group_info(&self) -> Option<LiveGroupInfo> {
        let group = self.live_group.as_ref()?;
        let live_members: Vec<&WindowInfo> = group
            .members
            .iter()
            .filter_map(|m| self.index.window(m.id))
            .collect();
        Some(group.to_info(&live_members))
    }

    pub fn plan_live_group_resize(
        &mut self,
        seam_index: usize,
        ratio_bps: u16,
        now_ms: u64,
    ) -> Result<Vec<WindowOp>, EngineError> {
        let group = self
            .live_group
            .as_mut()
            .ok_or_else(|| EngineError::Validation("当前没有活跃的活组。".into()))?;
        let display_id = group.display_id;
        let rects = group.resize_seam(seam_index, ratio_bps, now_ms)?.to_vec();
        let mut ops = Vec::with_capacity(group.members.len());
        for (member, target_bounds) in group.members.iter().zip(rects) {
            let (current_bounds, normal_bounds, source_display) = self
                .index
                .window(member.id)
                .map(|w| (w.bounds, w.normal_bounds, w.display_id))
                .unwrap_or((target_bounds, None, display_id));
            ops.push(WindowOp {
                window_id: member.id,
                pid: member.pid,
                target_bounds,
                current_bounds,
                normal_bounds,
                source_display,
                target_display: display_id,
                unmaximize: false,
                restore_maximized: false,
                raise: false,
            });
        }
        Ok(ops)
    }

    pub fn reconcile_live_group_bounds(&mut self) {
        let Some(group) = self.live_group.as_mut() else {
            return;
        };
        let actual: Vec<Rect> = group
            .members
            .iter()
            .filter_map(|m| self.index.window(m.id).map(|w| w.bounds))
            .collect();
        if actual.len() == group.members.len() {
            group.reconcile_actual_bounds(&actual);
        }
    }

    pub fn plan_live_group_swap(&mut self, now_ms: u64) -> Result<Vec<WindowOp>, EngineError> {
        let group = self
            .live_group
            .as_mut()
            .ok_or_else(|| EngineError::Validation("当前没有活跃的活组。".into()))?;
        let display_id = group.display_id;
        let rects = group.swap_members(now_ms)?.to_vec();
        let mut ops = Vec::with_capacity(group.members.len());
        for (member, target_bounds) in group.members.iter().zip(rects) {
            let Some(live) = self.index.window(member.id) else {
                return Err(EngineError::Validation(
                    "活组中有成员窗口已关闭，无法互换位置。".into(),
                ));
            };
            ops.push(WindowOp {
                window_id: member.id,
                pid: member.pid,
                target_bounds,
                current_bounds: live.bounds,
                normal_bounds: live.normal_bounds,
                source_display: live.display_id,
                target_display: display_id,
                unmaximize: live.maximized,
                restore_maximized: false,
                raise: true,
            });
        }
        Ok(ops)
    }

    pub fn plan_live_group_dissolve(
        &mut self,
        restore: bool,
    ) -> Result<Option<PlannedUndo>, EngineError> {
        if restore
            && let Some(id) = self.live_group.as_ref().and_then(|g| g.origin_snapshot_id)
            && self.snapshots.needs_group_readback(id)
        {
            let entry = self
                .snapshots
                .group_origin(id)
                .map_err(|e| EngineError::Validation(e.to_string()))?;
            return Ok(Some(self.build_planned_undo(entry)));
        }
        let Some(group) = self.live_group.take() else {
            return Err(EngineError::Validation("当前没有活跃的活组。".into()));
        };
        let Some(id) = group.origin_snapshot_id.filter(|_| restore) else {
            return Ok(None);
        };
        self.snapshots
            .take_by_id(id)
            .map(|entry| entry.map(|entry| self.build_planned_undo(entry)))
            .map_err(|e| EngineError::Validation(e.to_string()))
    }

    pub fn set_live_group_sync_scroll(
        &mut self,
        enabled: bool,
    ) -> Result<LiveGroupInfo, EngineError> {
        let Some(group) = self.live_group.as_ref() else {
            return Err(EngineError::Validation("当前没有活跃的活组。".into()));
        };
        if enabled {
            let info = self.live_group_info().expect("active group");
            if !info.sync_scroll_eligible {
                return Err(EngineError::Validation(
                    info.sync_scroll_reason
                        .unwrap_or_else(|| "当前活组不支持同步滚动。".into()),
                ));
            }
        }
        let _ = group;
        if let Some(group) = self.live_group.as_mut() {
            group.sync_scroll = enabled;
        }
        Ok(self.live_group_info().expect("active group"))
    }

    pub fn evaluate_live_group_coactivate(
        &mut self,
        focused: WindowId,
        now_ms: u64,
    ) -> CoActivateDecision {
        let Some(group) = self.live_group.as_mut() else {
            return CoActivateDecision::NotMember;
        };
        group.evaluate_coactivate(focused, now_ms)
    }

    pub fn check_live_group_drift(&mut self, now_ms: u64) -> bool {
        let Some(group) = self.live_group.as_ref() else {
            return false;
        };
        let live: Vec<(WindowId, Rect)> = group
            .members
            .iter()
            .filter_map(|m| self.index.window(m.id).map(|w| (m.id, w.bounds)))
            .collect();
        if group.detect_drift(&live, now_ms) {
            self.live_group = None;
            true
        } else {
            false
        }
    }

    pub fn on_window_destroyed(&mut self, id: WindowId) -> bool {
        if self.live_group.as_ref().is_some_and(|g| g.contains(id)) {
            self.live_group = None;
            true
        } else {
            false
        }
    }

    pub fn on_displays_changed(&mut self) -> bool {
        if self.live_group.is_some() {
            self.live_group = None;
            true
        } else {
            false
        }
    }

    pub fn plan_undo(&mut self) -> Result<PlannedUndo, EngineError> {
        if let Some(entry) = self.snapshots.peek()
            && entry.replacement_of.is_some()
            && let Some(group) = self.live_group.as_ref()
            && group.origin_snapshot_id == entry.replacement_of
        {
            return self.plan_replace_undo(group, entry);
        }
        if let Some(entry) = self.snapshots.peek().filter(|e| e.requires_readback()) {
            return Ok(self.build_planned_undo(entry.clone()));
        }
        let entry = self
            .snapshots
            .pop()
            .map_err(|e| EngineError::Validation(e.to_string()))?
            .ok_or_else(|| EngineError::Validation("当前没有可恢复的历史快照。".into()))?;
        if self.live_group.as_ref().and_then(|g| g.origin_snapshot_id) == Some(entry.id) {
            self.live_group = None;
        }
        Ok(self.build_planned_undo(entry))
    }

    fn build_planned_undo(&self, entry: SnapshotEntry) -> PlannedUndo {
        let mut ops = Vec::new();
        let mut skipped = Vec::new();
        for snap in &entry.windows {
            if !self.index.identity_matches(&snap.identity) {
                skipped.push(WindowOutcome {
                    window_id: snap.identity.id,
                    title: snap.title.clone(),
                    success: false,
                    message: "窗口已关闭或身份发生变化，已跳过。".into(),
                });
                continue;
            }
            let live = self.index.window(snap.identity.id).expect("verified alive");
            if entry.requires_readback()
                && (live.elevated
                    || live.hidden_by_paneset
                    || live.minimized
                    || !replacement::valid_snapshot(&self.index, snap))
            {
                continue;
            }
            ops.push(restore_op(live, snap));
        }
        PlannedUndo {
            entry,
            ops,
            skipped,
            replacement: None,
        }
    }

    pub fn commit_undo(
        &mut self,
        planned: PlannedUndo,
        results: &[WindowOpResult],
    ) -> OperationReport {
        if let Some(replacement) = planned.replacement {
            return self.commit_live_group_replace(&replacement, results);
        }
        let checked = planned.entry.requires_readback();
        let mut outcomes = planned.skipped;
        let mut remaining = Vec::new();

        for snap in &planned.entry.windows {
            if outcomes.iter().any(|o| o.window_id == snap.identity.id) {
                continue;
            }
            let result = results.iter().find(|r| r.window_id == snap.identity.id);
            let verified = !checked
                || planned
                    .ops
                    .iter()
                    .any(|op| op.verified(&self.index, &snap.identity));
            match result {
                Some(r) if r.success && verified && (!checked || !r.elevated) => {
                    outcomes.push(WindowOutcome {
                        window_id: snap.identity.id,
                        title: snap.title.clone(),
                        success: true,
                        message: "已恢复".into(),
                    })
                }
                Some(r) => {
                    if checked || self.index.identity_matches(&snap.identity) {
                        remaining.push(snap.clone());
                    }
                    outcomes.push(WindowOutcome {
                        window_id: snap.identity.id,
                        title: snap.title.clone(),
                        success: false,
                        message: if r.success && !verified {
                            "实际位置与快照不符，记录已保留。".into()
                        } else if r.elevated {
                            "该窗口以管理员权限运行，PaneSet 无法恢复它，已跳过。".into()
                        } else {
                            r.message.clone()
                        },
                    });
                }
                None => {
                    if checked || self.index.identity_matches(&snap.identity) {
                        remaining.push(snap.clone());
                    }
                    outcomes.push(WindowOutcome {
                        window_id: snap.identity.id,
                        title: snap.title.clone(),
                        success: false,
                        message: "未能确认恢复结果，记录已保留。".into(),
                    });
                }
            }
        }

        if checked {
            let dissolving = self.live_group.as_ref().and_then(|g| g.origin_snapshot_id)
                == Some(planned.entry.id);
            let saved = self.snapshots.finish_restore(planned.entry, remaining);
            if dissolving {
                self.live_group = None;
            }
            if let Err(error) = saved {
                let notice = format!("恢复记录未能更新，已保留原快照。{error}");
                for outcome in &mut outcomes {
                    outcome.success = false;
                    outcome.message = notice.clone();
                }
                return OperationReport {
                    outcomes,
                    snapshot_id: None,
                    notice,
                };
            }
        } else if !remaining.is_empty() {
            let mut retry_entry = planned.entry;
            retry_entry.replacement_of = None;
            retry_entry.windows = remaining;
            let _ = self.snapshots.push_existing(retry_entry);
        }

        let ok_count = outcomes.iter().filter(|o| o.success).count();
        let notice = if ok_count == outcomes.len() && ok_count > 0 {
            format!("已恢复 {ok_count} 扇窗口至原位。")
        } else if ok_count > 0 {
            format!(
                "已恢复 {ok_count}/{} 扇窗口，其余失败项已保留可重试。",
                outcomes.len()
            )
        } else {
            "未能恢复任何窗口。".into()
        };

        OperationReport {
            outcomes,
            snapshot_id: None,
            notice,
        }
    }

    fn build_group_plan(
        &self,
        targets: &[WindowInfo],
        display: &DisplayArea,
        kind: ArrangementKind,
        gap: i32,
        snapshot_kind: SnapshotKind,
        label: String,
    ) -> Result<PlannedBatch, EngineError> {
        let rects = arrange(display.work_area, targets.len(), kind, gap)?;
        validate_min_size(&rects)?;

        let mut ops = Vec::with_capacity(targets.len());
        let mut snapshots = Vec::with_capacity(targets.len());
        for (win, rect) in targets.iter().zip(rects) {
            snapshots.push(snapshot_of(win));
            ops.push(WindowOp {
                window_id: win.identity.id,
                pid: win.identity.pid,
                target_bounds: rect,
                current_bounds: win.bounds,
                normal_bounds: win.normal_bounds,
                source_display: win.display_id,
                target_display: display.id,
                unmaximize: win.maximized,
                restore_maximized: false,
                raise: true,
            });
        }
        Ok(PlannedBatch {
            label,
            kind: snapshot_kind,
            ops,
            snapshots,
        })
    }
}

fn restore_op(live: &WindowInfo, snap: &WindowStateSnapshot) -> WindowOp {
    WindowOp {
        window_id: snap.identity.id,
        pid: snap.identity.pid,
        target_bounds: snap.bounds,
        current_bounds: live.bounds,
        normal_bounds: snap.normal_bounds,
        source_display: live.display_id,
        target_display: snap.display_id,
        unmaximize: live.maximized && (!snap.maximized || live.display_id != snap.display_id),
        restore_maximized: snap.maximized,
        raise: false,
    }
}

fn before_drag(win: &WindowInfo, pre_drag: Option<PreDragSnapshot>) -> WindowStateSnapshot {
    let mut snap = snapshot_of(win);
    if let Some(orig) = pre_drag {
        snap.bounds = orig.bounds;
        snap.normal_bounds = orig.normal_bounds;
        snap.display_id = orig.display_id;
        snap.maximized = orig.maximized;
    }
    snap
}

fn snapshot_of(win: &WindowInfo) -> WindowStateSnapshot {
    WindowStateSnapshot {
        identity: win.identity.clone(),
        title: win.title.clone(),
        bounds: win.bounds,
        normal_bounds: win.normal_bounds,
        display_id: win.display_id,
        maximized: win.maximized,
        was_hidden: win.hidden_by_paneset,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::IndexEvent;
    use paneset_protocol::WindowIdentity;

    fn setup_engine() -> PaneSetEngine {
        let mut index = WindowIndex::new();
        index.sync_displays(vec![DisplayArea {
            id: DisplayId(1),
            name: "显示器 1（主屏）".into(),
            work_area: Rect::new(0, 40, 2560, 1400),
            bounds: Rect::new(0, 0, 2560, 1440),
            scale_factor: 1.0,
            is_primary: true,
        }]);
        let make = |id: u64, title: &str, x: i32| WindowInfo {
            identity: WindowIdentity {
                id: WindowId(id),
                pid: id as u32 * 10,
                thread_id: 1,
                started_ticks: 1000,
                class_name: "Window".into(),
                generation: 0,
            },
            app_name: "App".into(),
            title: title.into(),
            bounds: Rect::new(x, 100, 900, 700),
            normal_bounds: None,
            display_id: DisplayId(1),
            maximized: false,
            minimized: false,
            elevated: false,
            hidden_by_paneset: false,
        };
        index.sync_windows(
            vec![
                make(1, "Contract A", 100),
                make(2, "Contract B", 300),
                make(3, "Excel", 500),
            ],
            Some(WindowId(1)),
        );
        index.apply_event(IndexEvent::FocusChanged(WindowId(3)));
        PaneSetEngine::new(index, SnapshotStack::in_memory(16))
    }

    #[test]
    fn current_screen_uses_only_the_fresh_eligible_foreground() {
        let mut engine = setup_engine();
        let primary = engine.index.primary_display().unwrap().clone();
        let cursor = DisplayId(2);
        let second = DisplayArea {
            id: cursor,
            is_primary: false,
            ..primary.clone()
        };
        engine.index.sync_displays(vec![primary, second]);

        let id = WindowId(3);
        let win = engine.index.window(id).unwrap().clone();
        assert_eq!(engine.current_screen(Some(id), cursor), DisplayId(1));
        assert_eq!(engine.current_screen(None, cursor), cursor);

        for (elevated, minimized, hidden_by_paneset) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            engine
                .index
                .apply_event(IndexEvent::WindowUpserted(WindowInfo {
                    elevated,
                    minimized,
                    hidden_by_paneset,
                    ..win.clone()
                }));
            assert_eq!(engine.current_screen(Some(id), cursor), cursor);
        }
        engine.index.apply_event(IndexEvent::WindowDestroyed(id));
        assert_eq!(engine.current_screen(Some(id), cursor), cursor);
    }

    #[test]
    fn mru_arrange_and_multi_step_undo() {
        let mut engine = setup_engine();
        let plan = engine
            .plan_mru(2, None, ArrangementKind::Columns, None)
            .expect("mru plan");
        assert_eq!(plan.ops.len(), 2);
        assert_eq!(plan.ops[0].window_id, WindowId(3));
        assert_eq!(plan.ops[1].window_id, WindowId(1));

        let results: Vec<WindowOpResult> = plan
            .ops
            .iter()
            .map(|op| WindowOpResult {
                window_id: op.window_id,
                success: true,
                elevated: false,
                message: "已排布".into(),
            })
            .collect();
        let report = engine.commit_operation(plan, &results);
        assert!(report.all_succeeded());
        assert_eq!(engine.snapshots.len(), 1);

        // Second single-window drop pushes onto stack without overwriting MRU snapshot
        let drop_plan = engine
            .plan_place(WindowId(2), DisplayId(1), ZoneTemplate::MainAndSide, 0)
            .unwrap();
        let drop_report = engine.commit_operation(
            drop_plan,
            &[WindowOpResult {
                window_id: WindowId(2),
                success: true,
                elevated: false,
                message: "已投放".into(),
            }],
        );
        assert!(drop_report.all_succeeded());
        assert_eq!(engine.snapshots.len(), 2);

        // Undo 1 restores single drop, Undo 2 restores MRU pair
        let u1 = engine.plan_undo().unwrap();
        assert_eq!(u1.ops.len(), 1);
        assert_eq!(u1.ops[0].window_id, WindowId(2));
        engine.commit_undo(
            u1,
            &[WindowOpResult {
                window_id: WindowId(2),
                success: true,
                elevated: false,
                message: "已恢复".into(),
            }],
        );
        assert_eq!(engine.snapshots.len(), 1);

        let u2 = engine.plan_undo().unwrap();
        assert_eq!(u2.ops.len(), 2);
    }

    #[test]
    fn undo_skips_closed_window_and_retains_failed_window() {
        let mut engine = setup_engine();
        let plan = engine
            .plan_arrange(
                &[WindowId(1), WindowId(2)],
                None,
                ArrangementKind::Columns,
                None,
            )
            .unwrap();
        engine.commit_operation(
            plan,
            &[
                WindowOpResult {
                    window_id: WindowId(1),
                    success: true,
                    elevated: false,
                    message: "".into(),
                },
                WindowOpResult {
                    window_id: WindowId(2),
                    success: true,
                    elevated: false,
                    message: "".into(),
                },
            ],
        );

        // Close window 1 before undo; simulate elevated failure on window 2
        engine
            .index
            .apply_event(IndexEvent::WindowDestroyed(WindowId(1)));
        let undo = engine.plan_undo().unwrap();
        assert_eq!(undo.skipped.len(), 1);
        assert_eq!(undo.ops.len(), 1);
        assert_eq!(undo.ops[0].window_id, WindowId(2));

        let report = engine.commit_undo(
            undo,
            &[WindowOpResult {
                window_id: WindowId(2),
                success: false,
                elevated: true,
                message: "access denied".into(),
            }],
        );
        assert!(!report.all_succeeded());
        assert!(
            report
                .outcomes
                .iter()
                .any(|o| o.message.contains("管理员权限"))
        );
        // Failed alive window retained on stack for retry
        assert_eq!(engine.snapshots.len(), 1);
    }

    #[test]
    fn live_group_lifecycle_swap_dissolve_and_undo_coupling() {
        let mut engine = setup_engine();
        let (plan, display, gap) = engine
            .plan_live_group_create(
                &[WindowId(1), WindowId(2)],
                None,
                ArrangementKind::Columns,
                None,
            )
            .unwrap();
        let results: Vec<WindowOpResult> = plan
            .ops
            .iter()
            .map(|op| WindowOpResult {
                window_id: op.window_id,
                success: true,
                elevated: false,
                message: "已排布".into(),
            })
            .collect();
        let (report, info) = engine.commit_live_group_create(
            plan,
            &results,
            &display,
            ArrangementKind::Columns,
            gap,
            100,
        );
        assert!(report.all_succeeded());
        let info = info.expect("live group active");
        assert_eq!(info.member_ids, vec![WindowId(1), WindowId(2)]);
        assert_eq!(info.seams.len(), 1);
        assert_eq!(engine.snapshots.len(), 1);

        // Resize seam to 67% detent
        let resize_ops = engine.plan_live_group_resize(0, 6650, 200).unwrap();
        assert_eq!(resize_ops.len(), 2);
        assert_eq!(
            engine.live_group_info().unwrap().seams[0].ratio_bps,
            crate::DETENT_67_BPS
        );

        // Swap rotates member order
        let swap_ops = engine.plan_live_group_swap(300).unwrap();
        assert_eq!(swap_ops[0].window_id, WindowId(2));
        assert_eq!(swap_ops[1].window_id, WindowId(1));

        // Dissolve with restore pops the origin snapshot
        let undo = engine
            .plan_live_group_dissolve(true)
            .unwrap()
            .expect("origin snapshot");
        assert!(engine.live_group.is_none());
        assert_eq!(undo.ops.len(), 2);
        assert!(engine.snapshots.is_empty());

        // Re-create and verify global Undo also dissolves active LiveGroup
        let (plan2, display2, gap2) = engine
            .plan_live_group_create(
                &[WindowId(1), WindowId(3)],
                None,
                ArrangementKind::Columns,
                None,
            )
            .unwrap();
        let res2: Vec<WindowOpResult> = plan2
            .ops
            .iter()
            .map(|op| WindowOpResult {
                window_id: op.window_id,
                success: true,
                elevated: false,
                message: "".into(),
            })
            .collect();
        engine.commit_live_group_create(
            plan2,
            &res2,
            &display2,
            ArrangementKind::Columns,
            gap2,
            400,
        );
        assert!(engine.live_group.is_some());
        let _ = engine.plan_undo().unwrap();
        assert!(engine.live_group.is_none());
    }

    #[test]
    fn live_group_auto_dissolves_on_member_destroy() {
        let mut engine = setup_engine();
        let (plan, display, gap) = engine
            .plan_live_group_create(
                &[WindowId(1), WindowId(2)],
                None,
                ArrangementKind::Columns,
                None,
            )
            .unwrap();
        let res: Vec<WindowOpResult> = plan
            .ops
            .iter()
            .map(|op| WindowOpResult {
                window_id: op.window_id,
                success: true,
                elevated: false,
                message: "".into(),
            })
            .collect();
        engine.commit_live_group_create(plan, &res, &display, ArrangementKind::Columns, gap, 100);
        assert!(engine.on_window_destroyed(WindowId(2)));
        assert!(engine.live_group.is_none());
    }
}
