use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};

use paneset_protocol::{
    ArrangementKind, Command as RpcCommand, DisplayId, Request, Response, ResponsePayload,
    WindowId, ZoneTemplate,
};

struct DaemonGuard(Child);

impl DaemonGuard {
    fn wait_success(&mut self) {
        let status = self.0.wait().expect("wait daemon exit");
        assert!(status.success(), "daemon exited with {status}");
    }
}

impl Drop for DaemonGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn test_socket(tag: &str) -> PathBuf {
    let pid = std::process::id();
    if cfg!(windows) {
        PathBuf::from(format!(r"\\.\pipe\paneset-test-{tag}-{pid}"))
    } else {
        std::env::temp_dir().join(format!("paneset-test-{tag}-{pid}.sock"))
    }
}

fn spawn_daemon(socket: &Path, state_dir: &Path) -> DaemonGuard {
    let child = Command::new(env!("CARGO_BIN_EXE_panesetd"))
        .arg("--mock")
        .arg("--no-watchdog")
        .arg("--socket")
        .arg(socket)
        .arg("--state-dir")
        .arg(state_dir)
        .spawn()
        .expect("spawn panesetd");
    DaemonGuard(child)
}

fn send_rpc(socket: &Path, command: RpcCommand) -> std::io::Result<Response> {
    #[cfg(unix)]
    let mut stream = std::os::unix::net::UnixStream::connect(socket)?;
    #[cfg(windows)]
    let mut stream = {
        let mut last_err = None;
        let mut opened = None;
        for _ in 0..20 {
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(socket)
            {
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

#[test]
fn mock_daemon_ipc_full_arrange_mru_undo_and_restart_persistence() {
    let socket = test_socket("e2e");
    let state_dir = std::env::temp_dir().join(format!("paneset-e2e-state-{}", std::process::id()));
    let _ = fs::remove_dir_all(&state_dir);

    let mut daemon = spawn_daemon(&socket, &state_dir);
    wait_for_daemon(&socket);

    // 1. Enumerate displays and windows
    match send_rpc(&socket, RpcCommand::ListDisplays)
        .unwrap()
        .payload
        .unwrap()
    {
        ResponsePayload::Displays(list) => assert_eq!(list.len(), 2),
        other => panic!("unexpected payload: {other:?}"),
    }

    match send_rpc(
        &socket,
        RpcCommand::ListWindows {
            display_id: None,
            include_minimized: false,
        },
    )
    .unwrap()
    .payload
    .unwrap()
    {
        ResponsePayload::Windows(list) => assert_eq!(list.len(), 3),
        other => panic!("unexpected payload: {other:?}"),
    }

    // 2. MRU 2-window zero-selection arrange
    match send_rpc(
        &socket,
        RpcCommand::ArrangeMru {
            count: 2,
            display_id: None,
            kind: ArrangementKind::Columns,
        },
    )
    .unwrap()
    .payload
    .unwrap()
    {
        ResponsePayload::Operation(op) => {
            assert!(op.all_succeeded());
            assert_eq!(op.outcomes.len(), 2);
            assert!(op.snapshot_id.is_some());
        }
        other => panic!("unexpected payload: {other:?}"),
    }

    // 3. Single-window placement adds a second snapshot without overwriting MRU
    match send_rpc(
        &socket,
        RpcCommand::PlaceWindow {
            window_id: WindowId(103),
            display_id: DisplayId(1),
            template: ZoneTemplate::MainAndSide,
            zone_index: 0,
            gap: None,
            pre_drag: None,
        },
    )
    .unwrap()
    .payload
    .unwrap()
    {
        ResponsePayload::Operation(op) => assert!(op.all_succeeded()),
        other => panic!("unexpected payload: {other:?}"),
    }

    match send_rpc(&socket, RpcCommand::ListSnapshots)
        .unwrap()
        .payload
        .unwrap()
    {
        ResponsePayload::Snapshots(list) => assert_eq!(list.len(), 2),
        other => panic!("unexpected payload: {other:?}"),
    }

    // 4. Clean shutdown
    let _ = send_rpc(&socket, RpcCommand::Shutdown).unwrap();
    daemon.wait_success();

    // 5. Restart daemon against same state_dir -> snapshots survive restart!
    let mut daemon2 = spawn_daemon(&socket, &state_dir);
    wait_for_daemon(&socket);

    match send_rpc(&socket, RpcCommand::ListSnapshots)
        .unwrap()
        .payload
        .unwrap()
    {
        ResponsePayload::Snapshots(list) => assert_eq!(list.len(), 2),
        other => panic!("unexpected payload: {other:?}"),
    }

    match send_rpc(&socket, RpcCommand::Undo { steps: 1 })
        .unwrap()
        .payload
        .unwrap()
    {
        ResponsePayload::Operation(op) => assert!(op.all_succeeded()),
        other => panic!("unexpected payload: {other:?}"),
    }

    let _ = send_rpc(&socket, RpcCommand::Shutdown).unwrap();
    daemon2.wait_success();

    let _ = fs::remove_dir_all(&state_dir);
}
