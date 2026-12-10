mod ipc;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command as ProcessCommand};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Instant;

use clap::Parser;
use paneset_core::snapshots::DEFAULT_MAX_SNAPSHOTS;
use paneset_core::{IndexEvent, PaneSetEngine, SnapshotStack, WindowIndex};
use paneset_platform::mock::MockPlatformDriver;
use paneset_platform::{PlatformDriver, PlatformEvent};
use paneset_protocol::{
    Command, DaemonStatus, ErrorPayload, HiddenWindowRecord, Request, Response, ResponsePayload,
    WatchdogState,
};

#[derive(Debug, Parser)]
#[command(
    name = "panesetd",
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
    /// Run with deterministic in-memory mock platform driver (for CI and E2E tests).
    #[arg(long)]
    mock: bool,
}

struct DaemonState {
    engine: PaneSetEngine,
    driver: Box<dyn PlatformDriver>,
    hidden: Vec<HiddenWindowRecord>,
    watchdog_path: PathBuf,
    started_at: Instant,
}

impl DaemonState {
    fn refresh_displays(&mut self) {
        if let Ok(displays) = self.driver.list_displays() {
            self.engine.index.sync_displays(displays);
        }
    }

    fn refresh_full(&mut self) {
        self.refresh_displays();
        if let Ok(windows) = self.driver.list_windows() {
            let fg = self.driver.foreground_window();
            self.engine.index.sync_windows(windows, fg);
        }
    }

    fn write_watchdog_state(&self, clean_shutdown: bool) {
        let state = WatchdogState {
            daemon_pid: std::process::id(),
            clean_shutdown,
            hidden_windows: self.hidden.clone(),
        };
        if let Some(parent) = self.watchdog_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(bytes) = serde_json::to_vec(&state) {
            let tmp = self.watchdog_path.with_extension("json.tmp");
            if fs::write(&tmp, bytes).is_ok() && fs::rename(&tmp, &self.watchdog_path).is_err() {
                let _ = fs::remove_file(&self.watchdog_path);
                let _ = fs::rename(&tmp, &self.watchdog_path);
            }
        }
    }

    fn handle_command(
        &mut self,
        command: Command,
        running: &AtomicBool,
        socket_path: &Path,
    ) -> Result<ResponsePayload, ErrorPayload> {
        match command {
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
                    hidden_count: self.hidden.len(),
                    capabilities: self.driver.capabilities(),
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
            } => {
                self.refresh_full();
                let plan = self
                    .engine
                    .plan_mru(count, display_id, kind)
                    .map_err(|e| err("mru-failed", e.to_string()))?;
                let results = self.driver.apply_batch(&plan.ops);
                let report = self.engine.commit_operation(plan, &results);
                self.refresh_full();
                Ok(ResponsePayload::Operation(report))
            }
            Command::ArrangeScreen { display_id, kind } => {
                self.refresh_full();
                let plan = self
                    .engine
                    .plan_screen(display_id, kind)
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
                let report = self.engine.commit_operation(plan, &results);
                self.refresh_full();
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
                    self.refresh_full();
                    let planned = self
                        .engine
                        .plan_undo()
                        .map_err(|e| err("undo-failed", e.to_string()))?;
                    let results = self.driver.apply_batch(&planned.ops);
                    let report = self.engine.commit_undo(planned, &results);
                    self.refresh_full();
                    all_outcomes.extend(report.outcomes);
                    executed_steps += 1;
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
            Command::Shutdown => {
                running.store(false, Ordering::SeqCst);
                ipc::wake_shutdown(socket_path);
                Ok(ResponsePayload::Ack)
            }
        }
    }

    fn shutdown_cleanup(&mut self) {
        if !self.hidden.is_empty() {
            let _ = self.driver.unhide_windows(&self.hidden);
            self.hidden.clear();
        }
        let _ = self.engine.snapshots.persist();
        self.write_watchdog_state(true);
    }
}

fn err(code: &str, message: String) -> ErrorPayload {
    ErrorPayload {
        code: code.into(),
        message,
    }
}

fn default_state_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(base) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(base).join("PaneSet").join("v2");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("paneset-v2");
    }
    std::env::temp_dir().join("paneset-v2")
}

fn spawn_watchdog(state_path: &Path) -> Option<Child> {
    let exe = std::env::current_exe().ok()?;
    let sibling = exe.with_file_name(if cfg!(windows) {
        "paneset-watchdog.exe"
    } else {
        "paneset-watchdog"
    });
    if !sibling.exists() {
        return None;
    }
    let mut cmd = ProcessCommand::new(sibling);
    cmd.arg("--pid")
        .arg(std::process::id().to_string())
        .arg("--state")
        .arg(state_path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn().ok()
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
        Box::new(MockPlatformDriver::with_sample_desktop())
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

    let mut initial = DaemonState {
        engine: PaneSetEngine::new(WindowIndex::new(), snapshots),
        driver,
        hidden: Vec::new(),
        watchdog_path: watchdog_path.clone(),
        started_at: Instant::now(),
    };
    initial.refresh_full();
    initial.write_watchdog_state(false);

    let _watchdog = if args.no_watchdog {
        None
    } else {
        spawn_watchdog(&watchdog_path)
    };

    let state = Arc::new(Mutex::new(initial));
    let running = Arc::new(AtomicBool::new(true));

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
            let mut needs_refresh = false;
            let mut destroyed = Vec::new();
            let mut last_focus = None;
            for evt in batch {
                match evt {
                    PlatformEvent::FocusChanged(id) => last_focus = Some(id),
                    PlatformEvent::WindowDestroyed(id) => destroyed.push(id),
                    PlatformEvent::WindowCreated(_)
                    | PlatformEvent::WindowChanged(_)
                    | PlatformEvent::DisplaysChanged => needs_refresh = true,
                }
            }
            if let Ok(mut guard) = event_state.lock() {
                for id in destroyed {
                    guard
                        .engine
                        .index
                        .apply_event(IndexEvent::WindowDestroyed(id));
                }
                if needs_refresh
                    || last_focus.is_some_and(|id| guard.engine.index.window(id).is_none())
                {
                    guard.refresh_full();
                }
                if let Some(id) = last_focus {
                    guard.engine.index.apply_event(IndexEvent::FocusChanged(id));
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
