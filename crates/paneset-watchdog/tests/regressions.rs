use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::Duration;

use paneset_protocol::{HiddenWindowRecord, HideMethod, Rect, WatchdogState, WindowId};

fn watchdog_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_paneset-watchdog"))
}

#[test]
fn finding_8_stale_watchdog_ignores_other_daemon_pid() {
    let dir = std::env::temp_dir().join(format!("paneset-wd-reg8-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let mut old_proc = if cfg!(windows) {
        Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 >NUL"])
            .spawn()
            .unwrap()
    } else {
        Command::new("sleep").arg("30").spawn().unwrap()
    };
    let old_pid = old_proc.id();

    let state_path = dir.join("watchdog.json");
    let log_path = dir.join("recovered.log");
    // State belongs to a DIFFERENT live daemon PID
    let live_state = WatchdogState {
        daemon_pid: old_pid.wrapping_add(10_000),
        clean_shutdown: false,
        hidden_windows: vec![HiddenWindowRecord {
            window_id: WindowId(999),
            pid: 50,
            restore_bounds: Some(Rect::new(0, 0, 800, 600)),
            method: HideMethod::MacCornerPark,
        }],
    };
    fs::write(&state_path, serde_json::to_vec(&live_state).unwrap()).unwrap();

    let mut wd = Command::new(watchdog_bin())
        .arg("--pid")
        .arg(old_pid.to_string())
        .arg("--state")
        .arg(&state_path)
        .arg("--poll-ms")
        .arg("20")
        .arg("--dry-run-log")
        .arg(&log_path)
        .spawn()
        .unwrap();

    thread::sleep(Duration::from_millis(60));
    let _ = old_proc.kill();
    let _ = old_proc.wait();

    let status = wd.wait().unwrap();
    assert!(status.success());
    assert!(
        state_path.exists(),
        "must NOT delete newer live daemon's watchdog.json"
    );
    assert!(
        !log_path.exists(),
        "must NOT recover newer live daemon's windows"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn finding_9_watchdog_retains_state_and_exits_nonzero_when_unhide_fails() {
    let dir = std::env::temp_dir().join(format!("paneset-wd-reg9-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let mut proc = if cfg!(windows) {
        Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 >NUL"])
            .spawn()
            .unwrap()
    } else {
        Command::new("sleep").arg("30").spawn().unwrap()
    };
    let pid = proc.id();

    let state_path = dir.join("watchdog.json");
    // Non-existent window ID 999_999_999 will fail unhide on real driver
    let state = WatchdogState {
        daemon_pid: pid,
        clean_shutdown: false,
        hidden_windows: vec![HiddenWindowRecord {
            window_id: WindowId(999_999_999),
            pid: 999_999,
            restore_bounds: Some(Rect::new(10, 20, 800, 600)),
            method: HideMethod::MacCornerPark,
        }],
    };
    fs::write(&state_path, serde_json::to_vec(&state).unwrap()).unwrap();

    let mut wd = Command::new(watchdog_bin())
        .arg("--pid")
        .arg(pid.to_string())
        .arg("--state")
        .arg(&state_path)
        .arg("--poll-ms")
        .arg("20")
        .spawn()
        .unwrap();

    thread::sleep(Duration::from_millis(60));
    let _ = proc.kill();
    let _ = proc.wait();

    let status = wd.wait().unwrap();
    assert!(!status.success(), "must exit non-zero when unhide fails");
    assert!(
        state_path.exists(),
        "must retain unrecovered records in watchdog.json"
    );
    let _ = fs::remove_dir_all(&dir);
}
