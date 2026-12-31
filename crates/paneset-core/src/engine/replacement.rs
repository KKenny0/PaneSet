use super::{
    EngineError, PaneSetEngine, PlannedUndo, WindowOp, WindowOpResult, before_drag, restore_op,
    snapshot_of,
};
use crate::live_group::evaluate_sync_scroll_eligibility;
use crate::{LiveGroup, WindowIndex, validate_min_size};
use paneset_protocol::{
    OperationReport, PreDragSnapshot, Rect, SnapshotEntry, WindowId, WindowIdentity, WindowInfo,
    WindowOutcome, WindowStateSnapshot,
};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct PlannedReplacement {
    pub ops: [WindowOp; 2],
    before: [WindowStateSnapshot; 2],
    next: LiveGroup,
    origin: u64,
    undo_id: Option<u64>,
    sync_scroll_before: bool,
    pub instances: BTreeMap<WindowId, u64>,
}

fn invalid(message: &str) -> EngineError {
    EngineError::Validation(message.into())
}

fn available(index: &WindowIndex, id: WindowId) -> Result<&WindowInfo, EngineError> {
    index
        .window(id)
        .filter(|w| !w.minimized && !w.elevated && !w.hidden_by_paneset)
        .filter(|w| index.display(w.display_id).is_some())
        .ok_or_else(|| invalid("窗口已关闭、隐藏、最小化或权限受限。"))
}

fn valid_rect(r: Rect) -> bool {
    r.width > 0 && r.height > 0 && r.right() <= i32::MAX as i64 && r.bottom() <= i32::MAX as i64
}

pub(super) fn valid_snapshot(index: &WindowIndex, snap: &WindowStateSnapshot) -> bool {
    valid_rect(snap.bounds)
        && snap.normal_bounds.is_none_or(valid_rect)
        && index.display(snap.display_id).is_some_and(|d| {
            (snap.bounds.x as i64) < d.bounds.right()
                && (snap.bounds.y as i64) < d.bounds.bottom()
                && snap.bounds.right() > d.bounds.x as i64
                && snap.bounds.bottom() > d.bounds.y as i64
        })
}

fn check_group(index: &WindowIndex, group: &LiveGroup) -> Result<(), EngineError> {
    if index.display(group.display_id).map(|d| d.work_area) != Some(group.work_area) {
        return Err(invalid("活组所在的显示器或工作区域已变化。"));
    }
    for (member, bounds) in group.members.iter().zip(&group.member_bounds) {
        let win = available(index, member.id)?;
        if win.identity != *member
            || win.display_id != group.display_id
            || win.maximized
            || win.bounds != *bounds
        {
            return Err(invalid("活组成员身份或位置已变化，请刷新后再试。"));
        }
    }
    Ok(())
}

impl PaneSetEngine {
    pub fn plan_live_group_replace(
        &self,
        group_id: u64,
        target_id: WindowId,
        window_id: WindowId,
        pre_drag: Option<PreDragSnapshot>,
    ) -> Result<PlannedReplacement, EngineError> {
        let group = self
            .live_group
            .as_ref()
            .filter(|g| g.id == group_id)
            .ok_or_else(|| invalid("原活组已失效。"))?;
        self.plan_replacement(group, target_id, window_id, pre_drag, None)
    }

    fn plan_replacement(
        &self,
        group: &LiveGroup,
        target_id: WindowId,
        window_id: WindowId,
        pre_drag: Option<PreDragSnapshot>,
        undo: Option<&SnapshotEntry>,
    ) -> Result<PlannedReplacement, EngineError> {
        let slot = group
            .members
            .iter()
            .position(|m| m.id == target_id)
            .ok_or_else(|| invalid("目标窗口不属于当前活组。"))?;
        if group.contains(window_id) {
            return Err(invalid("换入窗口已在当前活组中。"));
        }
        check_group(&self.index, group)?;
        let old = available(&self.index, target_id)?;
        let new = available(&self.index, window_id)?;
        let origin = group
            .origin_snapshot_id
            .ok_or_else(|| invalid("缺少活组原始快照。"))?;
        let original = self
            .snapshots
            .group_origin(origin)
            .map_err(|e| EngineError::Validation(e.to_string()))?;
        let displaced = original
            .windows
            .iter()
            .find(|w| w.identity == old.identity)
            .ok_or_else(|| invalid("目标窗口与原始快照不符。"))?;
        let incoming = before_drag(new, pre_drag);
        if !valid_snapshot(&self.index, displaced) || !valid_snapshot(&self.index, &incoming) {
            return Err(invalid("窗口原始位置或所在屏幕不可用。"));
        }
        let mut next = group.clone();
        next.members[slot] = new.identity.clone();
        next.sync_scroll = undo
            .and_then(|entry| entry.sync_scroll_before)
            .unwrap_or(group.sync_scroll);
        if next.sync_scroll {
            let members = next
                .members
                .iter()
                .map(|m| available(&self.index, m.id))
                .collect::<Result<Vec<_>, _>>()?;
            if !evaluate_sync_scroll_eligibility(&members).0 {
                if undo.is_none() {
                    return Err(invalid("换入窗口不支持当前活组的同步滚动。"));
                }
                next.sync_scroll = false;
            }
        }
        validate_min_size(&[old.bounds])?;
        let place = WindowOp {
            window_id,
            pid: new.identity.pid,
            target_bounds: old.bounds,
            current_bounds: new.bounds,
            normal_bounds: new.normal_bounds,
            source_display: new.display_id,
            target_display: group.display_id,
            unmaximize: new.maximized,
            restore_maximized: false,
            raise: true,
        };
        Ok(PlannedReplacement {
            ops: [restore_op(old, displaced), place],
            before: [snapshot_of(old), incoming],
            next,
            origin,
            undo_id: undo.map(|e| e.id),
            sync_scroll_before: group.sync_scroll,
            instances: [&old.identity, &new.identity]
                .into_iter()
                .filter_map(|id| {
                    self.snapshots
                        .instance_for(origin, id)
                        .map(|token| (id.id, token))
                })
                .collect(),
        })
    }

    pub(super) fn plan_replace_undo(
        &self,
        group: &LiveGroup,
        entry: &SnapshotEntry,
    ) -> Result<PlannedUndo, EngineError> {
        let [old, new] = entry.windows.as_slice() else {
            return Err(invalid("换窗快照不完整。"));
        };
        if !self.index.identity_matches(&old.identity)
            || !self.index.identity_matches(&new.identity)
        {
            return Err(invalid("换窗后窗口已关闭或重建，无法撤销换窗。"));
        }
        let replacement =
            self.plan_replacement(group, new.identity.id, old.identity.id, None, Some(entry))?;
        Ok(PlannedUndo {
            entry: entry.clone(),
            ops: replacement.ops.to_vec(),
            skipped: Vec::new(),
            replacement: Some(Box::new(replacement)),
        })
    }

    pub fn commit_live_group_replace(
        &mut self,
        plan: &PlannedReplacement,
        results: &[WindowOpResult],
    ) -> OperationReport {
        let result = self.finish_replacement(plan, results);
        let notice = match &result {
            Ok(Some(_)) => "已原位换窗。".into(),
            Ok(None) => "已撤销换窗。".into(),
            Err(error) => error.to_string(),
        };
        OperationReport {
            outcomes: plan
                .before
                .iter()
                .map(|w| WindowOutcome {
                    window_id: w.identity.id,
                    title: w.title.clone(),
                    success: result.is_ok(),
                    message: notice.clone(),
                })
                .collect(),
            snapshot_id: result.ok().flatten(),
            notice,
        }
    }

    fn finish_replacement(
        &mut self,
        plan: &PlannedReplacement,
        results: &[WindowOpResult],
    ) -> Result<Option<u64>, EngineError> {
        if !self.live_group.as_ref().is_some_and(|g| {
            g.id == plan.next.id
                && g.origin_snapshot_id == Some(plan.origin)
                && g.members.contains(&plan.before[0].identity)
        }) {
            return Err(invalid("活组已变化。"));
        }
        for (op, before) in plan.ops.iter().zip(&plan.before) {
            let live = available(&self.index, op.window_id)?;
            if !results
                .iter()
                .any(|r| r.window_id == op.window_id && r.success && !r.elevated)
            {
                return Err(invalid("未能完成两扇窗口的位置调整。"));
            }
            if live.identity != before.identity || !op.matches_placement(live) {
                return Err(invalid("窗口身份或实际位置与换窗计划不符。"));
            }
        }
        check_group(&self.index, &plan.next)?;
        let snapshot_id = if let Some(id) = plan.undo_id {
            if self.snapshots.peek().map(|e| e.id) != Some(id) {
                return Err(invalid("撤销记录已变化。"));
            }
            self.snapshots
                .pop()
                .map_err(|e| EngineError::Validation(e.to_string()))?;
            None
        } else {
            Some(
                self.snapshots
                    .push_replacement(
                        plan.origin,
                        plan.before.clone(),
                        plan.instances.clone(),
                        plan.sync_scroll_before,
                    )
                    .map_err(|e| EngineError::Validation(e.to_string()))?,
            )
        };
        self.live_group = Some(plan.next.clone());
        Ok(snapshot_id)
    }
}

impl WindowOp {
    pub fn verified(&self, index: &WindowIndex, identity: &WindowIdentity) -> bool {
        self.window_id == identity.id
            && index.identity_matches(identity)
            && index
                .window(self.window_id)
                .is_some_and(|live| self.matches_placement(live))
    }

    fn matches_placement(&self, live: &WindowInfo) -> bool {
        live.identity.id == self.window_id
            && !live.minimized
            && !live.elevated
            && !live.hidden_by_paneset
            && live.bounds == self.target_bounds
            && live.display_id == self.target_display
            && live.maximized == self.restore_maximized
            && (!self.restore_maximized
                || self.normal_bounds.is_none()
                || self.normal_bounds == live.normal_bounds)
    }
}

impl PlannedReplacement {
    pub fn is_undo(&self) -> bool {
        self.undo_id.is_some()
    }

    pub fn rollback_checkpoint(
        &self,
        stack: &crate::SnapshotStack,
    ) -> Result<crate::SnapshotStack, crate::SnapshotError> {
        stack.rollback_checkpoint(self.origin, self.before.clone(), self.instances.clone())
    }

    pub fn original_group_intact(&self, engine: &PaneSetEngine) -> bool {
        engine
            .live_group
            .as_ref()
            .is_some_and(|g| g.id == self.next.id && check_group(&engine.index, g).is_ok())
    }

    pub fn mark_applied(&mut self, now_ms: u64) {
        self.next.last_self_op_at_ms = Some(now_ms);
        self.next.last_coactivate_at_ms = Some(now_ms);
    }

    pub fn identities(&self) -> impl Iterator<Item = &WindowIdentity> {
        self.before.iter().map(|w| &w.identity)
    }

    pub fn rollback_ops(&self, index: &WindowIndex) -> Vec<WindowOp> {
        self.before
            .iter()
            .filter_map(|snap| {
                let live = available(index, snap.identity.id).ok()?;
                if live.identity != snap.identity || !valid_snapshot(index, snap) {
                    return None;
                }
                Some(restore_op(live, snap))
            })
            .collect()
    }
}
