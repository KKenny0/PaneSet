use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use paneset_protocol::{HiddenWindowRecord, HideMethod, Rect, WatchdogState, WindowId};

fn watchdog_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_paneset-watchdog"))
}

#[test]
fn watchdog_recovers_hidden_windows_when_monitored_process_crashes() {
    let dir = std::env::temp_dir().join(format!("paneset-wd-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    // Spawn a short-lived dummy process that we will kill abruptly.
    let mut dummy = if cfg!(windows) {
        Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 >NUL"])
            .spawn()
            .expect("spawn dummy cmd")
    } else {
        Command::new("sleep")
            .arg("30")
            .spawn()
            .expect("spawn dummy sleep")
    };
    let dummy_pid = dummy.id();

    let state_path = dir.join("watchdog.json");
    let log_path = dir.join("recovered.log");
    let state = WatchdogState {
        daemon_pid: dummy_pid,
        clean_shutdown: false,
        hidden_windows: vec![
            HiddenWindowRecord {
                window_id: WindowId(777),
                pid: 42,
                restore_bounds: Some(Rect::new(10, 20, 800, 600)),
                method: HideMethod::MacCornerPark,
            },
            HiddenWindowRecord {
                window_id: WindowId(888),
                pid: 43,
                restore_bounds: None,
                method: HideMethod::WinCloak,
            },
        ],
    };
    fs::write(&state_path, serde_json::to_vec(&state).unwrap()).unwrap();

    let mut wd = Command::new(watchdog_bin())
        .arg("--pid")
        .arg(dummy_pid.to_string())
        .arg("--state")
        .arg(&state_path)
        .arg("--poll-ms")
        .arg("20")
        .arg("--dry-run-log")
        .arg(&log_path)
        .spawn()
        .expect("spawn watchdog");

    // Give watchdog a brief moment to attach, then abruptly kill dummy process.
    thread::sleep(Duration::from_millis(80));
    let _ = dummy.kill();
    let _ = dummy.wait();

    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if log_path.exists() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }

    let status = wd.wait().expect("wait watchdog");
    assert!(status.success());
    let log = fs::read_to_string(&log_path).expect("watchdog recovery log");
    assert!(log.contains("777") && log.contains("888"), "log={log}");
    assert!(!state_path.exists(), "state file should be cleaned up");

    let _ = fs::remove_dir_all(&dir);
}
