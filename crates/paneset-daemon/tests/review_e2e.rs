use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};

use paneset_platform::mock::{MOCK_STATE_FILE_ENV, MockDesktopSnapshot};
use paneset_protocol::{
    ArrangementKind, Command as RpcCommand, DisplayId, Rect, Request, Response, ResponsePayload,
    WindowId,
};

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("ps-review-{tag}-{}", std::process::id()));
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
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn spawn_daemon_with_override(
    socket: &Path,
    state_dir: &Path,
    override_file: &Path,
) -> DaemonGuard {
    let child = Command::new(env!("CARGO_BIN_EXE_panesetd"))
        .arg("--mock")
        .arg("--no-watchdog")
        .arg("--socket")
        .arg(socket)
        .arg("--state-dir")
        .arg(state_dir)
        .env(MOCK_STATE_FILE_ENV, override_file)
        .spawn()
        .expect("spawn panesetd");
    DaemonGuard(Some(child))
}

fn send_rpc(socket: &Path, command: RpcCommand) -> std::io::Result<Response> {
    #[cfg(unix)]
    let stream = std::os::unix::net::UnixStream::connect(socket)?;
    #[cfg(windows)]
    let stream = {
        let mut last_err = None;
        let mut opened = None;
        for _ in 0..20 {
            match fs::OpenOptions::new().read(true).write(true).open(socket) {
                Ok(f) => {
                    opened = Some(f);
                    break;
                }
                Err(e) => {
                    last_err = Some(e);
                    thread::sleep(Duration::from_millis(20));
                }
            }
        }
        match opened {
            Some(f) => f,
            None => return Err(last_err.unwrap()),
        }
    };

    exchange(stream, 1, command)
}

fn exchange(
    mut stream: impl std::io::Read + Write,
    id: u64,
    command: RpcCommand,
) -> std::io::Result<Response> {
    let mut line = serde_json::to_string(&Request { id, command })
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

fn test_socket(dir: &Path, tag: &str) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(format!(
            r"\\.\pipe\paneset-review-{tag}-{}",
            std::process::id()
        ))
    } else {
        dir.join("d.sock")
    }
}

#[test]
fn review_save_omits_titles_and_restores_to_primary_after_external_display_unplug_with_undo() {
    let dir = TempDirGuard::new("unplug");
    let socket = test_socket(&dir.0, "unplug");
    let state_dir = dir.0.join("state");
    let override_file = dir.0.join("mock_state.json");

    let mut daemon = spawn_daemon_with_override(&socket, &state_dir, &override_file);
    wait_for_daemon(&socket);

    let ResponsePayload::Overview(initial) = send_rpc(&socket, RpcCommand::Overview)
        .unwrap()
        .payload
        .unwrap()
    else {
        panic!("expected Overview");
    };
    let init_101 = initial
        .windows
        .iter()
        .find(|w| w.identity.id == WindowId(101))
        .unwrap()
        .bounds;
    let init_103 = initial
        .windows
        .iter()
        .find(|w| w.identity.id == WindowId(103))
        .unwrap()
        .bounds;

    let ResponsePayload::Review(bundle) = send_rpc(
        &socket,
        RpcCommand::PrepareReview {
            window_ids: vec![WindowId(101), WindowId(103)],
            display_id: Some(DisplayId(2)),
            layout: ArrangementKind::Columns,
            gap: Some(12),
        },
    )
    .unwrap()
    .payload
    .unwrap() else {
        panic!("expected Review");
    };

    let json = serde_json::to_string(&bundle).expect("serialize ReviewBundle");
    assert_eq!(bundle.version, 2);
    assert_eq!(bundle.display_id, DisplayId(2));
    assert_eq!(bundle.windows.len(), 2);
    assert!(
        bundle
            .windows
            .iter()
            .all(|w| w.instance.is_some_and(|token| token != 0))
    );
    for forbidden in [
        "\"title\"",
        "\"app_name\"",
        "Q4 Financial Model",
        "Valuation_Summary",
        "Excel",
    ] {
        assert!(
            !json.contains(forbidden),
            "ReviewBundle JSON leaked forbidden token {forbidden}: {json}"
        );
    }

    let unplugged = MockDesktopSnapshot {
        displays: initial
            .displays
            .into_iter()
            .filter(|d| d.id != DisplayId(2))
            .collect(),
        windows: initial.windows,
        foreground: Some(WindowId(101)),
    };
    assert_eq!(unplugged.displays.len(), 1);
    assert_eq!(unplugged.displays[0].id, DisplayId(1));
    fs::write(&override_file, serde_json::to_vec(&unplugged).unwrap()).unwrap();

    let ResponsePayload::Operation(restore_report) =
        send_rpc(&socket, RpcCommand::RestoreReview { bundle })
            .unwrap()
            .payload
            .unwrap()
    else {
        panic!("expected Operation");
    };
    assert!(restore_report.all_succeeded());
    assert!(restore_report.snapshot_id.is_some());

    let ResponsePayload::Overview(after_restore) = send_rpc(&socket, RpcCommand::Overview)
        .unwrap()
        .payload
        .unwrap()
    else {
        panic!("expected Overview");
    };
    let w101 = after_restore
        .windows
        .iter()
        .find(|w| w.identity.id == WindowId(101))
        .unwrap();
    let w103 = after_restore
        .windows
        .iter()
        .find(|w| w.identity.id == WindowId(103))
        .unwrap();
    assert_eq!(w101.display_id, DisplayId(1));
    assert_eq!(w103.display_id, DisplayId(1));
    assert_eq!(w101.bounds, Rect::new(0, 40, 1274, 1400));
    assert_eq!(w103.bounds, Rect::new(1286, 40, 1274, 1400));

    let ResponsePayload::Operation(undo_report) = send_rpc(&socket, RpcCommand::Undo { steps: 1 })
        .unwrap()
        .payload
        .unwrap()
    else {
        panic!("expected Operation");
    };
    assert!(undo_report.all_succeeded());

    let ResponsePayload::Overview(after_undo) = send_rpc(&socket, RpcCommand::Overview)
        .unwrap()
        .payload
        .unwrap()
    else {
        panic!("expected Overview");
    };
    assert_eq!(
        after_undo
            .windows
            .iter()
            .find(|w| w.identity.id == WindowId(101))
            .unwrap()
            .bounds,
        init_101
    );
    assert_eq!(
        after_undo
            .windows
            .iter()
            .find(|w| w.identity.id == WindowId(103))
            .unwrap()
            .bounds,
        init_103
    );

    let _ = send_rpc(&socket, RpcCommand::Shutdown).unwrap();
    daemon.wait_success();
}

#[test]
fn review_restore_rejects_recreated_same_title_window_with_review_stale() {
    let dir = TempDirGuard::new("stale");
    let socket = test_socket(&dir.0, "stale");
    let state_dir = dir.0.join("state");
    let override_file = dir.0.join("mock_state.json");

    let mut daemon = spawn_daemon_with_override(&socket, &state_dir, &override_file);
    wait_for_daemon(&socket);

    let ResponsePayload::Overview(initial) = send_rpc(&socket, RpcCommand::Overview)
        .unwrap()
        .payload
        .unwrap()
    else {
        panic!("expected Overview");
    };
    let init_101 = initial
        .windows
        .iter()
        .find(|w| w.identity.id == WindowId(101))
        .unwrap()
        .bounds;
    let init_103 = initial
        .windows
        .iter()
        .find(|w| w.identity.id == WindowId(103))
        .unwrap()
        .bounds;

    let ResponsePayload::Review(bundle) = send_rpc(
        &socket,
        RpcCommand::PrepareReview {
            window_ids: vec![WindowId(101), WindowId(103)],
            display_id: Some(DisplayId(2)),
            layout: ArrangementKind::Columns,
            gap: Some(12),
        },
    )
    .unwrap()
    .payload
    .unwrap() else {
        panic!("expected Review");
    };

    let mut mutated_windows = initial.windows;
    let win_103 = mutated_windows
        .iter_mut()
        .find(|w| w.identity.id == WindowId(103))
        .unwrap();
    assert_eq!(win_103.title, "Valuation_Summary.xlsx");
    assert_eq!(win_103.app_name, "Excel");
    win_103.identity.started_ticks += 9_000;
    win_103.identity.generation = 0;

    let recreated = MockDesktopSnapshot {
        displays: initial.displays,
        windows: mutated_windows,
        foreground: Some(WindowId(101)),
    };
    fs::write(&override_file, serde_json::to_vec(&recreated).unwrap()).unwrap();

    let resp = send_rpc(&socket, RpcCommand::RestoreReview { bundle }).unwrap();
    let err = resp
        .payload
        .expect_err("recreated same-title window must be rejected");
    assert_eq!(err.code, "review-stale");

    let ResponsePayload::Overview(after_reject) = send_rpc(&socket, RpcCommand::Overview)
        .unwrap()
        .payload
        .unwrap()
    else {
        panic!("expected Overview");
    };
    assert_eq!(
        after_reject
            .windows
            .iter()
            .find(|w| w.identity.id == WindowId(101))
            .unwrap()
            .bounds,
        init_101
    );
    assert_eq!(
        after_reject
            .windows
            .iter()
            .find(|w| w.identity.id == WindowId(103))
            .unwrap()
            .bounds,
        init_103
    );

    let _ = send_rpc(&socket, RpcCommand::Shutdown).unwrap();
    daemon.wait_success();
}
