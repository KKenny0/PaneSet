#![cfg(target_os = "macos")]

use std::collections::BTreeSet;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};

use paneset_platform::deterministic_instance_token;
use paneset_protocol::{
    Command as RpcCommand, HideMethod, Request, Response, ResponsePayload, StagePhase,
    WatchdogState, WindowId,
};

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("ps-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct DaemonGuard(Option<Child>);

impl DaemonGuard {
    fn id(&self) -> u32 {
        self.0.as_ref().expect("daemon already reaped").id()
    }

    fn wait_success(&mut self) {
        let status = self
            .0
            .take()
            .expect("daemon already reaped")
            .wait()
            .expect("wait daemon exit");
        assert!(status.success(), "daemon exited with {status}");
    }
}

impl Drop for DaemonGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let pid = child.id();
            for child_pid in child_pids(pid) {
                unsafe {
                    libc::kill(child_pid as libc::pid_t, libc::SIGKILL);
                }
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn child_pids(parent_pid: u32) -> Vec<u32> {
    const PROC_PPID_ONLY: u32 = 6;
    let mut buf = vec![0 as libc::pid_t; 64];
    let bytes = unsafe {
        libc::proc_listpids(
            PROC_PPID_ONLY,
            parent_pid,
            buf.as_mut_ptr().cast::<libc::c_void>(),
            (buf.len() * std::mem::size_of::<libc::pid_t>()) as libc::c_int,
        )
    };
    if bytes <= 0 {
        return Vec::new();
    }
    let count = (bytes as usize) / std::mem::size_of::<libc::pid_t>();
    buf[..count]
        .iter()
        .copied()
        .filter(|&pid| pid > 0)
        .map(|pid| pid as u32)
        .collect()
}

fn send_rpc(socket: &Path, command: RpcCommand) -> std::io::Result<Response> {
    let mut stream = UnixStream::connect(socket)?;
    let mut line = serde_json::to_string(&Request { id: 1, command })
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    line.push('\n');
    stream.write_all(line.as_bytes())?;
    stream.flush()?;

    let mut resp = String::new();
    let mut reader = BufReader::new(stream);
    reader.read_line(&mut resp)?;
    serde_json::from_str(&resp).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

fn wait_for_daemon(socket: &Path) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Ok(resp) = send_rpc(socket, RpcCommand::Ping)
            && matches!(resp.payload, Ok(ResponsePayload::Pong))
        {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("daemon did not become ready on {}", socket.display());
}

fn read_watchdog_state(path: &Path) -> WatchdogState {
    serde_json::from_slice(&fs::read(path).expect("read watchdog.json")).expect("parse watchdog")
}

#[test]
fn macos_stage_lifecycle_generation_consistency_and_watchdog_loss() {
    let panesetd = PathBuf::from(env!("CARGO_BIN_EXE_panesetd"));
    let sibling_watchdog = panesetd.with_file_name("paneset-watchdog");
    if !sibling_watchdog.exists() {
        let is_release = panesetd
            .parent()
            .and_then(|p| p.file_name())
            .is_some_and(|name| name == "release");
        let mut build = Command::new(env!("CARGO"));
        build.args(["build", "--bin", "paneset-watchdog", "--locked"]);
        if is_release {
            build.arg("--release");
        }
        let status = build.status().expect("build sibling paneset-watchdog");
        assert!(status.success(), "failed to build sibling paneset-watchdog");
    }
    assert!(
        sibling_watchdog.exists(),
        "sibling paneset-watchdog binary not found at {}",
        sibling_watchdog.display()
    );

    let dir = TempDirGuard::new("e2e");
    let socket = dir.0.join("panesetd.sock");
    let state_dir = dir.0.join("state");
    let watchdog_path = state_dir.join("watchdog.json");

    let mut daemon = DaemonGuard(Some(
        Command::new(&panesetd)
            .arg("--mock")
            .arg("--enable-stage")
            .arg("--socket")
            .arg(&socket)
            .arg("--state-dir")
            .arg(&state_dir)
            .spawn()
            .expect("spawn panesetd"),
    ));
    wait_for_daemon(&socket);

    let ready_deadline = Instant::now() + Duration::from_secs(2);
    let mut status_ready = false;
    while Instant::now() < ready_deadline {
        let ResponsePayload::Status(status) = send_rpc(&socket, RpcCommand::Status)
            .unwrap()
            .payload
            .unwrap()
        else {
            panic!("expected Status");
        };
        if status.watchdog_ready {
            status_ready = true;
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(status_ready, "Status must report watchdog_ready: true");

    let overview = || match send_rpc(&socket, RpcCommand::Overview)
        .unwrap()
        .payload
        .unwrap()
    {
        ResponsePayload::Overview(view) => view,
        other => panic!("unexpected payload: {other:?}"),
    };
    let initial_overview = overview();
    let win_101 = initial_overview
        .windows
        .iter()
        .find(|w| w.identity.id == WindowId(101))
        .unwrap()
        .clone();
    let win_102 = initial_overview
        .windows
        .iter()
        .find(|w| w.identity.id == WindowId(102))
        .unwrap()
        .clone();
    let win_103 = initial_overview
        .windows
        .iter()
        .find(|w| w.identity.id == WindowId(103))
        .unwrap()
        .clone();
    let expected_token_101 = deterministic_instance_token(&win_101.identity);

    let ResponsePayload::StageCheck(check) = send_rpc(
        &socket,
        RpcCommand::StageCheck {
            allow: vec![WindowId(101)],
        },
    )
    .unwrap()
    .payload
    .unwrap() else {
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
    assert!(check.elevated.is_empty());
    assert!(check.unavailable.is_empty());
    assert!(check.watchdog_ready);

    let ResponsePayload::Stage(entered) = send_rpc(
        &socket,
        RpcCommand::StageEnter {
            allow: vec![WindowId(101)],
        },
    )
    .unwrap()
    .payload
    .unwrap() else {
        panic!("expected StageStatus");
    };
    assert_eq!(entered.phase, StagePhase::Active);
    assert_eq!(entered.allowed, vec![WindowId(101)]);
    assert_eq!(
        entered.hidden.iter().copied().collect::<BTreeSet<_>>(),
        [WindowId(102), WindowId(103)].into_iter().collect()
    );
    assert!(entered.blocked.is_empty());
    assert_eq!(entered.sources.len(), 1);
    assert_eq!(entered.sources[0].identity, win_101.identity);
    assert_eq!(entered.sources[0].token, expected_token_101);

    let persisted = read_watchdog_state(&watchdog_path);
    assert_eq!(persisted.daemon_pid, daemon.id());
    assert!(!persisted.clean_shutdown);
    assert_eq!(persisted.hidden_windows.len(), 2);
    for (id, expected_bounds) in [
        (WindowId(102), win_102.bounds),
        (WindowId(103), win_103.bounds),
    ] {
        let rec = persisted
            .hidden_windows
            .iter()
            .find(|r| r.window_id == id)
            .expect("persisted hidden record");
        assert_eq!(rec.method, HideMethod::MacCornerPark);
        assert_eq!(rec.restore_bounds, Some(expected_bounds));
    }

    let during_stage = overview();
    assert!(
        !during_stage
            .windows
            .iter()
            .find(|w| w.identity.id == WindowId(101))
            .unwrap()
            .hidden_by_paneset
    );
    assert!(
        during_stage
            .windows
            .iter()
            .find(|w| w.identity.id == WindowId(102))
            .unwrap()
            .hidden_by_paneset
    );
    assert!(
        during_stage
            .windows
            .iter()
            .find(|w| w.identity.id == WindowId(103))
            .unwrap()
            .hidden_by_paneset
    );

    let ResponsePayload::Stage(released) = send_rpc(
        &socket,
        RpcCommand::StageRelease {
            window_id: WindowId(102),
        },
    )
    .unwrap()
    .payload
    .unwrap() else {
        panic!("expected StageStatus");
    };
    assert_eq!(released.phase, StagePhase::Active);
    assert_eq!(
        released.allowed.iter().copied().collect::<BTreeSet<_>>(),
        [WindowId(101), WindowId(102)].into_iter().collect()
    );
    assert_eq!(released.hidden, vec![WindowId(103)]);

    let after_release = overview();
    assert!(
        !after_release
            .windows
            .iter()
            .find(|w| w.identity.id == WindowId(102))
            .unwrap()
            .hidden_by_paneset
    );
    assert!(
        after_release
            .windows
            .iter()
            .find(|w| w.identity.id == WindowId(103))
            .unwrap()
            .hidden_by_paneset
    );
    let persisted_after_release = read_watchdog_state(&watchdog_path);
    assert_eq!(persisted_after_release.hidden_windows.len(), 1);
    assert_eq!(
        persisted_after_release.hidden_windows[0].window_id,
        WindowId(103)
    );

    let ResponsePayload::Stage(exited) = send_rpc(&socket, RpcCommand::StageExit)
        .unwrap()
        .payload
        .unwrap()
    else {
        panic!("expected StageStatus");
    };
    assert_eq!(exited.phase, StagePhase::Idle);
    assert!(exited.allowed.is_empty());
    assert!(exited.hidden.is_empty());

    let after_exit = overview();
    let w103_restored = after_exit
        .windows
        .iter()
        .find(|w| w.identity.id == WindowId(103))
        .unwrap();
    assert!(!w103_restored.hidden_by_paneset);
    assert_eq!(w103_restored.bounds, win_103.bounds);
    assert!(
        read_watchdog_state(&watchdog_path)
            .hidden_windows
            .is_empty()
    );

    let ResponsePayload::Stage(reentered) = send_rpc(
        &socket,
        RpcCommand::StageEnter {
            allow: vec![WindowId(101)],
        },
    )
    .unwrap()
    .payload
    .unwrap() else {
        panic!("expected StageStatus");
    };
    assert_eq!(reentered.phase, StagePhase::Active);

    let watchdogs = child_pids(daemon.id());
    assert_eq!(
        watchdogs.len(),
        1,
        "expected exactly one child paneset-watchdog, found {watchdogs:?}"
    );
    unsafe {
        libc::kill(watchdogs[0] as libc::pid_t, libc::SIGKILL);
    }

    let loss_deadline = Instant::now() + Duration::from_secs(1);
    let mut auto_exited = false;
    while Instant::now() < loss_deadline {
        let ResponsePayload::Stage(st) = send_rpc(&socket, RpcCommand::StageStatus)
            .unwrap()
            .payload
            .unwrap()
        else {
            panic!("expected StageStatus");
        };
        if st.phase == StagePhase::Idle && st.hidden.is_empty() {
            auto_exited = true;
            break;
        }
        thread::sleep(Duration::from_millis(25));
    }
    assert!(
        auto_exited,
        "stage-monitor must auto-exit Stage Mode within 1s after watchdog SIGKILL"
    );

    let after_loss = overview();
    assert!(after_loss.windows.iter().all(|w| !w.hidden_by_paneset));
    assert!(
        read_watchdog_state(&watchdog_path)
            .hidden_windows
            .is_empty()
    );

    let ResponsePayload::Status(post_loss_status) = send_rpc(&socket, RpcCommand::Status)
        .unwrap()
        .payload
        .unwrap()
    else {
        panic!("expected Status");
    };
    assert!(!post_loss_status.watchdog_ready);
    assert!(
        child_pids(daemon.id()).is_empty(),
        "exited paneset-watchdog must be reaped without leaving a zombie child"
    );

    let _ = send_rpc(&socket, RpcCommand::Shutdown).unwrap();
    daemon.wait_success();
}
