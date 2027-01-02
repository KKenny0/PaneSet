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

#[cfg(unix)]
struct ChildGuard(Option<std::process::Child>);

#[cfg(unix)]
impl ChildGuard {
    fn new(child: std::process::Child) -> Self {
        Self(Some(child))
    }

    fn as_mut(&mut self) -> &mut std::process::Child {
        self.0.as_mut().expect("child already reaped")
    }

    fn wait_reap(&mut self) -> std::process::ExitStatus {
        self.0
            .take()
            .expect("child already reaped")
            .wait()
            .expect("wait child")
    }
}

#[cfg(unix)]
impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(unix)]
struct TempDirGuard(PathBuf);

#[cfg(unix)]
impl TempDirGuard {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "paneset-wd-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

#[cfg(unix)]
impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
fn wait_for_handshake(wd: &mut std::process::Child) {
    let mut attached = false;
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if paneset_platform::watchdog::handshake(wd.stdout.as_ref().unwrap(), &mut attached)
            .expect("watchdog ready pipe must stay open")
        {
            return;
        }
        thread::sleep(Duration::from_millis(1));
    }
    panic!("watchdog did not emit ready\\n within 2s");
}

#[cfg(unix)]
#[test]
fn unix_kqueue_ready_handshake_and_pre_post_ready_sigkill_recovery() {
    use std::io::Read;
    use std::process::Stdio;

    let dir = TempDirGuard::new("kqueue-handshake");

    // Why: warm macOS AMFI signature cache for the freshly linked test binary before timing ESRCH.
    let _ = Command::new(watchdog_bin())
        .arg("--help")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    let mut exited_target = Command::new("sleep")
        .arg("30")
        .spawn()
        .expect("spawn dummy sleep");
    let dead_pid = exited_target.id();
    unsafe {
        libc::kill(dead_pid as libc::pid_t, libc::SIGKILL);
    }
    let _ = exited_target.wait();

    let state_path_pre = dir.0.join("watchdog-pre.json");
    let log_path_pre = dir.0.join("recovered-pre.log");
    let pre_state = WatchdogState {
        daemon_pid: dead_pid,
        clean_shutdown: false,
        hidden_windows: vec![
            HiddenWindowRecord {
                window_id: WindowId(701),
                pid: 42,
                restore_bounds: Some(Rect::new(10, 20, 800, 600)),
                method: HideMethod::MacCornerPark,
            },
            HiddenWindowRecord {
                window_id: WindowId(702),
                pid: 43,
                restore_bounds: Some(Rect::new(30, 40, 800, 600)),
                method: HideMethod::MacCornerPark,
            },
        ],
    };
    fs::write(&state_path_pre, serde_json::to_vec(&pre_state).unwrap()).unwrap();

    let pre_start = Instant::now();
    let mut wd_pre = ChildGuard::new(
        Command::new(watchdog_bin())
            .arg("--pid")
            .arg(dead_pid.to_string())
            .arg("--state")
            .arg(&state_path_pre)
            .arg("--poll-ms")
            .arg("10000")
            .arg("--dry-run-log")
            .arg(&log_path_pre)
            .env("PANESET_WATCHDOG_READY_PIPE", "1")
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn watchdog for exited pid"),
    );
    let mut pre_stdout = wd_pre.as_mut().stdout.take().unwrap();
    let pre_status = wd_pre.wait_reap();
    let pre_elapsed = pre_start.elapsed();
    assert!(pre_status.success(), "pre-exit watchdog failed");
    assert!(
        pre_elapsed < Duration::from_millis(100),
        "pre-exit ESRCH detection took {pre_elapsed:?}, expected < 100ms"
    );
    assert!(!state_path_pre.exists());
    let pre_log = fs::read_to_string(&log_path_pre).unwrap();
    assert!(pre_log.contains("701") && pre_log.contains("702"));
    let mut pre_token = String::new();
    pre_stdout.read_to_string(&mut pre_token).unwrap();
    assert_eq!(pre_token, "ready\n");

    let mut live_target = ChildGuard::new(
        Command::new("sleep")
            .arg("30")
            .spawn()
            .expect("spawn live sleep"),
    );
    let live_pid = live_target.as_mut().id();
    let state_path_post = dir.0.join("watchdog-post.json");
    let log_path_post = dir.0.join("recovered-post.log");
    let post_state = WatchdogState {
        daemon_pid: live_pid,
        clean_shutdown: false,
        hidden_windows: vec![
            HiddenWindowRecord {
                window_id: WindowId(801),
                pid: 44,
                restore_bounds: Some(Rect::new(10, 20, 800, 600)),
                method: HideMethod::MacCornerPark,
            },
            HiddenWindowRecord {
                window_id: WindowId(802),
                pid: 45,
                restore_bounds: Some(Rect::new(30, 40, 800, 600)),
                method: HideMethod::MacCornerPark,
            },
        ],
    };
    fs::write(&state_path_post, serde_json::to_vec(&post_state).unwrap()).unwrap();

    let mut wd_post = ChildGuard::new(
        Command::new(watchdog_bin())
            .arg("--pid")
            .arg(live_pid.to_string())
            .arg("--state")
            .arg(&state_path_post)
            .arg("--poll-ms")
            .arg("10000")
            .arg("--dry-run-log")
            .arg(&log_path_post)
            .env("PANESET_WATCHDOG_READY_PIPE", "1")
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn watchdog for live pid"),
    );
    wait_for_handshake(wd_post.as_mut());
    assert!(live_target.as_mut().try_wait().unwrap().is_none());
    assert!(wd_post.as_mut().try_wait().unwrap().is_none());

    let post_start = Instant::now();
    unsafe {
        libc::kill(live_pid as libc::pid_t, libc::SIGKILL);
    }
    let _ = live_target.wait_reap();
    let post_status = wd_post.wait_reap();
    let post_elapsed = post_start.elapsed();
    assert!(post_status.success(), "post-ready watchdog failed");
    assert!(
        post_elapsed < Duration::from_millis(100),
        "kqueue EVFILT_PROC wakeup + recovery took {post_elapsed:?}, expected < 100ms"
    );
    assert!(!state_path_post.exists());
    let post_log = fs::read_to_string(&log_path_post).unwrap();
    assert!(post_log.contains("801") && post_log.contains("802"));
}

#[cfg(unix)]
#[test]
fn unix_crash_recovery_latency_1_4_10_30_windows() {
    use std::process::Stdio;

    let dir = TempDirGuard::new("latency-bench");
    const RUNS: usize = 7;

    for n in [1usize, 4, 10, 30] {
        let mut samples_ms = Vec::with_capacity(RUNS);
        for trial in 0..(RUNS + 1) {
            let mut target = ChildGuard::new(
                Command::new("sleep")
                    .arg("30")
                    .spawn()
                    .expect("spawn sleep target"),
            );
            let target_pid = target.as_mut().id();
            let state_path = dir.0.join(format!("watchdog-n{n}-t{trial}.json"));
            let log_path = dir.0.join(format!("recovered-n{n}-t{trial}.log"));
            let expected_ids: Vec<u64> = (0..n).map(|i| 1000 + i as u64).collect();
            let state = WatchdogState {
                daemon_pid: target_pid,
                clean_shutdown: false,
                hidden_windows: expected_ids
                    .iter()
                    .enumerate()
                    .map(|(i, &id)| HiddenWindowRecord {
                        window_id: WindowId(id),
                        pid: 2000 + (i as u32 % 3),
                        restore_bounds: Some(Rect::new(
                            50 + (i as i32 * 20),
                            60 + (i as i32 * 10),
                            900,
                            640,
                        )),
                        method: HideMethod::MacCornerPark,
                    })
                    .collect(),
            };
            fs::write(&state_path, serde_json::to_vec(&state).unwrap()).unwrap();

            let mut wd = ChildGuard::new(
                Command::new(watchdog_bin())
                    .arg("--pid")
                    .arg(target_pid.to_string())
                    .arg("--state")
                    .arg(&state_path)
                    .arg("--poll-ms")
                    .arg("10000")
                    .arg("--dry-run-log")
                    .arg(&log_path)
                    .env("PANESET_WATCHDOG_READY_PIPE", "1")
                    .stdout(Stdio::piped())
                    .spawn()
                    .expect("spawn watchdog"),
            );
            wait_for_handshake(wd.as_mut());

            let t0 = Instant::now();
            unsafe {
                libc::kill(target_pid as libc::pid_t, libc::SIGKILL);
            }
            let _ = target.wait_reap();
            let status = wd.wait_reap();
            let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;

            assert!(status.success(), "watchdog failed for n={n} trial={trial}");
            assert!(!state_path.exists(), "state file left behind for n={n}");
            let log = fs::read_to_string(&log_path).expect("read dry-run log");
            let recovered_line = log.trim();
            let list_start = recovered_line.find("windows:[").expect("windows list") + 9;
            let list_end = recovered_line.rfind(']').expect("closing bracket");
            let recovered_ids: Vec<u64> = recovered_line[list_start..list_end]
                .split(',')
                .map(|s| s.parse::<u64>().unwrap())
                .collect();
            assert_eq!(recovered_ids, expected_ids);

            if trial > 0 {
                samples_ms.push(elapsed_ms);
            }
        }
        samples_ms.sort_by(|a, b| a.total_cmp(b));
        let p50_ms = samples_ms[RUNS / 2];
        let min_ms = samples_ms[0];
        let max_ms = samples_ms[RUNS - 1];
        println!(
            "crash_recovery_latency n={n} runs={RUNS} p50_ms={p50_ms:.2} min_ms={min_ms:.2} max_ms={max_ms:.2}"
        );
        assert!(
            p50_ms < 100.0,
            "n={n} p50 latency {p50_ms:.2} ms exceeded 100 ms"
        );
    }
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
