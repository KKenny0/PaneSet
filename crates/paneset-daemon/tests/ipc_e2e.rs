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
    let stream = std::os::unix::net::UnixStream::connect(socket)?;
    #[cfg(windows)]
    let stream = {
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

#[test]
fn quick_arrangements_apply_requested_gap_and_preserve_layout_on_error() {
    let socket = test_socket("quick-gap");
    let dir = std::env::temp_dir().join(format!("paneset-gap-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut daemon = spawn_daemon(&socket, &dir);
    wait_for_daemon(&socket);

    let place = RpcCommand::PlaceWindow {
        window_id: WindowId(101),
        display_id: DisplayId(2),
        template: ZoneTemplate::TwoColumns,
        zone_index: 0,
        gap: Some(28),
        pre_drag: None,
    };
    let ResponsePayload::Operation(op) = send_rpc(&socket, place).unwrap().payload.unwrap() else {
        panic!("expected placement");
    };
    assert!(op.all_succeeded());

    let overview = || match send_rpc(&socket, RpcCommand::Overview)
        .unwrap()
        .payload
        .unwrap()
    {
        ResponsePayload::Overview(view) => view,
        other => panic!("unexpected payload: {other:?}"),
    };
    let initial = overview();
    let moved = initial
        .windows
        .iter()
        .find(|w| w.identity.id == WindowId(101))
        .unwrap();
    assert_eq!(moved.display_id, DisplayId(2));
    assert_eq!(moved.bounds.width, 946);

    for (command, error_code) in [
        (
            serde_json::json!({"type":"arrange-mru","count":2,"display_id":2,"kind":"columns"}),
            "mru-failed",
        ),
        (
            serde_json::json!({"type":"arrange-screen","display_id":2,"kind":"columns"}),
            "screen-failed",
        ),
        (
            serde_json::json!({"type":"arrange-screen","fallback_display":1,"kind":"columns"}),
            "screen-failed",
        ),
    ] {
        let apply = |gap: Option<i32>| {
            let mut request = command.clone();
            if let Some(px) = gap {
                request["gap"] = px.into();
            }
            send_rpc(&socket, serde_json::from_value(request).unwrap())
                .unwrap()
                .payload
        };
        for (gap, expected) in [(Some(27), 27), (Some(0), 0), (None, 12)] {
            let ResponsePayload::Operation(op) = apply(gap).unwrap() else {
                panic!("expected operation");
            };
            assert!(op.all_succeeded());
            let mut panes: Vec<_> = overview()
                .windows
                .into_iter()
                .filter(|w| w.display_id == DisplayId(2))
                .map(|w| w.bounds)
                .collect();
            panes.sort_by_key(|r| r.x);
            assert_eq!(panes.len(), 2);
            assert_eq!(
                i64::from(panes[1].x) - panes[0].right(),
                expected,
                "{command}"
            );
        }

        let before = overview();
        for gap in [-1, 1441, i32::MAX] {
            assert_eq!(apply(Some(gap)).unwrap_err().code, error_code);
            assert_eq!(overview(), before);
        }
    }
    send_rpc(&socket, RpcCommand::Shutdown).unwrap();
    daemon.wait_success();
    fs::remove_dir_all(dir).unwrap();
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

    match send_rpc(&socket, RpcCommand::Overview)
        .unwrap()
        .payload
        .unwrap()
    {
        ResponsePayload::Overview(view) => {
            assert_eq!(view.displays.len(), 2);
            assert!(view.windows.len() >= 3);
            assert!(view.snapshots.is_empty());
        }
        other => panic!("unexpected payload: {other:?}"),
    }

    // 2. MRU 2-window zero-selection arrange
    match send_rpc(
        &socket,
        RpcCommand::ArrangeMru {
            count: 2,
            display_id: None,
            kind: ArrangementKind::Columns,
            gap: None,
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

#[test]
fn mock_daemon_ipc_live_group_create_resize_swap_dissolve() {
    let socket = test_socket("lg-e2e");
    let state_dir =
        std::env::temp_dir().join(format!("paneset-lg-e2e-state-{}", std::process::id()));
    let _ = fs::remove_dir_all(&state_dir);

    let mut daemon = spawn_daemon(&socket, &state_dir);
    wait_for_daemon(&socket);

    // 1. Create 2-window LiveGroup
    match send_rpc(
        &socket,
        RpcCommand::LiveGroupCreate {
            window_ids: vec![WindowId(101), WindowId(102)],
            display_id: Some(DisplayId(1)),
            kind: ArrangementKind::Columns,
            gap: Some(12),
        },
    )
    .unwrap()
    .payload
    .unwrap()
    {
        ResponsePayload::LiveGroupOperation { report, group } => {
            assert!(report.all_succeeded());
            let g = group.expect("active live group");
            assert_eq!(g.member_ids, vec![WindowId(101), WindowId(102)]);
            assert_eq!(g.seams.len(), 1);
            assert_eq!(g.seams[0].ratio_bps, 5000);
        }
        other => panic!("unexpected payload: {other:?}"),
    }

    // 2. Fast-path resize near 67% magnetic detent
    match send_rpc(
        &socket,
        RpcCommand::LiveGroupResize {
            seam_index: 0,
            ratio_bps: 6600,
            commit: false,
        },
    )
    .unwrap()
    .payload
    .unwrap()
    {
        ResponsePayload::LiveGroupOperation { report, group } => {
            assert!(report.all_succeeded());
            let g = group.expect("live group after resize");
            assert_eq!(g.seams[0].ratio_bps, 6667);
            assert_eq!(g.seams[0].detent_label.as_deref(), Some("2 : 1 主辅"));
        }
        other => panic!("unexpected payload: {other:?}"),
    }

    // 3. Commit resize + swap
    match send_rpc(&socket, RpcCommand::LiveGroupSwap)
        .unwrap()
        .payload
        .unwrap()
    {
        ResponsePayload::LiveGroupOperation { report, group } => {
            assert!(report.all_succeeded());
            let g = group.expect("live group after swap");
            assert_eq!(g.member_ids, vec![WindowId(102), WindowId(101)]);
        }
        other => panic!("unexpected payload: {other:?}"),
    }

    // 4. Dissolve with restore
    match send_rpc(&socket, RpcCommand::LiveGroupDissolve { restore: true })
        .unwrap()
        .payload
        .unwrap()
    {
        ResponsePayload::LiveGroupOperation { report, group } => {
            assert!(report.all_succeeded());
            assert!(group.is_none());
        }
        other => panic!("unexpected payload: {other:?}"),
    }

    // 5. Verify no active live group remains
    match send_rpc(&socket, RpcCommand::LiveGroupGet)
        .unwrap()
        .payload
        .unwrap()
    {
        ResponsePayload::LiveGroup(None) => {}
        other => panic!("expected None live group, got {other:?}"),
    }

    let _ = send_rpc(&socket, RpcCommand::Shutdown).unwrap();
    daemon.wait_success();
    let _ = fs::remove_dir_all(&state_dir);
}

#[cfg(windows)]
fn spawn_windows_daemon(socket: &Path, dir: &Path) -> DaemonGuard {
    let daemon = DaemonGuard(
        Command::new(env!("CARGO_BIN_EXE_panesetd"))
            .arg("--no-watchdog")
            .arg("--socket")
            .arg(socket)
            .arg("--state-dir")
            .arg(dir)
            .spawn()
            .unwrap(),
    );
    wait_for_daemon(socket);
    daemon
}

#[cfg(windows)]
#[test]
fn concurrent_clients_receive_their_own_complete_replies() {
    use paneset_platform::windows::connect_pipe;

    let socket = test_socket("concurrent");
    let dir = std::env::temp_dir().join(format!("paneset-concurrent-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let mut daemon = spawn_windows_daemon(&socket, &dir);
    let barrier = std::sync::Barrier::new(6);
    let connect = || connect_pipe(&socket, Duration::from_secs(1)).unwrap();
    thread::scope(|scope| {
        for worker in 0..6 {
            let barrier = &barrier;
            scope.spawn(move || {
                barrier.wait();
                for n in 0..240 {
                    let id = worker * 240 + n;
                    let ping = n % 2 == 0;
                    let command = if ping {
                        RpcCommand::Ping
                    } else {
                        RpcCommand::StageStatus
                    };
                    let reply = exchange(connect(), id, command).unwrap();
                    assert_eq!(reply.id, id);
                    assert!(matches!(
                        (ping, reply.payload.unwrap()),
                        (true, ResponsePayload::Pong) | (false, ResponsePayload::Stage(_))
                    ));
                }
            });
        }
    });
    send_rpc(&socket, RpcCommand::Shutdown).unwrap();
    daemon.wait_success();
}

#[cfg(windows)]
#[test]
fn stage_check_preserves_hidden_window_and_reports_missing_watchdog() {
    use std::ptr::null_mut;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, IsWindowVisible, WS_OVERLAPPEDWINDOW,
    };

    let socket = test_socket("stage-check");
    let dir = std::env::temp_dir().join(format!("paneset-stage-check-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let mut daemon = spawn_windows_daemon(&socket, &dir);
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            windows_sys::core::w!("STATIC"),
            windows_sys::core::w!("Stage check"),
            WS_OVERLAPPEDWINDOW,
            -32000,
            -32000,
            240,
            180,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    assert!(!hwnd.is_null());
    let id = WindowId(hwnd as usize as u64);
    let check = |allow| {
        send_rpc(&socket, RpcCommand::StageCheck { allow })
            .unwrap()
            .payload
    };
    assert!(check(vec![]).is_err());
    assert!(check(vec![id, id]).is_err());
    let ResponsePayload::StageCheck(report) = check(vec![id]).unwrap() else {
        panic!("expected stage check");
    };
    assert_eq!(report.unavailable, [id]);
    assert!(report.allowed.is_empty());
    assert!(!report.watchdog_ready);
    let overview = |command| {
        let ResponsePayload::Overview(view) = send_rpc(&socket, command).unwrap().payload.unwrap()
        else {
            panic!("expected overview");
        };
        view.windows.into_iter().find(|w| w.identity.id == id)
    };
    assert!(overview(RpcCommand::HudOverview).is_none());
    assert!(overview(RpcCommand::Overview).is_none());
    assert_eq!(unsafe { IsWindowVisible(hwnd) }, 0);
    assert_ne!(unsafe { DestroyWindow(hwnd) }, 0);
    send_rpc(&socket, RpcCommand::Shutdown).unwrap();
    daemon.wait_success();
}
