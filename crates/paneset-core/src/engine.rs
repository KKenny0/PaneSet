use std::collections::HashSet;

use paneset_protocol::{
    ArrangementKind, DisplayArea, DisplayId, OperationReport, PreDragSnapshot, Rect, SnapshotEntry,
    SnapshotKind, WindowId, WindowInfo, WindowOutcome, WindowStateSnapshot, ZoneTemplate,
};
use thiserror::Error;

use crate::index::WindowIndex;
use crate::layout::{DEFAULT_GAP, LayoutError, arrange, validate_min_size, zones};
use crate::snapshots::SnapshotStack;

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
}

/// Pure coordinator combining `WindowIndex`, `SnapshotStack`, and `LayoutEngine`.
pub struct PaneSetEngine {
    pub index: WindowIndex,
    pub snapshots: SnapshotStack,
}

impl PaneSetEngine {
    pub fn new(index: WindowIndex, snapshots: SnapshotStack) -> Self {
        Self { index, snapshots }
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
            DEFAULT_GAP,
            SnapshotKind::MruPair,
            format!("MRU 对照（{} 扇）", targets.len()),
        )
    }

    pub fn plan_screen(
        &self,
        display_id: Option<DisplayId>,
        kind: ArrangementKind,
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
            DEFAULT_GAP,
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

        let mut snap = snapshot_of(win);
        if let Some(orig) = pre_drag {
            snap.bounds = orig.bounds;
            snap.normal_bounds = orig.normal_bounds;
            snap.display_id = orig.display_id;
            snap.maximized = orig.maximized;
        }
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
                    let msg = if r.elevated {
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
        let notice = if ok_count == outcomes.len() && ok_count > 0 {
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

    pub fn plan_undo(&mut self) -> Result<PlannedUndo, EngineError> {
        let entry = self
            .snapshots
            .pop()
            .map_err(|e| EngineError::Validation(e.to_string()))?
            .ok_or_else(|| EngineError::Validation("当前没有可恢复的历史快照。".into()))?;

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
            ops.push(WindowOp {
                window_id: snap.identity.id,
                pid: snap.identity.pid,
                target_bounds: snap.bounds,
                current_bounds: live.bounds,
                normal_bounds: snap.normal_bounds,
                source_display: live.display_id,
                target_display: snap.display_id,
                unmaximize: live.maximized
                    && (!snap.maximized || live.display_id != snap.display_id),
                restore_maximized: snap.maximized,
                raise: false,
            });
        }
        Ok(PlannedUndo {
            entry,
            ops,
            skipped,
        })
    }

    pub fn commit_undo(
        &mut self,
        planned: PlannedUndo,
        results: &[WindowOpResult],
    ) -> OperationReport {
        let mut outcomes = planned.skipped;
        let mut remaining = Vec::new();

        for snap in &planned.entry.windows {
            if outcomes.iter().any(|o| o.window_id == snap.identity.id) {
                continue;
            }
            match results.iter().find(|r| r.window_id == snap.identity.id) {
                Some(r) if r.success => outcomes.push(WindowOutcome {
                    window_id: snap.identity.id,
                    title: snap.title.clone(),
                    success: true,
                    message: "已恢复".into(),
                }),
                Some(r) => {
                    if self.index.identity_matches(&snap.identity) {
                        remaining.push(snap.clone());
                    }
                    outcomes.push(WindowOutcome {
                        window_id: snap.identity.id,
                        title: snap.title.clone(),
                        success: false,
                        message: if r.elevated {
                            "该窗口以管理员权限运行，PaneSet 无法恢复它，已跳过。".into()
                        } else {
                            r.message.clone()
                        },
                    });
                }
                None => {
                    if self.index.identity_matches(&snap.identity) {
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

        if !remaining.is_empty() {
            let mut retry_entry = planned.entry;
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
    fn mru_arrange_and_multi_step_undo() {
        let mut engine = setup_engine();
        let plan = engine
            .plan_mru(2, None, ArrangementKind::Columns)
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
}
