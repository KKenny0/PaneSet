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
