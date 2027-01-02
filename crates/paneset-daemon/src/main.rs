mod ipc;
mod replacement;
mod review;
mod stage;

use paneset_platform::watchdog::{RecoveryJournal, default_state_dir, spawn_watchdog};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Instant;

use clap::Parser;
use paneset_core::snapshots::DEFAULT_MAX_SNAPSHOTS;
use paneset_core::{CoActivateDecision, IndexEvent, PaneSetEngine, SnapshotStack, WindowIndex};
use paneset_platform::mock::MockPlatformDriver;
use paneset_platform::{PlatformDriver, PlatformEvent};
use paneset_protocol::{
    Command, DaemonStatus, ErrorPayload, Request, Response, ResponsePayload, WatchdogState,
    WindowId,
};

#[derive(Debug, Parser)]
#[command(
    name = "panesetd",
    version,
    about = "PaneSet cross-platform spatial window daemon"
)]
struct Args {
    /// IPC socket path (Unix socket on macOS, Named Pipe on Windows).
    #[arg(long)]
    socket: Option<PathBuf>,
    /// Persistent state directory (snapshots + watchdog state).
    #[arg(long)]
    state_dir: Option<PathBuf>,
    /// Do not spawn the paneset-watchdog helper process.
    #[arg(long)]
    no_watchdog: bool,
    #[arg(
        long,
        help = "实验功能，启用 Windows/macOS 演示态，隐藏未放行的窗口并由看门狗兜底恢复。"
    )]
    enable_stage: bool,
    /// Run with deterministic in-memory mock platform driver (for CI and E2E tests).
    #[arg(long)]
    mock: bool,
}

struct DaemonState {
    engine: PaneSetEngine,
    driver: Box<dyn PlatformDriver>,
    stage: stage::Session,
    stage_monitor: Option<mpsc::Sender<()>>,
    journal: Option<RecoveryJournal>,
    watchdog: Option<Child>,
    #[cfg(windows)]
    inherited_watchdog: bool,
    #[cfg(any(windows, unix))]
    attached: bool,
    started_at: Instant,
}

impl DaemonState {
    fn watchdog_ready(&mut self) -> bool {
        if self.journal.is_none() {
            return false;
        }
        #[cfg(windows)]
        {
            use paneset_platform::watchdog::handshake;
            if self.inherited_watchdog {
                return handshake(&std::io::stdin(), &mut self.attached).unwrap_or(false);
            }
            let Some(child) = &mut self.watchdog else {
                return false;
            };
            child
                .stdout
                .as_ref()
                .is_some_and(|pipe| handshake(pipe, &mut self.attached).unwrap_or(false))
                && matches!(child.try_wait(), Ok(None))
        }
        #[cfg(unix)]
        {
            use paneset_platform::watchdog::handshake;
            let Some(child) = &mut self.watchdog else {
                return false;
            };
            let alive = matches!(child.try_wait(), Ok(None));
            let pipe_ok = alive
                && child
                    .stdout
                    .as_ref()
                    .is_some_and(|pipe| handshake(pipe, &mut self.attached).unwrap_or(false));
            if !alive {
                self.attached = false;
                self.watchdog = None;
            }
            pipe_ok
        }
        #[cfg(not(any(windows, unix)))]
        {
            false
        }
    }

    #[cfg(unix)]
    fn ensure_watchdog_ready(&mut self) -> bool {
        if self.watchdog_ready() {
            return true;
        }
        if self.journal.is_none() || self.attached || self.watchdog.is_none() {
            return false;
        }
        let deadline = Instant::now() + std::time::Duration::from_millis(250);
        while Instant::now() < deadline {
            let Some(child) = &mut self.watchdog else {
                return false;
            };
            if !matches!(child.try_wait(), Ok(None)) {
                self.attached = false;
                self.watchdog = None;
                return false;
            }
            let probe = child
                .stdout
                .as_ref()
                .map(|pipe| paneset_platform::watchdog::handshake(pipe, &mut self.attached));
            match probe {
                Some(Ok(true)) => return self.watchdog_ready(),
                Some(Ok(false)) => thread::sleep(std::time::Duration::from_millis(2)),
                _ => {
                    let _ = child.try_wait();
                    return false;
                }
            }
        }
        self.watchdog_ready()
    }

    fn now_ms(&self) -> u64 {
        self.started_at.elapsed().as_millis() as u64
    }

    fn refresh_displays(&mut self) {
        if let Ok(displays) = self.driver.list_displays() {
            self.engine.index.sync_displays(displays);
        }
    }

    fn refresh_full(&mut self) {
        let start = std::time::Instant::now();
        self.refresh_displays();
        let displays = start.elapsed();
        if let Ok(windows) = self.driver.list_windows() {
            tracing::debug!(
                displays_us = displays.as_micros(),
                windows_us = (start.elapsed() - displays).as_micros(),
                "overview_refresh"
            );
            let fg = self.driver.foreground_window();
            self.engine.index.sync_windows(windows, fg);
        }
    }

    fn refresh_checked(&mut self) -> Result<Option<WindowId>, ErrorPayload> {
        let displays = self
            .driver
            .list_displays()
            .map_err(|e| err("display-enumeration", e.to_string()))?;
        let windows = self
            .driver
            .list_windows()
            .map_err(|e| err("window-enumeration", e.to_string()))?;
        self.engine.index.sync_displays(displays);
        let foreground = self.driver.foreground_window();
        self.engine.index.sync_windows(windows, foreground);
        Ok(foreground)
    }

    fn handle_command(
        &mut self,
        command: Command,
        running: &AtomicBool,
        socket_path: &Path,
    ) -> Result<ResponsePayload, ErrorPayload> {
        if !running.load(Ordering::SeqCst) {
            return Err(err("stopping", "守护进程正在退出".into()));
        }
        if !matches!(self.stage, stage::Session::Idle)
            && !matches!(
                command,
                Command::Ping
                    | Command::Status
                    | Command::StageStatus
                    | Command::StageRelease { .. }
                    | Command::StageExit
                    | Command::Shutdown
                    | Command::ListDisplays
                    | Command::ListWindows { .. }
                    | Command::ListSnapshots
                    | Command::LiveGroupGet
                    | Command::HudOverview
                    | Command::Overview
            )
        {
            return Err(err("stage-busy", "请先退出演示".into()));
        }
        match command {
            #[cfg(any(windows, target_os = "macos"))]
            Command::StageEnter { allow } => self.enter_stage(allow),
            #[cfg(not(any(windows, target_os = "macos")))]
            Command::StageEnter { .. } => {
                Err(err("unsupported", "仅支持 Windows 和 macOS 演示态".into()))
            }
            Command::StageExit => self.exit_stage(),
            Command::StageRelease { window_id } => self.release_stage(window_id),
            Command::StageStatus => Ok(self.stage.status()),
            Command::Ping => Ok(ResponsePayload::Pong),
            Command::Status => {
                self.refresh_full();
                Ok(ResponsePayload::Status(DaemonStatus {
                    version: env!("CARGO_PKG_VERSION").into(),
                    pid: std::process::id(),
                    uptime_ms: self.started_at.elapsed().as_millis() as u64,
                    display_count: self.engine.index.displays().len(),
                    window_count: self.engine.index.window_count(),
                    snapshot_count: self.engine.snapshots.len(),
                    hidden_count: self.stage.hidden().len(),
                    watchdog_ready: self.watchdog_ready(),
                    capabilities: self.driver.capabilities(),
                }))
            }
            Command::StageCheck { allow } => {
                if !cfg!(any(windows, target_os = "macos")) {
                    return Err(err(
                        "unsupported",
                        "Stage check requires Windows or macOS".into(),
                    ));
                }
                let mut pending: std::collections::BTreeSet<_> = allow.iter().copied().collect();
                if pending.is_empty() || pending.len() != allow.len() {
                    return Err(err(
                        "invalid-request",
                        "请提供至少一个窗口，且窗口编号不能重复。".into(),
                    ));
                }
                #[cfg(target_os = "macos")]
                let windows = self.stage_windows()?;
                #[cfg(not(target_os = "macos"))]
                let windows = self
                    .driver
                    .stage_candidates()
                    .map_err(|e| err("window-enumeration", e.to_string()))?;
                let mut allowed = Vec::new();
                let mut elevated = Vec::new();
                let mut hide_candidates = Vec::new();
                for window in windows {
                    let id = window.identity.id;
                    if window.elevated {
                        pending.remove(&id);
                        elevated.push(id);
                    } else if !window.minimized && !window.hidden_by_paneset {
                        if pending.remove(&id) {
                            allowed.push(id);
                        } else {
                            hide_candidates.push(id);
                        }
                    }
                }
                #[cfg(unix)]
                let watchdog_ready = self.ensure_watchdog_ready();
                #[cfg(not(unix))]
                let watchdog_ready = self.watchdog_ready();
                Ok(ResponsePayload::StageCheck(paneset_protocol::StageCheck {
                    allowed,
                    hide_candidates,
                    elevated,
                    unavailable: pending.into_iter().collect(),
                    watchdog_ready,
                }))
            }
            Command::HudOverview => {
                let windows = self
                    .driver
                    .hud_candidates()
                    .map_err(|e| err("window-enumeration", e.to_string()))?;
                // HUD ordering rectangles must never feed placement or recovery.
                let mut candidates = WindowIndex::new();
                candidates.sync_windows(windows, self.driver.foreground_window());
                self.refresh_displays();
                Ok(ResponsePayload::Overview(paneset_protocol::Overview {
                    displays: self.engine.index.displays().to_vec(),
                    windows: candidates.list_windows(None, true),
                    snapshots: self.engine.snapshots.summaries(),
                }))
            }
            Command::Overview => {
                self.refresh_full();
                Ok(ResponsePayload::Overview(paneset_protocol::Overview {
                    displays: self.engine.index.displays().to_vec(),
                    windows: self.engine.index.list_windows(None, true),
                    snapshots: self.engine.snapshots.summaries(),
                }))
            }
            Command::ListDisplays => {
                self.refresh_displays();
                Ok(ResponsePayload::Displays(
                    self.engine.index.displays().to_vec(),
                ))
            }
            Command::ListWindows {
                display_id,
                include_minimized,
            } => {
                self.refresh_full();
                Ok(ResponsePayload::Windows(
                    self.engine
                        .index
                        .list_windows(display_id, include_minimized),
                ))
            }
            Command::PrepareReview {
                window_ids,
                display_id,
                layout,
                gap,
            } => self.prepare_review(&window_ids, display_id, layout, gap),
            Command::RestoreReview { bundle } => self.restore_review(bundle),
            Command::Arrange {
                window_ids,
                display_id,
                kind,
                gap,
            } => {
                self.refresh_full();
                let plan = self
                    .engine
                    .plan_arrange(&window_ids, display_id, kind, gap)
                    .map_err(|e| err("arrange-failed", e.to_string()))?;
                let results = self.driver.apply_batch(&plan.ops);
                let report = self.engine.commit_operation(plan, &results);
                self.refresh_full();
                Ok(ResponsePayload::Operation(report))
            }
            Command::ArrangeMru {
                count,
                display_id,
                kind,
                gap,
            } => {
                self.refresh_full();
                let plan = self
                    .engine
                    .plan_mru(count, display_id, kind, gap)
                    .map_err(|e| err("mru-failed", e.to_string()))?;
                let results = self.driver.apply_batch(&plan.ops);
                let report = self.engine.commit_operation(plan, &results);
                self.refresh_full();
                Ok(ResponsePayload::Operation(report))
            }
            Command::ArrangeScreen {
                display_id,
                kind,
                gap,
                fallback_display,
            } => {
                let foreground = self.refresh_checked()?;
                let display_id = display_id.or_else(|| {
                    fallback_display.map(|id| self.engine.current_screen(foreground, id))
                });
                let plan = self
                    .engine
                    .plan_screen(display_id, kind, gap)
                    .map_err(|e| err("screen-failed", e.to_string()))?;
                let results = self.driver.apply_batch(&plan.ops);
                let report = self.engine.commit_operation(plan, &results);
                self.refresh_full();
                Ok(ResponsePayload::Operation(report))
            }
            Command::PlaceWindow {
                window_id,
                display_id,
                template,
                zone_index,
                gap,
                pre_drag,
            } => {
                self.refresh_full();
                let plan = self
                    .engine
                    .plan_place_with_options(
                        window_id, display_id, template, zone_index, gap, pre_drag,
                    )
                    .map_err(|e| err("place-failed", e.to_string()))?;
                let results = self.driver.apply_batch(&plan.ops);
                self.refresh_full();
                let report = self.engine.commit_operation(plan, &results);
                Ok(ResponsePayload::Operation(report))
            }
            Command::Undo { steps } => {
                if steps == 0 {
                    return Err(err("invalid-steps", "恢复步数必须大于 0。".into()));
                }
                let mut all_outcomes = Vec::new();
                let mut executed_steps = 0usize;
                for _ in 0..steps {
                    if self.engine.snapshots.is_empty() {
                        if executed_steps == 0 {
                            return Err(err("undo-failed", "当前没有可恢复的历史快照。".into()));
                        }
                        break;
                    }
                    if self
                        .engine
                        .snapshots
                        .peek()
                        .is_some_and(|e| e.requires_readback())
                    {
                        self.refresh_checked()?;
                    } else {
                        self.refresh_full();
                    }
                    let planned = self
                        .engine
                        .plan_undo()
                        .map_err(|e| err("undo-failed", e.to_string()))?;
                    let checked = planned.entry.requires_readback();
                    let report = if let Some(plan) = planned.replacement {
                        self.apply_replacement(*plan, None)
                            .map_err(|e| err("undo-failed", e.message))?
                    } else if checked {
                        self.apply_checked_restore(planned)?
                    } else {
                        let results = self.driver.apply_batch(&planned.ops);
                        let report = self.engine.commit_undo(planned, &results);
                        self.refresh_full();
                        report
                    };
                    let retry = checked && !report.all_succeeded();
                    all_outcomes.extend(report.outcomes);
                    executed_steps += 1;
                    if retry {
                        break;
                    }
                }
                let ok_count = all_outcomes.iter().filter(|o| o.success).count();
                let notice = if ok_count == all_outcomes.len() && ok_count > 0 {
                    format!("已执行 {executed_steps} 步恢复，共恢复 {ok_count} 扇窗口至原位。")
                } else if ok_count > 0 {
                    format!(
                        "已执行 {executed_steps} 步恢复，成功 {ok_count}/{} 扇窗口，其余失败项已保留可重试。",
                        all_outcomes.len()
                    )
                } else {
                    "未能恢复任何窗口。".into()
                };
                Ok(ResponsePayload::Operation(
                    paneset_protocol::OperationReport {
                        outcomes: all_outcomes,
                        snapshot_id: None,
                        notice,
                    },
                ))
            }
            Command::ListSnapshots => Ok(ResponsePayload::Snapshots(
                self.engine.snapshots.summaries(),
            )),
            Command::LiveGroupCreate {
                window_ids,
                display_id,
                kind,
                gap,
            } => {
                self.refresh_full();
                let (plan, display, resolved_gap) = self
                    .engine
                    .plan_live_group_create(&window_ids, display_id, kind, gap)
                    .map_err(|e| err("live-group-create-failed", e.to_string()))?;
                let results = self.driver.apply_batch(&plan.ops);
                let now = self.now_ms();
                let (report, _) = self.engine.commit_live_group_create(
                    plan,
                    &results,
                    &display,
                    kind,
                    resolved_gap,
                    now,
                );
                self.refresh_full();
                self.engine.reconcile_live_group_bounds();
                let group = self.engine.live_group_info();
                Ok(ResponsePayload::LiveGroupOperation { report, group })
            }
            Command::LiveGroupGet => Ok(ResponsePayload::LiveGroup(self.engine.live_group_info())),
            Command::LiveGroupReplace {
                guard,
                group_id,
                target_id,
                window_id,
                pre_drag,
            } => {
                let selected = self
                    .engine
                    .index
                    .window(window_id)
                    .map(|w| w.identity.clone());
                self.refresh_checked()?;
                if selected.is_some_and(|id| !self.engine.index.identity_matches(&id)) {
                    return Err(err(
                        "live-group-replace-failed",
                        "换入窗口已关闭或重建。".into(),
                    ));
                }
                let plan = self
                    .engine
                    .plan_live_group_replace(group_id, target_id, window_id, pre_drag)
                    .map_err(|e| err("live-group-replace-failed", e.to_string()))?;
                self.apply_replacement(plan, guard)?;
                Ok(ResponsePayload::LiveGroup(self.engine.live_group_info()))
            }
            Command::LiveGroupResize {
                seam_index,
                ratio_bps,
                commit,
            } => {
                let now = self.now_ms();
                let ops = self
                    .engine
                    .plan_live_group_resize(seam_index, ratio_bps, now)
                    .map_err(|e| err("live-group-resize-failed", e.to_string()))?;
                let results = if commit {
                    self.driver.apply_batch(&ops)
                } else {
                    self.driver.apply_batch_fast(&ops)
                };
                if commit {
                    self.refresh_full();
                    self.engine.reconcile_live_group_bounds();
                }
                let outcomes = results
                    .into_iter()
                    .map(|r| paneset_protocol::WindowOutcome {
                        window_id: r.window_id,
                        title: self
                            .engine
                            .index
                            .window(r.window_id)
                            .map(|w| w.title.clone())
                            .unwrap_or_default(),
                        success: r.success,
                        message: r.message,
                    })
                    .collect();
                let report = paneset_protocol::OperationReport {
                    outcomes,
                    snapshot_id: None,
                    notice: "已调整活组中缝比例。".into(),
                };
                let group = self.engine.live_group_info();
                Ok(ResponsePayload::LiveGroupOperation { report, group })
            }
            Command::LiveGroupSwap => {
                self.refresh_full();
                let now = self.now_ms();
                let ops = self
                    .engine
                    .plan_live_group_swap(now)
                    .map_err(|e| err("live-group-swap-failed", e.to_string()))?;
                let results = self.driver.apply_batch(&ops);
                self.refresh_full();
                self.engine.reconcile_live_group_bounds();
                let outcomes = results
                    .into_iter()
                    .map(|r| paneset_protocol::WindowOutcome {
                        window_id: r.window_id,
                        title: self
                            .engine
                            .index
                            .window(r.window_id)
                            .map(|w| w.title.clone())
                            .unwrap_or_default(),
                        success: r.success,
                        message: r.message,
                    })
                    .collect();
                let report = paneset_protocol::OperationReport {
                    outcomes,
                    snapshot_id: None,
                    notice: "已互换活组成员位置。".into(),
                };
                let group = self.engine.live_group_info();
                Ok(ResponsePayload::LiveGroupOperation { report, group })
            }
            Command::LiveGroupDissolve { restore } => {
                if restore
                    && self
                        .engine
                        .live_group
                        .as_ref()
                        .and_then(|g| g.origin_snapshot_id)
                        .is_some_and(|id| self.engine.snapshots.needs_group_readback(id))
                {
                    self.refresh_checked()?;
                } else {
                    self.refresh_full();
                }
                let planned_undo = self
                    .engine
                    .plan_live_group_dissolve(restore)
                    .map_err(|e| err("live-group-dissolve-failed", e.to_string()))?;
                let report = if let Some(undo) = planned_undo {
                    let mut rep = if undo.entry.requires_readback() {
                        self.apply_checked_restore(undo)
                            .map_err(|e| err("live-group-dissolve-failed", e.message))?
                    } else {
                        let results = self.driver.apply_batch(&undo.ops);
                        let report = self.engine.commit_undo(undo, &results);
                        self.refresh_full();
                        report
                    };
                    rep.notice = format!("已解散活组 · {}", rep.notice);
                    rep
                } else {
                    paneset_protocol::OperationReport {
                        outcomes: Vec::new(),
                        snapshot_id: None,
                        notice: "已解散活组。".into(),
                    }
                };
                Ok(ResponsePayload::LiveGroupOperation {
                    report,
                    group: None,
                })
            }
            Command::LiveGroupSyncScroll { enabled } => {
                let info = self
                    .engine
                    .set_live_group_sync_scroll(enabled)
                    .map_err(|e| err("live-group-sync-scroll-failed", e.to_string()))?;
                Ok(ResponsePayload::LiveGroup(Some(info)))
            }
            Command::Shutdown => {
                running.store(false, Ordering::SeqCst);
                ipc::wake_shutdown(socket_path);
                Ok(ResponsePayload::Ack)
            }
        }
    }

    fn shutdown_cleanup(&mut self) {
        let restored = self.exit_stage();
        let _ = self.engine.snapshots.persist();
        if let Err(error) = restored {
            tracing::warn!("退出恢复未完成: {}", error.message);
            return;
        }
        let Some(journal) = &self.journal else { return };
        let owner = std::process::id();
        if !matches!(journal.read(), Ok(Some(current)) if current.daemon_pid == owner && current.hidden_windows.is_empty())
        {
            tracing::warn!("恢复记录已变化，保留原文件");
            return;
        }
        let state = WatchdogState {
            daemon_pid: owner,
            clean_shutdown: true,
            hidden_windows: Vec::new(),
        };
        if let Err(error) = journal.save(&state) {
            tracing::error!("无法保存退出恢复记录: {error}");
        }
    }
}

fn err(code: &str, message: String) -> ErrorPayload {
    ErrorPayload {
        code: code.into(),
        message,
    }
}

#[cfg(unix)]
mod signals {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
    use std::thread::{self, JoinHandle};

    static SIGNAL_WRITE_FD: AtomicI32 = AtomicI32::new(-1);

    extern "C" fn handle_termination_signal(_sig: libc::c_int) {
        let fd = SIGNAL_WRITE_FD.load(Ordering::Relaxed);
        if fd >= 0 {
            let byte: u8 = 1;
            unsafe {
                let _ = libc::write(fd, (&byte as *const u8).cast::<libc::c_void>(), 1);
            }
        }
    }

    pub struct SignalGuard {
        write_fd: libc::c_int,
        handle: Option<JoinHandle<()>>,
    }

    impl SignalGuard {
        pub fn install(running: Arc<AtomicBool>, socket_path: PathBuf) -> Option<Self> {
            let mut fds = [0 as libc::c_int; 2];
            if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
                return None;
            }
            let read_fd = fds[0];
            let write_fd = fds[1];
            SIGNAL_WRITE_FD.store(write_fd, Ordering::SeqCst);

            unsafe {
                libc::signal(
                    libc::SIGTERM,
                    handle_termination_signal as *const () as libc::sighandler_t,
                );
                libc::signal(
                    libc::SIGINT,
                    handle_termination_signal as *const () as libc::sighandler_t,
                );
            }

            let handle = thread::Builder::new()
                .name("paneset-signals".into())
                .spawn(move || {
                    let mut buf = [0u8; 1];
                    loop {
                        let n = unsafe {
                            libc::read(read_fd, buf.as_mut_ptr().cast::<libc::c_void>(), 1)
                        };
                        if n > 0 {
                            if buf[0] == 1 {
                                running.store(false, Ordering::SeqCst);
                                crate::ipc::wake_shutdown(&socket_path);
                            }
                            break;
                        }
                        if n == 0 {
                            break;
                        }
                        if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted
                        {
                            break;
                        }
                    }
                    unsafe {
                        libc::close(read_fd);
                    }
                })
                .ok()?;

            Some(Self {
                write_fd,
                handle: Some(handle),
            })
        }
    }

    impl Drop for SignalGuard {
        fn drop(&mut self) {
            SIGNAL_WRITE_FD.store(-1, Ordering::SeqCst);
            let byte: u8 = 0;
            unsafe {
                let _ = libc::write(
                    self.write_fd,
                    (&byte as *const u8).cast::<libc::c_void>(),
                    1,
                );
                libc::close(self.write_fd);
            }
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }
}

fn main() {
    paneset_platform::init_process_environment();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let args = Args::parse();
    let socket_path = args.socket.unwrap_or_else(ipc::default_socket_path);
    let state_dir = args.state_dir.unwrap_or_else(default_state_dir);

    // Acquire exclusive IPC ownership BEFORE touching watchdog.json or spawning watchdog.
    let server = match ipc::IpcServer::bind(&socket_path) {
        Ok(server) => server,
        Err(err) => {
            tracing::error!("无法绑定 IPC 监听地址 ({}): {err}", socket_path.display());
            std::process::exit(1);
        }
    };

    let _ = fs::create_dir_all(&state_dir);

    let snapshots_path = state_dir.join("snapshots.json");
    let watchdog_path = state_dir.join("watchdog.json");

    let (snapshots, warn) = SnapshotStack::load_or_create(snapshots_path, DEFAULT_MAX_SNAPSHOTS);
    if let Some(msg) = warn {
        tracing::warn!("{msg}");
    }

    let driver: Box<dyn PlatformDriver> = if args.mock {
        if std::env::var("PANESET_MOCK_PRESET").as_deref() == Ok("six-windows") {
            Box::new(MockPlatformDriver::with_six_window_desktop())
        } else {
            Box::new(MockPlatformDriver::with_sample_desktop())
        }
    } else {
        paneset_platform::default_driver()
    };

    let (event_tx, event_rx) = mpsc::channel::<PlatformEvent>();
    let mut event_guard = match driver.start_event_stream(event_tx) {
        Ok(guard) => Some(guard),
        Err(err) => {
            tracing::warn!("无法启动平台事件流，退回按需同步: {err}");
            None
        }
    };

    let stage_enabled = if cfg!(windows) {
        args.enable_stage && !args.mock && !args.no_watchdog
    } else if cfg!(target_os = "macos") {
        args.enable_stage && !args.no_watchdog
    } else {
        false
    };
    let journal = RecoveryJournal::claim_with_recovery(
        &watchdog_path,
        stage_enabled.then_some(driver.as_ref()),
    );
    let mut initial = DaemonState {
        engine: PaneSetEngine::new(WindowIndex::new(), snapshots),
        driver,
        stage: stage::Session::Idle,
        stage_monitor: None,
        journal: match journal {
            Ok(journal) => Some(journal),
            Err(error) => {
                tracing::warn!("恢复记录不可用，暂停演示保护: {error}");
                None
            }
        },
        watchdog: None,
        #[cfg(windows)]
        inherited_watchdog: false,
        #[cfg(any(windows, unix))]
        attached: false,
        started_at: Instant::now(),
    };
    if !args.no_watchdog {
        #[cfg(windows)]
        let inherited = {
            let connected = std::env::var_os("PANESET_WATCHDOG_STDIN").is_some()
                && paneset_platform::watchdog::handshake(&std::io::stdin(), &mut initial.attached)
                    .is_ok();
            initial.inherited_watchdog = connected;
            connected
        };
        #[cfg(not(windows))]
        let inherited = false;
        if !inherited {
            initial.watchdog = spawn_watchdog(
                std::process::id(),
                &watchdog_path,
                std::process::Stdio::piped(),
            );
        }
    }
    // Keep the MTA alive across short-lived IPC threads.
    #[cfg(windows)]
    let _apartment = paneset_platform::windows::ComApartment::enter_mta();
    initial.refresh_full();

    let state = Arc::new(Mutex::new(initial));
    let running = Arc::new(AtomicBool::new(true));
    if stage_enabled && event_guard.is_some() {
        let (tx, rx) = mpsc::channel();
        let weak = Arc::downgrade(&state);
        thread::Builder::new()
            .name("stage-monitor".into())
            .spawn(move || {
                while rx.recv().is_ok() {
                    let mut sweep = Instant::now();
                    loop {
                        thread::sleep(std::time::Duration::from_millis(100));
                        let Some(state) = weak.upgrade() else { return };
                        let Ok(mut guard) = state.lock() else { return };
                        if !matches!(guard.stage, stage::Session::Active { .. }) {
                            break;
                        }
                        if !guard.watchdog_ready() {
                            if let Err(error) = guard.exit_stage() {
                                tracing::error!("监控中断，恢复未完成: {}", error.message);
                            }
                            break;
                        }
                        if sweep.elapsed() >= std::time::Duration::from_secs(1)
                            || matches!(
                                guard.stage,
                                stage::Session::Active {
                                    retry_journal: true,
                                    ..
                                }
                            )
                        {
                            guard.protect_stage(&[]);
                            sweep = Instant::now();
                        }
                    }
                }
            })
            .expect("启动演示监控线程");
        state.lock().unwrap().stage_monitor = Some(tx);
    }

    #[cfg(unix)]
    let _signal_guard = signals::SignalGuard::install(Arc::clone(&running), socket_path.clone());

    // Blocking event consumer (0 idle wakeups): wakes only on OS events or channel drop,
    // coalescing bursts of WindowCreated/WindowChanged so one refresh serves the whole burst.
    let event_state = Arc::clone(&state);
    let event_thread = thread::spawn(move || {
        while let Ok(first) = event_rx.recv() {
            let mut batch = vec![first];
            while let Ok(more) = event_rx.try_recv() {
                batch.push(more);
            }
            let mut window_shown = false;
            let mut needs_refresh = false;
            let mut displays_changed = false;
            let mut destroyed = Vec::new();
            let mut move_size_ended = Vec::new();
            let mut last_focus = None;
            for evt in batch {
                match evt {
                    PlatformEvent::FocusChanged(id) => last_focus = Some(id),
                    PlatformEvent::WindowDestroyed(id) => destroyed.push(id),
                    PlatformEvent::MoveSizeEnded(id) => {
                        move_size_ended.push(id);
                        needs_refresh = true;
                    }
                    PlatformEvent::DisplaysChanged => {
                        displays_changed = true;
                        needs_refresh = true;
                    }
                    PlatformEvent::WindowCreated(_) => {
                        window_shown = true;
                        needs_refresh = true;
                    }
                    PlatformEvent::WindowChanged(_) => needs_refresh = true,
                }
            }
            if let Ok(mut guard) = event_state.lock() {
                if window_shown || !destroyed.is_empty() || last_focus.is_some() || displays_changed
                {
                    guard.protect_stage(&destroyed);
                }
                for id in destroyed {
                    guard
                        .engine
                        .index
                        .apply_event(IndexEvent::WindowDestroyed(id));
                    guard.engine.on_window_destroyed(id);
                }
                if displays_changed {
                    guard.engine.on_displays_changed();
                }
                if needs_refresh
                    || last_focus.is_some_and(|id| guard.engine.index.window(id).is_none())
                {
                    guard.refresh_full();
                }
                if !move_size_ended.is_empty()
                    && guard
                        .engine
                        .live_group
                        .as_ref()
                        .is_some_and(|g| move_size_ended.iter().any(|&id| g.contains(id)))
                {
                    let now = guard.now_ms();
                    guard.engine.check_live_group_drift(now);
                }
                if let Some(id) = last_focus {
                    guard.engine.index.apply_event(IndexEvent::FocusChanged(id));
                    let now = guard.now_ms();
                    if let CoActivateDecision::RaiseFollowers { leader, followers } =
                        guard.engine.evaluate_live_group_coactivate(id, now)
                    {
                        let _ = guard.driver.raise_behind(leader, &followers);
                    }
                }
            }
        }
    });

    let rpc_state = Arc::clone(&state);
    let rpc_running = Arc::clone(&running);
    let rpc_socket = socket_path.clone();
    let handler = Arc::new(move |req: Request| {
        if matches!(req.command, Command::Shutdown) {
            rpc_running.store(false, Ordering::SeqCst);
            ipc::wake_shutdown(&rpc_socket);
            return Response {
                id: req.id,
                payload: Ok(ResponsePayload::Ack),
            };
        }
        let payload = match rpc_state.lock() {
            Ok(mut guard) => guard.handle_command(req.command, &rpc_running, &rpc_socket),
            Err(_) => Err(err("lock-poisoned", "守护进程内部状态异常".into())),
        };
        Response {
            id: req.id,
            payload,
        }
    });

    tracing::info!(
        "panesetd {} listening on {}",
        env!("CARGO_PKG_VERSION"),
        socket_path.display()
    );
    #[cfg(windows)]
    paneset_platform::windows::release_startup_memory();
    if let Err(err) = server.serve(Arc::clone(&running), handler) {
        tracing::error!("IPC server exited with error: {err}");
        std::process::exit(1);
    }

    running.store(false, Ordering::SeqCst);
    // Drop the platform event stream first so event_tx closes and event_thread exits immediately.
    drop(event_guard.take());
    let _ = event_thread.join();
    if let Ok(mut guard) = state.lock() {
        guard.shutdown_cleanup();
    }
}
