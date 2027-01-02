use super::{DaemonState, err};
use paneset_protocol::{
    ArrangementKind, DisplayId, ErrorPayload, ResponsePayload, ReviewBundle, ReviewWindow,
    WindowId, WindowInfo,
};

fn available(window: &WindowInfo) -> bool {
    !window.elevated && !window.minimized && !window.hidden_by_paneset
}

fn validate_gap(gap: Option<i32>) -> Result<(), ErrorPayload> {
    if gap.is_some_and(|g| !(0..=256).contains(&g)) {
        return Err(err("review-invalid", "审阅布局间距超出范围".into()));
    }
    Ok(())
}

impl DaemonState {
    fn review_version(&self) -> u32 {
        if self.driver.supports_window_instances() {
            2
        } else {
            1
        }
    }

    pub(super) fn prepare_review(
        &mut self,
        ids: &[WindowId],
        display_id: Option<DisplayId>,
        layout: ArrangementKind,
        gap: Option<i32>,
    ) -> Result<ResponsePayload, ErrorPayload> {
        validate_gap(gap)?;
        self.refresh_checked()?;
        let index = &self.engine.index;
        let display = match display_id {
            Some(id) => index.display(id),
            None => index.primary_display(),
        }
        .ok_or_else(|| err("review-display", "目标显示器不可用".into()))?;
        if ids
            .iter()
            .any(|id| !index.window(*id).is_some_and(available))
        {
            return Err(err("review-invalid", "请选择可用的普通窗口".into()));
        }
        let plan = self
            .engine
            .plan_arrange(ids, Some(display.id), layout, gap)
            .map_err(|e| err("review-invalid", e.to_string()))?;
        let supports_instances = self.driver.supports_window_instances();
        let mut windows = Vec::with_capacity(ids.len());
        for snapshot in plan.snapshots {
            let identity = snapshot.identity;
            let instance = if supports_instances {
                Some(
                    self.driver
                        .bind_window_instance(&identity)
                        .map_err(|message| err("review-stale", message))?,
                )
            } else {
                None
            };
            windows.push(ReviewWindow { identity, instance });
        }
        Ok(ResponsePayload::Review(ReviewBundle {
            version: self.review_version(),
            windows,
            display_id: display.id,
            display_name: display.name.clone(),
            layout,
            gap,
        }))
    }

    pub(super) fn restore_review(
        &mut self,
        bundle: ReviewBundle,
    ) -> Result<ResponsePayload, ErrorPayload> {
        if bundle.version != self.review_version() {
            return Err(err(
                "review-invalid",
                "审阅布局版本不匹配，请重新选择当前窗口并保存".into(),
            ));
        }
        validate_gap(bundle.gap)?;
        self.refresh_checked()?;
        let index = &self.engine.index;
        let supports_instances = self.driver.supports_window_instances();
        let mut ids = Vec::with_capacity(bundle.windows.len());
        for window in &bundle.windows {
            let id = &window.identity;
            let matches = if supports_instances {
                window
                    .instance
                    .is_some_and(|instance| self.driver.window_instance_matches(id, instance))
            } else {
                index.identity_matches(id)
            };
            if id.generation == 0 || !matches || !index.window(id.id).is_some_and(available) {
                return Err(err(
                    "review-stale",
                    "原窗口已关闭、重建或不可用，请重新选择".into(),
                ));
            }
            ids.push(id.id);
        }
        let display = index
            .display(bundle.display_id)
            .filter(|d| d.name == bundle.display_name)
            .or_else(|| {
                index
                    .displays()
                    .iter()
                    .find(|d| d.name == bundle.display_name)
            })
            .or_else(|| index.primary_display())
            .ok_or_else(|| err("review-display", "没有可用显示器".into()))?;
        let plan = self
            .engine
            .plan_arrange(&ids, Some(display.id), bundle.layout, bundle.gap)
            .map_err(|e| err("review-invalid", e.to_string()))?;
        let results = self.driver.apply_batch(&plan.ops);
        let report = self.engine.commit_operation(plan, &results);
        self.refresh_full();
        Ok(ResponsePayload::Operation(report))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage;
    use paneset_core::{PaneSetEngine, SnapshotStack, WindowIndex};
    use paneset_platform::mock::{MockDesktopSnapshot, MockPlatformDriver};
    use paneset_protocol::{Command, Rect};
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::time::Instant;

    fn make_state(override_file: PathBuf, snapshots_file: PathBuf) -> DaemonState {
        let base = MockPlatformDriver::with_sample_desktop();
        let snap = base.snapshot();
        std::fs::write(&override_file, serde_json::to_vec(&snap).unwrap()).unwrap();
        let driver = MockPlatformDriver::from_snapshot(snap, Some(override_file));
        let (snapshots, _) = SnapshotStack::load_or_create(snapshots_file, 16);
        let mut state = DaemonState {
            engine: PaneSetEngine::new(WindowIndex::new(), snapshots),
            driver: Box::new(driver),
            stage: stage::Session::Idle,
            stage_monitor: None,
            journal: None,
            watchdog: None,
            #[cfg(windows)]
            inherited_watchdog: false,
            #[cfg(any(windows, unix))]
            attached: false,
            started_at: Instant::now(),
        };
        state.refresh_full();
        state
    }

    #[test]
    fn in_process_review_privacy_unplug_fallback_undo_and_same_title_rejection() {
        let dir = std::env::temp_dir().join(format!("ps-review-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let override_file = dir.join("mock_state.json");
        let snapshots_file = dir.join("snapshots.json");
        let dummy_sock = dir.join("dummy.sock");
        let running = Arc::new(AtomicBool::new(true));

        let mut state = make_state(override_file.clone(), snapshots_file);
        let init_101 = state.engine.index.window(WindowId(101)).unwrap().bounds;
        let init_103 = state.engine.index.window(WindowId(103)).unwrap().bounds;

        let ResponsePayload::Review(bundle) = state
            .prepare_review(
                &[WindowId(101), WindowId(103)],
                Some(DisplayId(2)),
                ArrangementKind::Columns,
                Some(12),
            )
            .expect("prepare review")
        else {
            panic!("expected Review");
        };

        let wire = serde_json::to_string(&bundle).unwrap();
        assert_eq!(bundle.version, 2);
        assert_eq!(bundle.display_id, DisplayId(2));
        assert!(bundle.windows.iter().all(|w| w.instance.is_some()));
        for forbidden in [
            "\"title\"",
            "\"app_name\"",
            "Q4 Financial Model",
            "Valuation_Summary",
            "Excel",
        ] {
            assert!(
                !wire.contains(forbidden),
                "unexpected field/text {forbidden}"
            );
        }

        let mut snap: MockDesktopSnapshot =
            serde_json::from_slice(&std::fs::read(&override_file).unwrap()).unwrap();
        snap.displays.retain(|d| d.id != DisplayId(2));
        std::fs::write(&override_file, serde_json::to_vec(&snap).unwrap()).unwrap();

        let ResponsePayload::Operation(report) = state
            .restore_review(bundle.clone())
            .expect("restore review fallback to primary")
        else {
            panic!("expected Operation");
        };
        assert!(report.all_succeeded());
        assert!(report.snapshot_id.is_some());
        assert_eq!(
            state.engine.index.window(WindowId(101)).unwrap().bounds,
            Rect::new(0, 40, 1274, 1400)
        );
        assert_eq!(
            state.engine.index.window(WindowId(103)).unwrap().bounds,
            Rect::new(1286, 40, 1274, 1400)
        );

        let ResponsePayload::Operation(undo_report) = state
            .handle_command(Command::Undo { steps: 1 }, &running, &dummy_sock)
            .expect("undo restore")
        else {
            panic!("expected Operation");
        };
        assert!(undo_report.all_succeeded());
        assert_eq!(
            state.engine.index.window(WindowId(101)).unwrap().bounds,
            init_101
        );
        assert_eq!(
            state.engine.index.window(WindowId(103)).unwrap().bounds,
            init_103
        );

        let win103 = snap
            .windows
            .iter_mut()
            .find(|w| w.identity.id == WindowId(103))
            .unwrap();
        assert_eq!(win103.title, "Valuation_Summary.xlsx");
        assert_eq!(win103.app_name, "Excel");
        win103.identity.started_ticks += 5000;
        win103.identity.generation = 0;
        std::fs::write(&override_file, serde_json::to_vec(&snap).unwrap()).unwrap();

        let err = state
            .restore_review(bundle)
            .expect_err("recreated same-title window must fail with review-stale");
        assert_eq!(err.code, "review-stale");
        assert_eq!(
            state.engine.index.window(WindowId(101)).unwrap().bounds,
            init_101
        );
        assert_eq!(
            state.engine.index.window(WindowId(103)).unwrap().bounds,
            init_103
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
