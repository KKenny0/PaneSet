use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use clap::Parser;
use paneset_protocol::WatchdogState;

#[derive(Debug, Parser)]
#[command(
    name = "paneset-watchdog",
    about = "Crash-recovery watchdog for PaneSet"
)]
struct Args {
    /// PID of the panesetd daemon to monitor.
    #[arg(long)]
    pid: u32,
    /// Path to the WatchdogState JSON file maintained by panesetd.
    #[arg(long)]
    state: PathBuf,
    /// Fallback poll interval in milliseconds when OS wait handle cannot attach.
    #[arg(long, default_value_t = 50)]
    poll_ms: u64,
    /// Optional dry-run log path for deterministic automated crash-recovery tests.
    #[arg(long)]
    dry_run_log: Option<PathBuf>,
}

fn main() {
    paneset_platform::init_process_environment();
    let args = Args::parse();
    wait_for_pid_exit(args.pid, Duration::from_millis(args.poll_ms.max(10)));

    let Ok(raw) = fs::read_to_string(&args.state) else {
        return;
    };
    let Ok(mut state) = serde_json::from_str::<WatchdogState>(&raw) else {
        return;
    };

    // Never touch a state file that now belongs to a newer live daemon instance.
    if state.daemon_pid != args.pid {
        return;
    }

    if state.clean_shutdown || state.hidden_windows.is_empty() {
        let _ = fs::remove_file(&args.state);
        return;
    }

    if let Some(log_path) = &args.dry_run_log {
        let ids: Vec<String> = state
            .hidden_windows
            .iter()
            .map(|w| w.window_id.0.to_string())
            .collect();
        let _ = fs::write(
            log_path,
            format!(
                "recovered:{} windows:[{}]\n",
                state.daemon_pid,
                ids.join(",")
            ),
        );
        let _ = fs::remove_file(&args.state);
        return;
    }

    let driver = paneset_platform::default_driver();
    let results = driver.unhide_windows(&state.hidden_windows);
    let remaining: Vec<_> = state
        .hidden_windows
        .iter()
        .filter(|rec| {
            !results
                .iter()
                .any(|r| r.window_id == rec.window_id && r.success)
        })
        .cloned()
        .collect();

    if remaining.is_empty() {
        let _ = fs::remove_file(&args.state);
    } else {
        eprintln!(
            "paneset-watchdog: {} 扇窗口未能恢复，保留 {} 供重试。",
            remaining.len(),
            args.state.display()
        );
        state.hidden_windows = remaining;
        if let Ok(bytes) = serde_json::to_vec(&state) {
            let tmp = args.state.with_extension("json.tmp");
            if fs::write(&tmp, bytes).is_ok() && fs::rename(&tmp, &args.state).is_err() {
                let _ = fs::remove_file(&args.state);
                let _ = fs::rename(&tmp, &args.state);
            }
        }
        std::process::exit(1);
    }
}

#[cfg(target_os = "macos")]
fn wait_for_pid_exit(pid: u32, poll: Duration) {
    let kq = unsafe { libc::kqueue() };
    if kq >= 0 {
        let mut change: libc::kevent = unsafe { std::mem::zeroed() };
        change.ident = pid as usize;
        change.filter = libc::EVFILT_PROC;
        change.flags = libc::EV_ADD | libc::EV_ONESHOT;
        change.fflags = libc::NOTE_EXIT;

        let mut event: libc::kevent = unsafe { std::mem::zeroed() };
        let rc = unsafe { libc::kevent(kq, &change, 1, &mut event, 1, std::ptr::null()) };
        unsafe {
            libc::close(kq);
        }
        if rc >= 0 {
            return;
        }
    }

    // Fallback when kqueue returns EPERM or ESRCH (process already gone).
    while process_alive_unix(pid) {
        std::thread::sleep(poll);
    }
}

#[cfg(target_os = "macos")]
fn process_alive_unix(pid: u32) -> bool {
    let rc = unsafe { libc::kill(pid as libc::pid_t, 0) };
    if rc == 0 {
        return true;
    }
    let err = std::io::Error::last_os_error();
    err.raw_os_error() == Some(libc::EPERM)
}

#[cfg(target_os = "windows")]
fn wait_for_pid_exit(pid: u32, poll: Duration) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };

    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if !handle.is_null() {
        unsafe {
            WaitForSingleObject(handle, INFINITE);
            CloseHandle(handle);
        }
        return;
    }
    // If OpenProcess returned null, process has already exited (or is unreachable).
    std::thread::sleep(poll);
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn wait_for_pid_exit(_pid: u32, poll: Duration) {
    std::thread::sleep(poll);
}
