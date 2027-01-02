use std::fs;
use std::path::PathBuf;
#[cfg(not(windows))]
use std::time::Duration;

use clap::Parser;
use paneset_platform::watchdog::{RecoveryJournal, restore_pending};

#[derive(Debug, Parser)]
#[command(
    name = "paneset-watchdog",
    version,
    about = "Crash-recovery watchdog for PaneSet"
)]
struct Args {
    /// PID of the panesetd daemon to monitor.
    #[arg(long)]
    pid: u32,
    /// Path to the WatchdogState JSON file maintained by panesetd.
    #[arg(long)]
    state: PathBuf,
    /// Fallback poll interval in milliseconds on Unix.
    #[arg(long, default_value_t = 50)]
    poll_ms: u64,
    /// Optional dry-run log path for deterministic automated crash-recovery tests.
    #[arg(long)]
    dry_run_log: Option<PathBuf>,
    #[cfg(windows)]
    #[arg(
        long,
        conflicts_with = "dry_run_log",
        help = "核实旧版记录中的窗口均已恢复或进程已退出后，归档原始文件"
    )]
    archive_resolved: bool,
}

fn main() {
    paneset_platform::init_process_environment();
    let args = Args::parse();
    #[cfg(windows)]
    if args.archive_resolved {
        match archive_resolved(&args) {
            Ok(path) => println!("已保留原始记录 {}", path.display()),
            Err(error) => {
                eprintln!("paneset-watchdog: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
    #[cfg(windows)]
    if !process_exited(args.pid, Wait::Monitor) {
        eprintln!("paneset-watchdog: cannot verify daemon exit, preserving recovery state");
        std::process::exit(1);
    }
    #[cfg(not(windows))]
    wait_for_pid_exit(args.pid, Duration::from_millis(args.poll_ms.max(10)));

    if let Err(error) = recover(&args) {
        eprintln!("paneset-watchdog: {error}");
        std::process::exit(1);
    }
}

fn recover(args: &Args) -> std::io::Result<()> {
    let journal = RecoveryJournal::lock(&args.state)?;
    let Some(mut state) = journal.read()? else {
        return Ok(());
    };

    // Never touch a state file that now belongs to a newer live daemon instance.
    if state.daemon_pid != args.pid {
        return Ok(());
    }

    if state.hidden_windows.is_empty() {
        fs::remove_file(&args.state)?;
        return Ok(());
    }

    if state.clean_shutdown {
        return Err(std::io::Error::other("恢复记录包含未处理窗口，保留原文件"));
    }
    if let Some(log_path) = &args.dry_run_log {
        let ids: Vec<String> = state
            .hidden_windows
            .iter()
            .map(|w| w.window_id.0.to_string())
            .collect();
        fs::write(
            log_path,
            format!(
                "recovered:{} windows:[{}]\n",
                state.daemon_pid,
                ids.join(",")
            ),
        )?;
        fs::remove_file(&args.state)?;
        return Ok(());
    }

    let driver = paneset_platform::default_driver();
    restore_pending(driver.as_ref(), &mut state);
    if state.hidden_windows.is_empty() {
        return fs::remove_file(&args.state);
    }
    journal.save(&state)?;
    Err(std::io::Error::other(format!(
        "保留 {} 个未恢复窗口供重试",
        state.hidden_windows.len()
    )))
}

#[cfg(unix)]
fn emit_ready_pipe() {
    if std::env::var_os("PANESET_WATCHDOG_READY_PIPE").is_some() {
        use std::io::Write;
        let mut stdout = std::io::stdout().lock();
        let _ = stdout.write_all(b"ready\n");
        let _ = stdout.flush();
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

        let mut out: libc::kevent = unsafe { std::mem::zeroed() };
        let zero_ts = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // Why: register the EVFILT_PROC knote non-blockingly before emitting ready\n so the
        // monitored daemon cannot exit in the window between spawn and kqueue attachment.
        let reg_rc = loop {
            let rc = unsafe { libc::kevent(kq, &change, 1, &mut out, 1, &zero_ts) };
            if rc < 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR) {
                continue;
            }
            break rc;
        };

        if reg_rc > 0 {
            let is_error = (out.flags & libc::EV_ERROR) != 0;
            let already_exited = (is_error && out.data as i32 == libc::ESRCH)
                || (!is_error && (out.fflags & libc::NOTE_EXIT) != 0);
            if already_exited {
                emit_ready_pipe();
                unsafe {
                    libc::close(kq);
                }
                return;
            }
        } else if reg_rc == 0 {
            emit_ready_pipe();
            let mut event: libc::kevent = unsafe { std::mem::zeroed() };
            let wait_ok = loop {
                let wait_rc = unsafe {
                    libc::kevent(kq, std::ptr::null(), 0, &mut event, 1, std::ptr::null())
                };
                if wait_rc > 0 {
                    break true;
                }
                if wait_rc < 0
                    && std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR)
                {
                    continue;
                }
                break false;
            };
            unsafe {
                libc::close(kq);
            }
            if wait_ok {
                return;
            }
            while process_alive_unix(pid) {
                std::thread::sleep(poll);
            }
            return;
        }

        unsafe {
            libc::close(kq);
        }
    }

    emit_ready_pipe();
    while process_alive_unix(pid) {
        std::thread::sleep(poll);
    }
}

#[cfg(unix)]
fn process_alive_unix(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let rc = unsafe { libc::kill(pid as libc::pid_t, 0) };
    if rc == 0 {
        return true;
    }
    let err = std::io::Error::last_os_error();
    err.raw_os_error() == Some(libc::EPERM)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn wait_for_pid_exit(pid: u32, poll: Duration) {
    emit_ready_pipe();
    while process_alive_unix(pid) {
        std::thread::sleep(poll);
    }
}

#[cfg(windows)]
fn archive_resolved(args: &Args) -> std::io::Result<PathBuf> {
    use paneset_protocol::HideMethod;
    use std::io::Error;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileW;

    let journal = RecoveryJournal::lock(&args.state)?;
    let state = journal
        .read()?
        .ok_or_else(|| Error::other("未找到恢复记录"))?;
    if state.daemon_pid != args.pid || !process_exited(args.pid, Wait::Check) {
        return Err(Error::other("请核对原守护进程编号并等待进程退出"));
    }
    if state.clean_shutdown
        || state.hidden_windows.is_empty()
        || state.hidden_windows.iter().any(|r| {
            !matches!(r.method, HideMethod::WinShowHide | HideMethod::WinCloak)
                || r.window_id.0 == 0
                || r.pid == 0
        })
    {
        return Err(Error::other("仅支持旧版 Windows 未完成的隐藏记录"));
    }
    for record in &state.hidden_windows {
        if !process_exited(record.pid, Wait::Check)
            && !paneset_platform::windows::legacy_visible(record)
        {
            return Err(Error::other(format!(
                "请先恢复窗口 {} 或退出其应用后再试",
                record.window_id.0
            )));
        }
    }
    let archive = args
        .state
        .with_extension(format!("legacy-{}.bak", args.pid));
    let wide = |path: &PathBuf| {
        path.as_os_str()
            .encode_wide()
            .chain([0])
            .collect::<Vec<_>>()
    };
    if unsafe { MoveFileW(wide(&args.state).as_ptr(), wide(&archive).as_ptr()) } == 0 {
        return Err(Error::last_os_error());
    }
    Ok(archive)
}

#[cfg(windows)]
enum Wait {
    Check,
    Monitor,
}

#[cfg(windows)]
fn process_exited(pid: u32, wait: Wait) -> bool {
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_INVALID_PARAMETER, GetLastError, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::System::Threading::{
        INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };

    if pid == 0 {
        return false;
    }
    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if handle.is_null() {
        return unsafe { GetLastError() == ERROR_INVALID_PARAMETER };
    }
    if matches!(wait, Wait::Check) {
        let status = unsafe { WaitForSingleObject(handle, 0) };
        unsafe { CloseHandle(handle) };
        return status == WAIT_OBJECT_0;
    }
    if std::env::var_os("PANESET_WATCHDOG_READY_PIPE").is_some() {
        use std::io::Write;
        let _ = std::io::stdout().lock().write_all(b"ready\n");
    }
    unsafe {
        let mut status = WaitForSingleObject(handle, 1000);
        if status == WAIT_TIMEOUT {
            paneset_platform::windows::release_startup_memory();
            status = WaitForSingleObject(handle, INFINITE);
        }
        CloseHandle(handle);
        status == WAIT_OBJECT_0
    }
}

#[cfg(not(any(unix, windows)))]
fn wait_for_pid_exit(_pid: u32, poll: Duration) {
    std::thread::sleep(poll);
}
