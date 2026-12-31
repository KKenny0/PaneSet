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

#[cfg(windows)]
#[test]
fn restores_real_window_before_and_after_startup_reclamation() {
    use std::{os::windows::process::CommandExt, process::Stdio, ptr::null_mut};
    use windows_sys::Win32::{
        System::Threading::{CREATE_NO_WINDOW, DETACHED_PROCESS},
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, IsWindowVisible, MSG, PM_REMOVE,
            PeekMessageW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
        },
    };

    for (flags, delay_ms, ready) in [
        (CREATE_NO_WINDOW, 0, false),
        (DETACHED_PROCESS, 0, false),
        (DETACHED_PROCESS, 100, false),
        (DETACHED_PROCESS, 1500, false),
        (DETACHED_PROCESS, 0, true),
    ] {
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                windows_sys::core::w!("STATIC"),
                std::ptr::null(),
                WS_POPUP,
                -32000,
                -32000,
                16,
                16,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        assert!(!hwnd.is_null());
        let target = Command::new("cmd.exe")
            .args(["/d", "/q", "/k"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let state_path = std::env::temp_dir().join(format!(
            "paneset-window-{}-{}.json",
            std::process::id(),
            target.id()
        ));
        let state = WatchdogState {
            daemon_pid: target.id(),
            clean_shutdown: false,
            hidden_windows: vec![HiddenWindowRecord {
                window_id: WindowId(hwnd as u64),
                pid: std::process::id(),
                restore_bounds: None,
                method: HideMethod::WinShowHide,
            }],
        };
        fs::write(&state_path, serde_json::to_vec(&state).unwrap()).unwrap();
        let mut target = Some(target);
        if delay_ms == 0 && !ready {
            let mut exited = target.take().unwrap();
            exited.kill().unwrap();
            exited.wait().unwrap();
        }
        let launch = Instant::now();
        let mut watchdog = Command::new(watchdog_bin())
            .args([
                "--pid",
                &state.daemon_pid.to_string(),
                "--poll-ms",
                "10000",
                "--state",
            ])
            .arg(&state_path)
            .env("PANESET_WATCHDOG_READY_PIPE", "1")
            .stdout(Stdio::piped())
            .creation_flags(flags)
            .spawn()
            .unwrap();
        if ready {
            let mut attached = false;
            while !paneset_platform::watchdog::handshake(
                watchdog.stdout.as_ref().unwrap(),
                &mut attached,
            )
            .unwrap()
            {
                assert!(launch.elapsed() < Duration::from_secs(5));
                thread::sleep(Duration::from_millis(1));
            }
            println!("spawn to ready {:?}", launch.elapsed());
        } else {
            thread::sleep(Duration::from_millis(delay_ms));
        }
        let start = Instant::now();
        if let Some(mut target) = target {
            assert!(target.try_wait().unwrap().is_none());
            assert!(watchdog.try_wait().unwrap().is_none());
            assert_eq!(unsafe { IsWindowVisible(hwnd) }, 0);
            target.kill().unwrap();
            target.wait().unwrap();
        }
        let mut message: MSG = unsafe { std::mem::zeroed() };
        let mut restored = None;
        loop {
            assert!(start.elapsed() < Duration::from_secs(3));
            unsafe {
                while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&message);
                }
            }
            if restored.is_none() && unsafe { IsWindowVisible(hwnd) } != 0 {
                restored = Some(start.elapsed());
            }
            if let Some(status) = watchdog.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            thread::sleep(Duration::from_millis(1));
        }
        if delay_ms == 1500 {
            let token = std::io::read_to_string(watchdog.stdout.take().unwrap()).unwrap();
            assert_eq!(token, "ready\n");
        }
        assert_ne!(unsafe { DestroyWindow(hwnd) }, 0);
        println!(
            "watchdog flags={flags} ready={ready} after {delay_ms} ms restored in {:?}",
            restored.expect("hidden window not restored")
        );
        if ready {
            assert!(restored.unwrap() <= Duration::from_millis(100));
        }
        assert!(!state_path.exists());
    }
}

#[cfg(windows)]
#[test]
fn recovery_journal_keeps_failed_records_and_rejects_reused_handles() {
    use paneset_platform::watchdog::{RecoveryJournal, restore_pending};
    use std::ptr::null_mut;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, IsWindowVisible, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_POPUP,
    };
    let dir = std::env::temp_dir().join(format!(
        "paneset-recovery-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("watchdog.json");
    let journal = RecoveryJournal::claim(&path).unwrap();
    assert!(RecoveryJournal::claim(&path).is_err());
    let mut state = journal.read().unwrap().unwrap();
    let new_window = || unsafe {
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            windows_sys::core::w!("STATIC"),
            std::ptr::null(),
            WS_POPUP,
            -32000,
            -32000,
            16,
            16,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    let valid = new_window();
    let other = new_window();
    assert!(!valid.is_null() && !other.is_null());
    for (hwnd, pid) in [(valid, std::process::id()), (other, u32::MAX)] {
        state.hidden_windows.push(HiddenWindowRecord {
            window_id: WindowId(hwnd as u64),
            pid,
            restore_bounds: None,
            method: HideMethod::WinShowHide,
        });
    }
    journal.save(&state).unwrap();
    let mut pending = journal.read().unwrap().unwrap();
    restore_pending(paneset_platform::default_driver().as_ref(), &mut pending);
    assert_ne!(unsafe { IsWindowVisible(valid) }, 0);
    assert_eq!(unsafe { IsWindowVisible(other) }, 0);
    assert_eq!(pending.hidden_windows, state.hidden_windows[1..]);
    journal.save(&pending).unwrap();
    drop(journal);
    assert!(RecoveryJournal::claim(&path).is_err());
    assert_eq!(
        serde_json::from_slice::<WatchdogState>(&fs::read(&path).unwrap()).unwrap(),
        pending
    );
    fs::write(&path, b"{").unwrap();
    assert!(RecoveryJournal::claim(&path).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"{");
    unsafe {
        DestroyWindow(valid);
        DestroyWindow(other);
    }
    fs::remove_file(&path).unwrap();
    fs::remove_file(path.with_extension("lock")).unwrap();
    fs::remove_dir(dir).unwrap();
}
