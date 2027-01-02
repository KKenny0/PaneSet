use super::{DaemonState, err};
use paneset_platform::watchdog::restore_pending;
#[cfg(any(windows, target_os = "macos"))]
use paneset_protocol::WindowIdentity;
use paneset_protocol::{
    ErrorPayload, HiddenWindowRecord, ResponsePayload, StagePhase, StageStatus, WatchdogState,
    WindowId,
};
#[cfg(target_os = "macos")]
use paneset_protocol::{HideMethod, StageSource};
#[cfg(target_os = "macos")]
use std::collections::BTreeMap;
#[cfg(any(windows, target_os = "macos"))]
use std::collections::BTreeSet;

pub(super) struct Allowed(paneset_protocol::StageSource);

impl Allowed {
    #[cfg(windows)]
    fn bind(identity: WindowIdentity) -> Result<Self, ErrorPayload> {
        paneset_platform::windows::stage::bind_source(identity)
            .map(Self)
            .map_err(|e| err("stage-source", e))
    }

    #[cfg(target_os = "macos")]
    fn bind(
        driver: &dyn paneset_platform::PlatformDriver,
        identity: WindowIdentity,
    ) -> Result<Self, ErrorPayload> {
        let token = driver
            .bind_window_instance(&identity)
            .map_err(|e| err("stage-source", e))?;
        Ok(Self(StageSource { identity, token }))
    }
}

impl Drop for Allowed {
    fn drop(&mut self) {
        #[cfg(windows)]
        paneset_platform::windows::stage::unbind_source(&self.0);
    }
}

#[derive(Default)]
pub(super) enum Session {
    #[default]
    Idle,
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    Active {
        allowed: Vec<Allowed>,
        blocked: Vec<WindowId>,
        retry_journal: bool,
        hidden: Vec<HiddenWindowRecord>,
        #[cfg(target_os = "macos")]
        hidden_sources: BTreeMap<WindowId, StageSource>,
    },
    RecoveryPending(Vec<HiddenWindowRecord>),
}

impl Session {
    pub(super) fn hidden(&self) -> &[HiddenWindowRecord] {
        match self {
            Self::Idle => &[],
            Self::Active { hidden, .. } | Self::RecoveryPending(hidden) => hidden,
        }
    }

    pub(super) fn status(&self) -> ResponsePayload {
        let (phase, allowed) = match self {
            Self::Idle => (StagePhase::Idle, vec![]),
            Self::Active { allowed, .. } => (
                StagePhase::Active,
                allowed.iter().map(|w| w.0.identity.id).collect(),
            ),
            Self::RecoveryPending(_) => (StagePhase::RecoveryPending, vec![]),
        };
        let blocked = match self {
            Self::Active { blocked, .. } => blocked.clone(),
            _ => vec![],
        };
        ResponsePayload::Stage(StageStatus {
            sources: match self {
                Self::Active { allowed, .. } => allowed.iter().map(|w| w.0.clone()).collect(),
                _ => vec![],
            },
            phase,
            allowed,
            hidden: self
                .hidden()
                .iter()
                .map(|record| record.window_id)
                .filter(|id| !blocked.contains(id))
                .collect(),
            blocked,
        })
    }
}

type Outcome = Result<ResponsePayload, ErrorPayload>;

impl DaemonState {
    fn persist_stage(&self, records: &[HiddenWindowRecord]) -> Result<(), ErrorPayload> {
        let journal = self
            .journal
            .as_ref()
            .ok_or_else(|| err("stage-journal", "恢复记录不可用".into()))?;
        let current = journal
            .read()
            .map_err(|e| err("stage-journal", e.to_string()))?;
        if !matches!(current, Some(ref s) if s.daemon_pid == std::process::id() && !s.clean_shutdown && s.hidden_windows == self.stage.hidden())
        {
            return Err(err("stage-journal", "恢复记录已变化，保留原文件".into()));
        }
        journal
            .save(&WatchdogState {
                daemon_pid: std::process::id(),
                clean_shutdown: false,
                hidden_windows: records.to_vec(),
            })
            .map_err(|e| err("stage-journal", e.to_string()))
    }

    #[cfg(windows)]
    pub(super) fn enter_stage(&mut self, allow: Vec<WindowId>) -> Outcome {
        use paneset_platform::windows::stage;
        if self.stage_monitor.is_none() {
            return Err(err("stage-disabled", "演示功能未启用".into()));
        }
        if !matches!(self.stage, Session::Idle) || self.engine.live_group.is_some() {
            return Err(err("stage-busy", "请先退出演示或解散活组".into()));
        }
        let mut pending: BTreeSet<_> = allow.iter().copied().collect();
        if pending.is_empty() || pending.len() != allow.len() {
            return Err(err("invalid-request", "请指定互不重复的放行窗口".into()));
        }
        if !self.watchdog_ready() {
            return Err(err("stage-unprotected", "看门狗或恢复记录未就绪".into()));
        }
        let mut records = Vec::new();
        let mut allowed = Vec::new();
        for window in self.stage_windows()? {
            if window.elevated {
                return Err(err(
                    "stage-elevated",
                    "检测到提权窗口，已取消进入演示".into(),
                ));
            }
            if window.minimized || window.hidden_by_paneset {
                continue;
            }
            let record = stage::prepare(&window).map_err(|e| err("stage-identity", e))?;
            if pending.remove(&window.identity.id) {
                allowed.push(Allowed::bind(window.identity)?);
            } else {
                records.push(record);
            }
        }
        if !pending.is_empty() {
            return Err(err(
                "stage-unavailable",
                "放行窗口已关闭、最小化或不可用".into(),
            ));
        }
        allowed.sort_by_key(|window| allow.iter().position(|&id| id == window.0.identity.id));
        self.persist_stage(&records)?;
        self.stage = Session::Active {
            allowed,
            blocked: vec![],
            retry_journal: false,
            hidden: records,
        };
        let result = (0..self.stage.hidden().len()).try_for_each(|index| {
            if !self.watchdog_ready() {
                return Err("保护进程已中断".into());
            }
            stage::hide(&self.stage.hidden()[index])
        });
        if let Err(message) = result {
            self.exit_stage()?;
            return Err(err("stage-hide", message));
        }
        if !self.watchdog_ready()
            || !self
                .stage_monitor
                .as_ref()
                .is_some_and(|tx| tx.send(()).is_ok())
        {
            self.exit_stage()?;
            return Err(err("stage-unprotected", "保护进程中断，已退出演示".into()));
        }
        Ok(self.stage.status())
    }

    #[cfg(windows)]
    fn stage_windows(&self) -> Result<Vec<paneset_protocol::WindowInfo>, ErrorPayload> {
        let windows = self
            .driver
            .stage_candidates()
            .map_err(|e| err("window-enumeration", e.to_string()))?;
        let mut index = paneset_core::WindowIndex::new();
        index.sync_windows(windows, None);
        Ok(index.list_windows(None, true))
    }

    #[cfg(target_os = "macos")]
    pub(super) fn stage_windows(
        &mut self,
    ) -> Result<Vec<paneset_protocol::WindowInfo>, ErrorPayload> {
        let windows = self
            .driver
            .stage_candidates()
            .map_err(|e| err("window-enumeration", e.to_string()))?;
        let foreground = self.driver.foreground_window();
        // Why: sync through engine.index so window generations match Overview and stay stable across sweeps.
        self.engine.index.sync_windows(windows, foreground);
        Ok(self.engine.index.list_windows(None, true))
    }

    #[cfg(target_os = "macos")]
    fn rollback_stage_records(
        &mut self,
        moved_records: Vec<HiddenWindowRecord>,
    ) -> Result<(), ErrorPayload> {
        let mut state = WatchdogState {
            daemon_pid: std::process::id(),
            clean_shutdown: false,
            hidden_windows: moved_records,
        };
        restore_pending(self.driver.as_ref(), &mut state);
        if let Err(error) = self.persist_stage(&state.hidden_windows) {
            self.stage = Session::RecoveryPending(self.stage.hidden().to_vec());
            return Err(error);
        }
        if !state.hidden_windows.is_empty() {
            self.stage = Session::RecoveryPending(state.hidden_windows);
            return Err(err(
                "stage-restore",
                "部分窗口未恢复，请重试退出演示".into(),
            ));
        }
        self.stage = Session::Idle;
        Ok(())
    }

    #[cfg(target_os = "macos")]
    pub(super) fn enter_stage(&mut self, allow: Vec<WindowId>) -> Outcome {
        if self.stage_monitor.is_none() {
            return Err(err("stage-disabled", "演示功能未启用".into()));
        }
        if !matches!(self.stage, Session::Idle) || self.engine.live_group.is_some() {
            return Err(err("stage-busy", "请先退出演示或解散活组".into()));
        }
        let mut pending: BTreeSet<_> = allow.iter().copied().collect();
        if pending.is_empty() || pending.len() != allow.len() {
            return Err(err("invalid-request", "请指定互不重复的放行窗口".into()));
        }
        if !self.ensure_watchdog_ready() {
            return Err(err("stage-unprotected", "看门狗或恢复记录未就绪".into()));
        }
        let windows = self.stage_windows()?;
        let mut records = Vec::new();
        let mut allowed = Vec::new();
        let mut hidden_sources = BTreeMap::new();
        for window in windows {
            if window.elevated {
                return Err(err(
                    "stage-elevated",
                    "检测到提权窗口，已取消进入演示".into(),
                ));
            }
            if window.minimized || window.hidden_by_paneset {
                continue;
            }
            if pending.remove(&window.identity.id) {
                allowed.push(Allowed::bind(self.driver.as_ref(), window.identity)?);
            } else {
                let token = self
                    .driver
                    .bind_window_instance(&window.identity)
                    .map_err(|e| err("stage-source", e))?;
                hidden_sources.insert(
                    window.identity.id,
                    StageSource {
                        identity: window.identity.clone(),
                        token,
                    },
                );
                records.push(HiddenWindowRecord {
                    window_id: window.identity.id,
                    pid: window.identity.pid,
                    restore_bounds: Some(window.bounds),
                    method: HideMethod::MacCornerPark,
                });
            }
        }
        if !pending.is_empty() {
            return Err(err(
                "stage-unavailable",
                "放行窗口已关闭、最小化或不可用".into(),
            ));
        }
        allowed.sort_by_key(|window| allow.iter().position(|&id| id == window.0.identity.id));
        // Why: persist watchdog recovery records atomically before moving any window.
        self.persist_stage(&records)?;
        let ids_to_hide: Vec<WindowId> = records.iter().map(|r| r.window_id).collect();
        self.stage = Session::Active {
            allowed,
            blocked: vec![],
            retry_journal: false,
            hidden: records,
            hidden_sources,
        };
        if !self.watchdog_ready() {
            self.rollback_stage_records(Vec::new())?;
            return Err(err("stage-unprotected", "保护进程中断，已退出演示".into()));
        }
        let instances_valid = match &self.stage {
            Session::Active { hidden_sources, .. } => ids_to_hide.iter().all(|id| {
                hidden_sources
                    .get(id)
                    .is_some_and(|s| self.driver.window_instance_matches(&s.identity, s.token))
            }),
            _ => false,
        };
        if !instances_valid {
            self.rollback_stage_records(Vec::new())?;
            return Err(err("stage-hide", "待隐藏窗口状态已变化，已退出演示".into()));
        }
        if !ids_to_hide.is_empty() {
            let results = self.driver.hide_windows(&ids_to_hide);
            let succeeded_ids: BTreeSet<WindowId> = results
                .iter()
                .filter(|r| r.success)
                .map(|r| r.window_id)
                .collect();
            if succeeded_ids.len() != ids_to_hide.len() {
                let message = results
                    .iter()
                    .find(|r| !r.success)
                    .map(|r| r.message.clone())
                    .unwrap_or_else(|| "部分窗口未能隐藏，已退出演示".into());
                let moved: Vec<HiddenWindowRecord> = self
                    .stage
                    .hidden()
                    .iter()
                    .filter(|r| succeeded_ids.contains(&r.window_id))
                    .cloned()
                    .collect();
                self.rollback_stage_records(moved)?;
                return Err(err("stage-hide", message));
            }
        }
        if !self.watchdog_ready()
            || !self
                .stage_monitor
                .as_ref()
                .is_some_and(|tx| tx.send(()).is_ok())
        {
            self.exit_stage()?;
            return Err(err("stage-unprotected", "保护进程中断，已退出演示".into()));
        }
        Ok(self.stage.status())
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    pub(super) fn protect_stage(&mut self, _: &[WindowId]) {}

    #[cfg(target_os = "macos")]
    pub(super) fn protect_stage(&mut self, destroyed: &[WindowId]) {
        if !matches!(self.stage, Session::Active { .. }) {
            return;
        }
        if let Session::Active { allowed, .. } = &mut self.stage {
            allowed.retain(|w| {
                !destroyed.contains(&w.0.identity.id)
                    && self
                        .driver
                        .window_instance_matches(&w.0.identity, w.0.token)
            });
        }
        if !self.watchdog_ready() {
            if let Err(error) = self.exit_stage() {
                tracing::error!("保护进程中断，恢复未完成: {}", error.message);
            }
            return;
        }
        let windows = match self.stage_windows() {
            Ok(windows) => windows,
            Err(error) => {
                tracing::warn!("演示窗口枚举失败: {}", error.message);
                return;
            }
        };
        let (prev_hidden_len, retained, plan, plan_sources, mut blocked, mut rehide_ids) = {
            let Session::Active {
                allowed,
                hidden,
                hidden_sources,
                ..
            } = &mut self.stage
            else {
                return;
            };
            let prev_len = hidden.len();
            let mut plan: Vec<HiddenWindowRecord> = Vec::with_capacity(hidden.len());
            let mut plan_sources: BTreeMap<WindowId, StageSource> = BTreeMap::new();
            for rec in hidden.iter() {
                if !destroyed.contains(&rec.window_id)
                    && let Some(src) = hidden_sources.get(&rec.window_id)
                    && self
                        .driver
                        .window_instance_matches(&src.identity, src.token)
                {
                    plan.push(rec.clone());
                    plan_sources.insert(rec.window_id, src.clone());
                }
            }
            let retained = plan.len();
            let mut blocked = Vec::new();
            let mut rehide_ids = Vec::new();
            for window in windows {
                let live = &window.identity;
                let id = live.id;
                allowed.retain(|source| {
                    let w = &source.0.identity;
                    w.id != id
                        || (w.pid == live.pid
                            && w.thread_id == live.thread_id
                            && w.started_ticks == live.started_ticks
                            && w.class_name == live.class_name
                            && w.generation == live.generation)
                });
                if window.minimized || allowed.iter().any(|w| w.0.identity.id == id) {
                    continue;
                }
                if plan.iter().any(|r| r.window_id == id) {
                    if !window.hidden_by_paneset {
                        rehide_ids.push(id);
                    }
                    continue;
                }
                if window.elevated {
                    blocked.push(id);
                    continue;
                }
                match self.driver.bind_window_instance(live) {
                    Ok(token) => {
                        plan_sources.insert(
                            id,
                            StageSource {
                                identity: live.clone(),
                                token,
                            },
                        );
                        plan.push(HiddenWindowRecord {
                            window_id: id,
                            pid: live.pid,
                            restore_bounds: Some(window.bounds),
                            method: HideMethod::MacCornerPark,
                        });
                    }
                    Err(_) => blocked.push(id),
                }
            }
            (prev_len, retained, plan, plan_sources, blocked, rehide_ids)
        };
        let mut retry = false;
        if retained != prev_hidden_len || retained != plan.len() {
            match self.persist_stage(&plan) {
                Ok(()) => {
                    let new_ids: Vec<WindowId> =
                        plan[retained..].iter().map(|r| r.window_id).collect();
                    if let Session::Active {
                        hidden,
                        hidden_sources,
                        ..
                    } = &mut self.stage
                    {
                        *hidden = plan;
                        *hidden_sources = plan_sources;
                    }
                    if !new_ids.is_empty() {
                        if !self.watchdog_ready() {
                            if let Err(error) = self.exit_stage() {
                                tracing::error!("恢复未完成: {}", error.message);
                            }
                            return;
                        }
                        let mut valid_ids = Vec::with_capacity(new_ids.len());
                        if let Session::Active { hidden_sources, .. } = &self.stage {
                            for id in new_ids {
                                if hidden_sources.get(&id).is_some_and(|src| {
                                    self.driver
                                        .window_instance_matches(&src.identity, src.token)
                                }) {
                                    valid_ids.push(id);
                                } else {
                                    blocked.push(id);
                                }
                            }
                        }
                        if !valid_ids.is_empty() {
                            let results = self.driver.hide_windows(&valid_ids);
                            for id in valid_ids {
                                if !results.iter().any(|r| r.window_id == id && r.success) {
                                    blocked.push(id);
                                }
                            }
                        }
                    }
                }
                Err(error) => {
                    retry = true;
                    if !matches!(
                        self.stage,
                        Session::Active {
                            retry_journal: true,
                            ..
                        }
                    ) {
                        tracing::warn!("未能更新演示恢复记录: {}", error.message);
                    }
                    blocked.extend(plan[retained..].iter().map(|r| r.window_id));
                }
            }
        }
        if !rehide_ids.is_empty() {
            if !self.watchdog_ready() {
                if let Err(error) = self.exit_stage() {
                    tracing::error!("恢复未完成: {}", error.message);
                }
                return;
            }
            let results = self.driver.hide_windows(&rehide_ids);
            for id in rehide_ids.drain(..) {
                if !results.iter().any(|r| r.window_id == id && r.success) {
                    blocked.push(id);
                }
            }
        }
        if let Session::Active {
            blocked: current,
            retry_journal,
            ..
        } = &mut self.stage
        {
            *current = blocked;
            *retry_journal = retry;
        }
    }

    #[cfg(windows)]
    pub(super) fn protect_stage(&mut self, destroyed: &[WindowId]) {
        use paneset_platform::windows::stage;
        let Session::Active { allowed, .. } = &mut self.stage else {
            return;
        };
        allowed.retain(|w| !destroyed.contains(&w.0.identity.id) && stage::bound(&w.0));
        if !self.watchdog_ready() {
            if let Err(error) = self.exit_stage() {
                tracing::error!("保护进程中断，恢复未完成: {}", error.message);
            }
            return;
        }
        let windows = match self.stage_windows() {
            Ok(windows) => windows,
            Err(error) => {
                tracing::warn!("演示窗口枚举失败: {}", error.message);
                return;
            }
        };
        let Session::Active {
            allowed, hidden, ..
        } = &mut self.stage
        else {
            return;
        };
        let mut blocked = Vec::new();
        let mut plan: Vec<_> = hidden
            .iter()
            .filter(|r| stage::exists(r.window_id))
            .cloned()
            .collect();
        let retained = plan.len();
        for window in windows {
            let live = &window.identity;
            let id = live.id;
            allowed.retain(|source| {
                let w = &source.0.identity;
                w.id != id
                    || (w.pid == live.pid
                        && w.thread_id == live.thread_id
                        && w.started_ticks == live.started_ticks
                        && w.class_name == live.class_name)
            });
            if window.minimized || allowed.iter().any(|w| w.0.identity.id == id) {
                continue;
            }
            if let Some(record) = plan.iter().find(|r| r.window_id == id) {
                if stage::rehide(record).is_err() {
                    blocked.push(id);
                }
                continue;
            }
            match stage::prepare(&window) {
                Ok(record) => plan.push(record),
                Err(_) => blocked.push(id),
            }
        }
        let mut retry = false;
        if retained != hidden.len() || retained != plan.len() {
            match self.persist_stage(&plan) {
                Ok(()) => {
                    if let Session::Active { hidden, .. } = &mut self.stage {
                        *hidden = plan;
                    }
                    for index in retained..self.stage.hidden().len() {
                        if !self.watchdog_ready() {
                            if let Err(error) = self.exit_stage() {
                                tracing::error!("恢复未完成: {}", error.message);
                            }
                            return;
                        }
                        let record = &self.stage.hidden()[index];
                        if stage::hide(record).is_err() {
                            blocked.push(record.window_id);
                        }
                    }
                }
                Err(error) => {
                    retry = true;
                    if !matches!(
                        self.stage,
                        Session::Active {
                            retry_journal: true,
                            ..
                        }
                    ) {
                        tracing::warn!("未能更新演示恢复记录: {}", error.message);
                    }
                    blocked.extend(plan[retained..].iter().map(|r| r.window_id));
                }
            }
        }
        if let Session::Active {
            blocked: current,
            retry_journal,
            ..
        } = &mut self.stage
        {
            *current = blocked;
            *retry_journal = retry;
        }
    }

    #[cfg(windows)]
    pub(super) fn release_stage(&mut self, id: WindowId) -> Outcome {
        let Session::Active {
            allowed, hidden, ..
        } = &self.stage
        else {
            return Err(err("stage-inactive", "当前没有进行中的演示".into()));
        };
        if allowed.iter().any(|w| w.0.identity.id == id) {
            return Ok(self.stage.status());
        }
        let Some(record) = hidden.iter().find(|r| r.window_id == id) else {
            return Err(err("stage-unknown", "该窗口不在演示会话内".into()));
        };
        let released = paneset_platform::windows::stage::release(record);
        if !released {
            return Err(err("stage-restore", "窗口未恢复，已保留记录".into()));
        }
        let paneset_protocol::HideMethod::WinStage { identity, .. } = &record.method else {
            unreachable!("仅演示态记录可放行")
        };
        let source = match Allowed::bind(identity.clone()) {
            Ok(source) => source,
            Err(error) => {
                self.exit_stage()?;
                return Err(error);
            }
        };
        let mut remaining = hidden.clone();
        remaining.retain(|r| r.window_id != id);
        if let Err(error) = self.persist_stage(&remaining) {
            self.exit_stage()?;
            return Err(error);
        }
        if let Session::Active {
            allowed,
            hidden,
            blocked,
            retry_journal,
        } = &mut self.stage
        {
            *retry_journal = false;
            allowed.push(source);
            *hidden = remaining;
            blocked.retain(|&w| w != id);
        }
        Ok(self.stage.status())
    }

    #[cfg(target_os = "macos")]
    pub(super) fn release_stage(&mut self, id: WindowId) -> Outcome {
        let Session::Active {
            allowed,
            hidden,
            hidden_sources,
            ..
        } = &self.stage
        else {
            return Err(err("stage-inactive", "当前没有进行中的演示".into()));
        };
        if allowed.iter().any(|w| w.0.identity.id == id) {
            return Ok(self.stage.status());
        }
        let Some(record) = hidden.iter().find(|r| r.window_id == id).cloned() else {
            return Err(err("stage-unknown", "该窗口不在演示会话内".into()));
        };
        let Some(source) = hidden_sources.get(&id).cloned() else {
            return Err(err("stage-unknown", "该窗口不在演示会话内".into()));
        };
        if !self
            .driver
            .window_instance_matches(&source.identity, source.token)
        {
            return Err(err("stage-source", "窗口身份已变化，无法放行".into()));
        }
        let results = self.driver.unhide_windows(std::slice::from_ref(&record));
        if !results.iter().any(|r| r.window_id == id && r.success) {
            return Err(err("stage-restore", "窗口未恢复，已保留记录".into()));
        }
        let mut remaining = hidden.clone();
        remaining.retain(|r| r.window_id != id);
        if let Err(error) = self.persist_stage(&remaining) {
            self.exit_stage()?;
            return Err(error);
        }
        if let Session::Active {
            allowed,
            hidden,
            blocked,
            retry_journal,
            hidden_sources,
        } = &mut self.stage
        {
            *retry_journal = false;
            allowed.push(Allowed(source));
            *hidden = remaining;
            hidden_sources.remove(&id);
            blocked.retain(|&w| w != id);
        }
        Ok(self.stage.status())
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    pub(super) fn release_stage(&mut self, _id: WindowId) -> Outcome {
        Err(err("unsupported", "仅支持 Windows 和 macOS 演示态".into()))
    }

    pub(super) fn exit_stage(&mut self) -> Outcome {
        if matches!(self.stage, Session::Idle) {
            return Ok(self.stage.status());
        }
        #[cfg(windows)]
        paneset_platform::windows::stage::stop_rehiding();
        let mut state = WatchdogState {
            daemon_pid: std::process::id(),
            clean_shutdown: false,
            hidden_windows: self.stage.hidden().to_vec(),
        };
        restore_pending(self.driver.as_ref(), &mut state);
        if let Err(error) = self.persist_stage(&state.hidden_windows) {
            self.stage = Session::RecoveryPending(self.stage.hidden().to_vec());
            return Err(error);
        }
        if !state.hidden_windows.is_empty() {
            self.stage = Session::RecoveryPending(state.hidden_windows);
            return Err(err(
                "stage-restore",
                "部分窗口未恢复，请重试退出演示".into(),
            ));
        }
        self.stage = Session::Idle;
        Ok(self.stage.status())
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use paneset_core::snapshots::DEFAULT_MAX_SNAPSHOTS;
    use paneset_core::{PaneSetEngine, SnapshotStack, WindowIndex};
    use paneset_platform::deterministic_instance_token;
    use paneset_platform::mock::MockPlatformDriver;
    use paneset_platform::watchdog::RecoveryJournal;
    use paneset_protocol::Command as RpcCommand;
    use std::fs;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "paneset-stage-unit-{tag}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct StateGuard(DaemonState);

    impl std::ops::Deref for StateGuard {
        type Target = DaemonState;
        fn deref(&self) -> &Self::Target {
            &self.0
        }
    }

    impl std::ops::DerefMut for StateGuard {
        fn deref_mut(&mut self) -> &mut Self::Target {
            &mut self.0
        }
    }

    impl Drop for StateGuard {
        fn drop(&mut self) {
            if let Some(mut child) = self.0.watchdog.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    #[test]
    fn macos_stage_commands_persist_journal_preserve_generations_and_handle_watchdog_loss() {
        let dir = TempDirGuard::new("lifecycle");
        let watchdog_path = dir.0.join("watchdog.json");
        let snapshots_path = dir.0.join("snapshots.json");
        let socket_path = dir.0.join("unused.sock");

        let driver = Box::new(MockPlatformDriver::with_sample_desktop());
        let (snapshots, _) = SnapshotStack::load_or_create(snapshots_path, DEFAULT_MAX_SNAPSHOTS);
        let journal = RecoveryJournal::claim_with_recovery(&watchdog_path, Some(driver.as_ref()))
            .expect("claim journal");

        let watchdog = Command::new("sh")
            .args(["-c", "printf 'ready\\n'; exec sleep 30"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn dummy watchdog");
        let (tx, _rx) = mpsc::channel();
        let running = AtomicBool::new(true);

        let mut state = StateGuard(DaemonState {
            engine: PaneSetEngine::new(WindowIndex::new(), snapshots),
            driver,
            stage: Session::Idle,
            stage_monitor: Some(tx),
            journal: Some(journal),
            watchdog: Some(watchdog),
            attached: false,
            started_at: Instant::now(),
        });
        state.refresh_full();

        let deadline = Instant::now() + Duration::from_secs(2);
        while !state.watchdog_ready() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(state.watchdog_ready());

        let ResponsePayload::Overview(ov) = state
            .handle_command(RpcCommand::Overview, &running, &socket_path)
            .unwrap()
        else {
            panic!("expected Overview");
        };
        let win_101 = ov
            .windows
            .iter()
            .find(|w| w.identity.id == WindowId(101))
            .unwrap()
            .clone();
        let win_102 = ov
            .windows
            .iter()
            .find(|w| w.identity.id == WindowId(102))
            .unwrap()
            .clone();
        let win_103 = ov
            .windows
            .iter()
            .find(|w| w.identity.id == WindowId(103))
            .unwrap()
            .clone();
        let expected_token_101 = deterministic_instance_token(&win_101.identity);

        let ResponsePayload::StageCheck(check) = state
            .handle_command(
                RpcCommand::StageCheck {
                    allow: vec![WindowId(101)],
                },
                &running,
                &socket_path,
            )
            .unwrap()
        else {
            panic!("expected StageCheck");
        };
        assert_eq!(check.allowed, vec![WindowId(101)]);
        assert_eq!(
            check
                .hide_candidates
                .iter()
                .copied()
                .collect::<BTreeSet<_>>(),
            [WindowId(102), WindowId(103)].into_iter().collect()
        );
        assert!(check.watchdog_ready);

        let ResponsePayload::Stage(entered) = state
            .handle_command(
                RpcCommand::StageEnter {
                    allow: vec![WindowId(101)],
                },
                &running,
                &socket_path,
            )
            .unwrap()
        else {
            panic!("expected StageStatus");
        };
        assert_eq!(entered.phase, StagePhase::Active);
        assert_eq!(entered.sources.len(), 1);
        assert_eq!(entered.sources[0].identity, win_101.identity);
        assert_eq!(entered.sources[0].token, expected_token_101);

        let persisted: WatchdogState =
            serde_json::from_slice(&fs::read(&watchdog_path).unwrap()).unwrap();
        assert_eq!(persisted.hidden_windows.len(), 2);
        assert!(
            persisted
                .hidden_windows
                .iter()
                .all(|r| r.method == HideMethod::MacCornerPark)
        );
        assert_eq!(
            persisted
                .hidden_windows
                .iter()
                .find(|r| r.window_id == WindowId(102))
                .unwrap()
                .restore_bounds,
            Some(win_102.bounds)
        );
        assert_eq!(
            persisted
                .hidden_windows
                .iter()
                .find(|r| r.window_id == WindowId(103))
                .unwrap()
                .restore_bounds,
            Some(win_103.bounds)
        );

        state.protect_stage(&[]);
        let ResponsePayload::Stage(after_sweep) = state
            .handle_command(RpcCommand::StageStatus, &running, &socket_path)
            .unwrap()
        else {
            panic!("expected StageStatus");
        };
        assert_eq!(after_sweep.phase, StagePhase::Active);
        assert_eq!(after_sweep.sources, entered.sources);

        let ResponsePayload::Stage(released) = state
            .handle_command(
                RpcCommand::StageRelease {
                    window_id: WindowId(102),
                },
                &running,
                &socket_path,
            )
            .unwrap()
        else {
            panic!("expected StageStatus");
        };
        assert_eq!(released.hidden, vec![WindowId(103)]);
        let persisted_rel: WatchdogState =
            serde_json::from_slice(&fs::read(&watchdog_path).unwrap()).unwrap();
        assert_eq!(persisted_rel.hidden_windows.len(), 1);
        assert_eq!(persisted_rel.hidden_windows[0].window_id, WindowId(103));

        let ResponsePayload::Stage(exited) = state
            .handle_command(RpcCommand::StageExit, &running, &socket_path)
            .unwrap()
        else {
            panic!("expected StageStatus");
        };
        assert_eq!(exited.phase, StagePhase::Idle);
        let persisted_exit: WatchdogState =
            serde_json::from_slice(&fs::read(&watchdog_path).unwrap()).unwrap();
        assert!(persisted_exit.hidden_windows.is_empty());

        let ResponsePayload::Stage(reentered) = state
            .handle_command(
                RpcCommand::StageEnter {
                    allow: vec![WindowId(101)],
                },
                &running,
                &socket_path,
            )
            .unwrap()
        else {
            panic!("expected StageStatus");
        };
        assert_eq!(reentered.phase, StagePhase::Active);

        if let Some(child) = state.watchdog.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
        assert!(!state.watchdog_ready());
        state.protect_stage(&[]);
        let ResponsePayload::Stage(after_loss) = state
            .handle_command(RpcCommand::StageStatus, &running, &socket_path)
            .unwrap()
        else {
            panic!("expected StageStatus");
        };
        assert_eq!(after_loss.phase, StagePhase::Idle);
        assert!(after_loss.hidden.is_empty());

        let ResponsePayload::Overview(ov_final) = state
            .handle_command(RpcCommand::Overview, &running, &socket_path)
            .unwrap()
        else {
            panic!("expected Overview");
        };
        assert!(ov_final.windows.iter().all(|w| !w.hidden_by_paneset));
        assert_eq!(
            ov_final
                .windows
                .iter()
                .find(|w| w.identity.id == WindowId(103))
                .unwrap()
                .bounds,
            win_103.bounds
        );
    }
}
