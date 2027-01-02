use super::{DaemonState, err};
use paneset_core::WindowIndex;
use paneset_core::engine::{PlannedReplacement, PlannedUndo};
use paneset_platform::PlatformDriver;
use paneset_protocol::{ErrorPayload, OperationReport, ReplacementGuard, WindowId};
use std::collections::BTreeMap;

fn failure(message: String) -> ErrorPayload {
    err("live-group-replace-failed", message)
}

fn matches_instance(
    driver: &dyn PlatformDriver,
    index: &WindowIndex,
    instances: &BTreeMap<WindowId, u64>,
    id: WindowId,
) -> bool {
    let Some(token) = instances.get(&id) else {
        return true;
    };
    if !driver.supports_window_instances() {
        return false;
    }
    index
        .window(id)
        .is_some_and(|live| driver.window_instance_matches(&live.identity, *token))
}

fn bind_instances(
    driver: &dyn PlatformDriver,
    plan: &mut PlannedReplacement,
    guard: Option<ReplacementGuard>,
) -> Result<(), ErrorPayload> {
    if driver.supports_window_instances() {
        let [displaced, source] = &plan.ops;
        if let Some(guard) = guard {
            if displaced.current_bounds != guard.target_bounds {
                return Err(failure("目标位置已改变，已取消换窗。".into()));
            }
            for (id, token) in [
                (displaced.window_id, guard.target_instance),
                (source.window_id, guard.source_instance),
            ] {
                if plan
                    .instances
                    .insert(id, token)
                    .is_some_and(|original| original != token)
                {
                    return Err(failure("窗口实例已改变，已取消换窗。".into()));
                }
            }
        }
        if plan.is_undo()
            && !plan
                .identities()
                .all(|id| plan.instances.contains_key(&id.id))
        {
            return Err(failure("换窗快照缺少窗口实例标记，无法安全撤销。".into()));
        }
        let mut instances = std::mem::take(&mut plan.instances);
        for identity in plan.identities() {
            if let std::collections::btree_map::Entry::Vacant(slot) = instances.entry(identity.id) {
                slot.insert(driver.bind_window_instance(identity).map_err(failure)?);
            }
        }
        plan.instances = instances;
    } else if guard.is_some() || !plan.instances.is_empty() {
        return Err(failure("此平台尚未支持窗口身份核验。".into()));
    }
    Ok(())
}

impl DaemonState {
    pub(super) fn apply_checked_restore(
        &mut self,
        plan: PlannedUndo,
    ) -> Result<OperationReport, ErrorPayload> {
        if self.driver.supports_window_instances()
            && plan.entry.replacement_of.is_some()
            && let Some(instances) = &plan.entry.instances
            && plan
                .entry
                .windows
                .iter()
                .any(|w| !instances.contains_key(&w.identity.id))
        {
            return Err(err(
                "undo-failed",
                "换窗快照缺少窗口实例标记，无法安全恢复。".into(),
            ));
        }
        let matches = |driver: &dyn PlatformDriver, index: &WindowIndex, id| {
            plan.entry
                .instances
                .as_ref()
                .is_none_or(|tokens| matches_instance(driver, index, tokens, id))
        };
        if plan
            .ops
            .iter()
            .any(|op| !matches(self.driver.as_ref(), &self.engine.index, op.window_id))
        {
            return Err(err(
                "undo-failed",
                "恢复窗口实例已改变，已取消操作并保留快照。".into(),
            ));
        }
        let mut results = self.driver.apply_batch(&plan.ops);
        if self
            .refresh_checked()
            .or_else(|_| self.refresh_checked())
            .is_err()
        {
            results.clear();
        } else {
            results.retain(|r| matches(self.driver.as_ref(), &self.engine.index, r.window_id));
        }
        Ok(self.engine.commit_undo(plan, &results))
    }

    fn rollback_replacement(&mut self, plan: &PlannedReplacement) -> Vec<WindowId> {
        let mut rollback = plan.rollback_ops(&self.engine.index);
        rollback.retain(|op| {
            matches_instance(
                self.driver.as_ref(),
                &self.engine.index,
                &plan.instances,
                op.window_id,
            )
        });
        let results = self.driver.apply_batch(&rollback);
        if self.refresh_checked().is_err() {
            return Vec::new();
        }
        let index = &self.engine.index;
        let driver = self.driver.as_ref();
        rollback
            .iter()
            .filter(|op| {
                matches_instance(driver, index, &plan.instances, op.window_id)
                    && plan
                        .identities()
                        .any(|identity| op.verified(index, identity))
                    && results
                        .iter()
                        .any(|r| r.window_id == op.window_id && r.success && !r.elevated)
            })
            .map(|op| op.window_id)
            .collect()
    }

    pub(super) fn apply_replacement(
        &mut self,
        mut plan: PlannedReplacement,
        guard: Option<ReplacementGuard>,
    ) -> Result<OperationReport, ErrorPayload> {
        bind_instances(self.driver.as_ref(), &mut plan, guard)?;
        let matches =
            |driver: &dyn PlatformDriver, index: &WindowIndex, plan: &PlannedReplacement| {
                plan.identities().all(|identity| {
                    index.identity_matches(identity)
                        && matches_instance(driver, index, &plan.instances, identity.id)
                })
            };
        if !matches(self.driver.as_ref(), &self.engine.index, &plan) {
            return Err(failure("窗口已关闭或重建。".into()));
        }
        let checkpoint = plan
            .rollback_checkpoint(&self.engine.snapshots)
            .map_err(|e| failure(e.to_string()))?;
        if !matches(self.driver.as_ref(), &self.engine.index, &plan) {
            self.engine
                .snapshots
                .persist()
                .map_err(|e| failure(e.to_string()))?;
            return Err(failure("窗口已关闭或重建。".into()));
        }
        let results = self.driver.apply_batch(&plan.ops);
        let readback = self.refresh_checked();
        let error = match &readback {
            Err(e) => e.message.clone(),
            Ok(_) if !matches(self.driver.as_ref(), &self.engine.index, &plan) => {
                "窗口已关闭或重建。".into()
            }
            Ok(_) => {
                plan.mark_applied(self.now_ms());
                let report = self.engine.commit_live_group_replace(&plan, &results);
                if report.all_succeeded() {
                    return Ok(report);
                }
                report.notice
            }
        };
        let restored = if readback.is_ok() || self.refresh_checked().is_ok() {
            self.rollback_replacement(&plan)
        } else {
            Vec::new()
        };
        if restored.len() == plan.ops.len() {
            if !plan.original_group_intact(&self.engine) {
                self.engine.live_group = None;
            }
            self.engine
                .snapshots
                .persist()
                .map_err(|e| failure(format!("{error}已回退，未能清除恢复记录。{e}")))?;
            return Err(failure(format!("{error}已回退换窗。")));
        }
        self.engine.live_group = None;
        self.engine.snapshots = checkpoint;
        self.engine
            .snapshots
            .retain_unrestored(&restored)
            .map_err(|e| failure(format!("{error}未能完成回退，已保留双窗恢复记录。{e}")))?;
        Err(failure(format!(
            "{error}未能完整回退，已保留未恢复窗口的快照，请重试撤销。"
        )))
    }
}
