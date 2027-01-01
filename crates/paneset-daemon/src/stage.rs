use super::{DaemonState, err};
use paneset_platform::watchdog::restore_pending;
use paneset_protocol::{
    ErrorPayload, HiddenWindowRecord, ResponsePayload, StagePhase, StageStatus, WatchdogState,
    WindowId, WindowIdentity,
};
#[cfg(windows)]
use std::collections::BTreeSet;

pub(super) struct Allowed(paneset_protocol::StageSource);

impl Allowed {
    fn bind(identity: WindowIdentity) -> Result<Self, ErrorPayload> {
        #[cfg(windows)]
        return paneset_platform::windows::stage::bind_source(identity)
            .map(Self)
            .map_err(|e| err("stage-source", e));
        #[cfg(not(windows))]
        {
            let _ = identity;
            Err(err("unsupported", "仅支持 Windows 演示态".into()))
        }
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
    #[cfg_attr(not(windows), allow(dead_code))]
    Active {
        allowed: Vec<Allowed>,
        blocked: Vec<WindowId>,
        retry_journal: bool,
        hidden: Vec<HiddenWindowRecord>,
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

    #[cfg(not(windows))]
    pub(super) fn protect_stage(&mut self, _: &[WindowId]) {}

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
        #[cfg(windows)]
        let released = paneset_platform::windows::stage::release(record);
        #[cfg(not(windows))]
        let released = {
            let _ = record;
            false
        };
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
