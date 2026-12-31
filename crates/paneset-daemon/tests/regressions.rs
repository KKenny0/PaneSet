use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};

use paneset_protocol::{
    ArrangementKind, Command as RpcCommand, DisplayId, HiddenWindowRecord, HideMethod, Rect,
    Request, Response, ResponsePayload, WatchdogState, WindowId, ZoneTemplate,
};

struct DaemonGuard(Child);

impl DaemonGuard {
    fn id(&self) -> u32 {
        self.0.id()
    }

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
        PathBuf::from(format!(r"\\.\pipe\paneset-reg-{tag}-{pid}"))
    } else {
        std::env::temp_dir().join(format!("paneset-reg-{tag}-{pid}.sock"))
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

fn wait_ready(socket: &Path) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Ok(resp) = send_rpc(socket, RpcCommand::Ping)
            && matches!(resp.payload, Ok(ResponsePayload::Pong))
        {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("daemon not ready on {}", socket.display());
}

#[test]
fn finding_6_huge_mru_count_does_not_brick_daemon() {
    let socket = test_socket("mru-max");
    let dir = std::env::temp_dir().join(format!("paneset-reg-mrumax-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let mut daemon = spawn_daemon(&socket, &dir);
    wait_ready(&socket);

    let mru = send_rpc(
        &socket,
        RpcCommand::ArrangeMru {
            count: usize::MAX,
            display_id: None,
            kind: ArrangementKind::Automatic,
            gap: None,
        },
    )
    .unwrap();
    assert!(mru.payload.is_ok(), "huge count should clamp safely");

    let ping = send_rpc(&socket, RpcCommand::Ping).unwrap();
    assert!(matches!(ping.payload, Ok(ResponsePayload::Pong)));

    let shut = send_rpc(&socket, RpcCommand::Shutdown).unwrap();
    assert!(matches!(shut.payload, Ok(ResponsePayload::Ack)));
    daemon.wait_success();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn finding_7_duplicate_daemon_does_not_clobber_watchdog_state() {
    let socket = test_socket("dup-wd");
    let dir = std::env::temp_dir().join(format!("paneset-reg-dupwd-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let mut d1 = spawn_daemon(&socket, &dir);
    wait_ready(&socket);

    let wd_path = dir.join("watchdog.json");
    let sentinel = WatchdogState {
        daemon_pid: d1.id(),
        clean_shutdown: false,
        hidden_windows: vec![HiddenWindowRecord {
            window_id: WindowId(777),
            pid: 4242,
            restore_bounds: Some(Rect::new(10, 20, 800, 600)),
            method: HideMethod::MacCornerPark,
        }],
    };
    fs::write(&wd_path, serde_json::to_vec(&sentinel).unwrap()).unwrap();

    let status2 = Command::new(env!("CARGO_BIN_EXE_panesetd"))
        .arg("--mock")
        .arg("--no-watchdog")
        .arg("--socket")
        .arg(&socket)
        .arg("--state-dir")
        .arg(&dir)
        .status()
        .expect("run duplicate daemon");
    assert!(!status2.success(), "duplicate daemon must fail to bind");

    let after: WatchdogState =
        serde_json::from_slice(&fs::read(&wd_path).expect("watchdog.json must remain")).unwrap();
    assert_eq!(after, sentinel);

    let _ = send_rpc(&socket, RpcCommand::Shutdown);
    d1.wait_success();
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn finding_12_socket_flag_refuses_to_delete_regular_file() {
    let dir = std::env::temp_dir().join(format!("paneset-reg-file-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let important = dir.join("important.txt");
    fs::write(&important, "DO NOT DELETE").unwrap();

    let status = Command::new(env!("CARGO_BIN_EXE_panesetd"))
        .arg("--mock")
        .arg("--no-watchdog")
        .arg("--socket")
        .arg(&important)
        .arg("--state-dir")
        .arg(&dir)
        .status()
        .expect("run panesetd");
    assert!(!status.success(), "must refuse non-socket regular file");
    assert_eq!(fs::read_to_string(&important).unwrap(), "DO NOT DELETE");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn finding_22_multistep_undo_aggregates_outcomes_and_rejects_zero() {
    let socket = test_socket("undo-multi");
    let dir = std::env::temp_dir().join(format!("paneset-reg-undo-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let mut daemon = spawn_daemon(&socket, &dir);
    wait_ready(&socket);

    assert!(
        send_rpc(
            &socket,
            RpcCommand::ArrangeMru {
                count: 2,
                display_id: None,
                kind: ArrangementKind::Columns,
                gap: None,
            }
        )
        .unwrap()
        .payload
        .is_ok()
    );
    assert!(
        send_rpc(
            &socket,
            RpcCommand::PlaceWindow {
                window_id: WindowId(103),
                display_id: DisplayId(1),
                template: ZoneTemplate::MainAndSide,
                zone_index: 0,
                gap: None,
                pre_drag: None,
            }
        )
        .unwrap()
        .payload
        .is_ok()
    );

    // --steps 0 must error without mutating stack
    let zero = send_rpc(&socket, RpcCommand::Undo { steps: 0 }).unwrap();
    assert!(zero.payload.is_err());

    // --steps 5 with 2 snapshots must restore both steps (3 window outcomes) and succeed
    let over = send_rpc(&socket, RpcCommand::Undo { steps: 5 }).unwrap();
    match over.payload.unwrap() {
        ResponsePayload::Operation(op) => {
            assert_eq!(
                op.outcomes.len(),
                3,
                "must aggregate outcomes across all steps"
            );
        }
        other => panic!("unexpected payload: {other:?}"),
    }

    let _ = send_rpc(&socket, RpcCommand::Shutdown);
    daemon.wait_success();
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn finding_24_sigterm_cleans_socket_and_marks_clean_shutdown() {
    let socket = test_socket("sigterm");
    let dir = std::env::temp_dir().join(format!("paneset-reg-sigterm-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let mut daemon = spawn_daemon(&socket, &dir);
    wait_ready(&socket);

    let pid = daemon.id() as libc::pid_t;
    unsafe {
        libc::kill(pid, libc::SIGTERM);
    }
    daemon.wait_success();

    assert!(!socket.exists(), "SIGTERM must unlink the Unix socket");
    let wd: WatchdogState =
        serde_json::from_slice(&fs::read(dir.join("watchdog.json")).expect("watchdog.json"))
            .unwrap();
    assert!(wd.clean_shutdown, "SIGTERM must mark clean_shutdown=true");
    let _ = fs::remove_dir_all(&dir);
}
