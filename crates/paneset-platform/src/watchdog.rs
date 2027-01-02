use crate::PlatformDriver;
use paneset_protocol::WatchdogState;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

pub fn default_state_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(base) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(base).join("PaneSet").join("v2");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("paneset-v2");
    }
    std::env::temp_dir().join("paneset-v2")
}

pub fn spawn_watchdog(pid: u32, state_path: &Path, output: std::process::Stdio) -> Option<Child> {
    let exe = std::env::current_exe().ok()?;
    let sibling = exe.with_file_name(if cfg!(windows) {
        "paneset-watchdog.exe"
    } else {
        "paneset-watchdog"
    });
    if !sibling.exists() {
        return None;
    }
    let mut cmd = Command::new(sibling);
    cmd.arg("--pid")
        .arg(pid.to_string())
        .arg("--state")
        .arg(state_path)
        .stdout(output);
    #[cfg(unix)]
    {
        cmd.env("PANESET_WATCHDOG_READY_PIPE", "1");
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.env("PANESET_WATCHDOG_READY_PIPE", "1")
            .creation_flags(windows_sys::Win32::System::Threading::DETACHED_PROCESS);
    }
    cmd.spawn().ok()
}

#[cfg(unix)]
pub fn handshake(stream: &impl std::os::fd::AsFd, attached: &mut bool) -> std::io::Result<bool> {
    use std::os::fd::AsRawFd;

    let fd = stream.as_fd().as_raw_fd();
    let poll_fd = || -> io::Result<libc::c_short> {
        loop {
            let mut pfd = libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            };
            let rc = unsafe { libc::poll(&mut pfd, 1, 0) };
            if rc < 0 {
                let err = io::Error::last_os_error();
                if err.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(err);
            }
            return Ok(pfd.revents);
        }
    };
    let fionread = || -> io::Result<usize> {
        let mut avail: libc::c_int = 0;
        if unsafe { libc::ioctl(fd, libc::FIONREAD, &mut avail) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(avail.max(0) as usize)
    };
    let peer_closed = |revents: libc::c_short, avail: usize| -> bool {
        (revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL)) != 0
            || ((revents & libc::POLLIN) != 0 && avail == 0)
    };

    if *attached {
        let revents = poll_fd()?;
        if (revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL)) != 0 {
            *attached = false;
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        if (revents & libc::POLLIN) != 0 && fionread()? == 0 {
            *attached = false;
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        return Ok(true);
    }

    let revents = poll_fd()?;
    if (revents & (libc::POLLERR | libc::POLLNVAL)) != 0 {
        return Err(io::ErrorKind::BrokenPipe.into());
    }
    let avail = fionread()?;
    if avail >= 6 {
        let mut token = [0u8; 6];
        let mut offset = 0;
        while offset < token.len() {
            let n = unsafe {
                libc::read(
                    fd,
                    token[offset..].as_mut_ptr().cast::<libc::c_void>(),
                    token.len() - offset,
                )
            };
            if n < 0 {
                let err = io::Error::last_os_error();
                if err.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(err);
            }
            if n == 0 {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            offset += n as usize;
        }
        if token != *b"ready\n" {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // Why: a buffered token can outlive an already-exited watchdog; re-probe after draining.
        let post_revents = poll_fd()?;
        if (post_revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL)) != 0 {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        let post_avail = fionread()?;
        if peer_closed(post_revents, post_avail) {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        *attached = true;
        return Ok(true);
    }

    if peer_closed(revents, avail) {
        return Err(io::ErrorKind::BrokenPipe.into());
    }
    Ok(false)
}

#[cfg(windows)]
pub fn handshake(
    stream: &impl std::os::windows::io::AsRawHandle,
    attached: &mut bool,
) -> std::io::Result<bool> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Storage::FileSystem::ReadFile;
    use windows_sys::Win32::System::Pipes::PeekNamedPipe;
    let pipe = stream.as_raw_handle();
    let mut available = 0;
    let probe = |available: &mut u32| {
        if unsafe { PeekNamedPipe(pipe, null_mut(), 0, null_mut(), available, null_mut()) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    };
    probe(&mut available)?;
    if !*attached && available >= 6 {
        let mut token = [0u8; 6];
        let mut read = 0;
        if unsafe { ReadFile(pipe, token.as_mut_ptr(), 6, &mut read, null_mut()) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        if token != *b"ready\n" {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        // A buffered token can outlive the writer. Probe again after draining it.
        probe(&mut available)?;
        *attached = true;
    }
    Ok(*attached)
}

pub struct RecoveryJournal {
    path: PathBuf,
    _lock: File,
}

impl RecoveryJournal {
    pub fn lock(path: &Path) -> io::Result<Self> {
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.with_extension("lock"))?;
        lock.try_lock()?;
        Ok(Self {
            path: path.to_owned(),
            _lock: lock,
        })
    }

    pub fn claim(path: &Path) -> io::Result<Self> {
        Self::claim_with_recovery(path, None)
    }

    pub fn claim_with_recovery(
        path: &Path,
        driver: Option<&dyn PlatformDriver>,
    ) -> io::Result<Self> {
        let journal = Self::lock(path)?;
        if let Some(mut state) = journal.read()?
            && !state.hidden_windows.is_empty()
        {
            let Some(driver) = driver.filter(|_| {
                !state.clean_shutdown
                    && state.hidden_windows.iter().all(|r| {
                        matches!(
                            r.method,
                            paneset_protocol::HideMethod::WinStage { .. }
                                | paneset_protocol::HideMethod::MacCornerPark
                                | paneset_protocol::HideMethod::MacAppHide
                        )
                    })
            }) else {
                return Err(io::Error::other("存在未恢复的窗口记录"));
            };
            restore_pending(driver, &mut state);
            if !state.hidden_windows.is_empty() {
                journal.save(&state)?;
                return Err(io::Error::other("仍有演示窗口未恢复"));
            }
        }
        journal.save(&WatchdogState {
            daemon_pid: std::process::id(),
            clean_shutdown: false,
            hidden_windows: Vec::new(),
        })?;
        Ok(journal)
    }

    pub fn read(&self) -> io::Result<Option<WatchdogState>> {
        match fs::read(&self.path) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn save(&self, state: &WatchdogState) -> io::Result<()> {
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            use windows_sys::Win32::Storage::FileSystem::DELETE;
            // 已知目标禁止替换时，不在持有会话锁期间反复落盘和重命名。
            match File::options().access_mode(DELETE).open(&self.path) {
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        let tmp = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let mut file = File::create_new(&tmp)?;
        let result = (|| {
            file.write_all(&serde_json::to_vec(state)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, &self.path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}

pub fn restore_pending(driver: &dyn PlatformDriver, state: &mut WatchdogState) {
    if state.hidden_windows.is_empty() {
        return;
    }
    let succeeded: std::collections::HashSet<_> = driver
        .unhide_windows(&state.hidden_windows)
        .into_iter()
        .filter(|r| r.success)
        .map(|r| r.window_id)
        .collect();
    state
        .hidden_windows
        .retain(|record| !succeeded.contains(&record.window_id));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EventStreamGuard, HideResult, PlatformError, PlatformEvent};
    use paneset_core::{SyncScrollStrategy, WindowOp, WindowOpResult};
    use paneset_protocol::{
        DisplayArea, HiddenWindowRecord, HideMethod, PlatformCapabilities, Rect, WindowId,
        WindowInfo,
    };
    use std::collections::BTreeSet;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::Sender;

    struct TempDirGuard(PathBuf);

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn make_temp_dir(tag: &str) -> TempDirGuard {
        let dir = std::env::temp_dir().join(format!(
            "paneset-platform-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        TempDirGuard(dir)
    }

    struct BatchCountingDriver {
        unhide_calls: AtomicUsize,
        last_batch_len: AtomicUsize,
        fail_ids: BTreeSet<WindowId>,
    }

    impl PlatformDriver for BatchCountingDriver {
        fn capabilities(&self) -> PlatformCapabilities {
            PlatformCapabilities {
                os: "test".into(),
                accessibility_trusted: true,
                cloak_supported: false,
                notes: vec![],
            }
        }

        fn list_displays(&self) -> Result<Vec<DisplayArea>, PlatformError> {
            Ok(vec![])
        }

        fn list_windows(&self) -> Result<Vec<WindowInfo>, PlatformError> {
            Ok(vec![])
        }

        fn foreground_window(&self) -> Option<WindowId> {
            None
        }

        fn apply_batch(&self, _ops: &[WindowOp]) -> Vec<WindowOpResult> {
            vec![]
        }

        fn raise_behind(&self, _leader: WindowId, _followers: &[WindowId]) -> Vec<WindowOpResult> {
            vec![]
        }

        fn send_unfocused_wheel(
            &self,
            _target: WindowId,
            _delta: i16,
            _horizontal: bool,
            _strategy: SyncScrollStrategy,
        ) -> Result<(), PlatformError> {
            Ok(())
        }

        fn hide_windows(&self, _windows: &[WindowId]) -> Vec<HideResult> {
            vec![]
        }

        fn unhide_windows(&self, records: &[HiddenWindowRecord]) -> Vec<WindowOpResult> {
            self.unhide_calls.fetch_add(1, Ordering::SeqCst);
            self.last_batch_len.store(records.len(), Ordering::SeqCst);
            records
                .iter()
                .map(|r| WindowOpResult {
                    window_id: r.window_id,
                    success: !self.fail_ids.contains(&r.window_id),
                    elevated: false,
                    message: String::new(),
                })
                .collect()
        }

        fn start_event_stream(
            &self,
            _tx: Sender<PlatformEvent>,
        ) -> Result<EventStreamGuard, PlatformError> {
            Ok(EventStreamGuard::noop())
        }
    }

    #[cfg(unix)]
    #[test]
    fn unix_handshake_handles_partial_ready_and_broken_pipe() {
        use std::os::fd::{FromRawFd, OwnedFd};

        fn make_pipe() -> (OwnedFd, OwnedFd) {
            let mut fds = [0 as libc::c_int; 2];
            assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
            unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) }
        }

        let (read_fd, write_fd) = make_pipe();
        let mut writer = File::from(write_fd);
        let mut attached = false;

        assert!(!handshake(&read_fd, &mut attached).unwrap());
        assert!(!attached);

        writer.write_all(b"rea").unwrap();
        assert!(!handshake(&read_fd, &mut attached).unwrap());
        assert!(!attached);

        writer.write_all(b"dy\n").unwrap();
        assert!(handshake(&read_fd, &mut attached).unwrap());
        assert!(attached);

        assert!(handshake(&read_fd, &mut attached).unwrap());
        assert!(attached);

        drop(writer);
        let err = handshake(&read_fd, &mut attached).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::BrokenPipe);
        assert!(!attached);

        let (read_eof, write_eof) = make_pipe();
        drop(write_eof);
        let mut attached_eof = false;
        let err = handshake(&read_eof, &mut attached_eof).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::BrokenPipe);
        assert!(!attached_eof);

        let (read_raced, write_raced) = make_pipe();
        let mut writer_raced = File::from(write_raced);
        writer_raced.write_all(b"ready\n").unwrap();
        drop(writer_raced);
        let mut attached_raced = false;
        let err = handshake(&read_raced, &mut attached_raced).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::BrokenPipe);
        assert!(!attached_raced);

        let (read_bad, write_bad) = make_pipe();
        let mut writer_bad = File::from(write_bad);
        writer_bad.write_all(b"wrong\n").unwrap();
        let mut attached_bad = false;
        let err = handshake(&read_bad, &mut attached_bad).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        assert!(!attached_bad);
    }

    #[test]
    fn restore_pending_batches_single_call_and_retains_failures() {
        let fail_ids: BTreeSet<WindowId> = [WindowId(5), WindowId(17), WindowId(29)]
            .into_iter()
            .collect();
        let driver = BatchCountingDriver {
            unhide_calls: AtomicUsize::new(0),
            last_batch_len: AtomicUsize::new(0),
            fail_ids: fail_ids.clone(),
        };

        let mut empty = WatchdogState {
            daemon_pid: 1,
            clean_shutdown: false,
            hidden_windows: vec![],
        };
        restore_pending(&driver, &mut empty);
        assert_eq!(driver.unhide_calls.load(Ordering::SeqCst), 0);

        let mut state = WatchdogState {
            daemon_pid: 1,
            clean_shutdown: false,
            hidden_windows: (1..=30)
                .map(|i| HiddenWindowRecord {
                    window_id: WindowId(i),
                    pid: 1000 + (i as u32 % 3),
                    restore_bounds: Some(Rect::new(10, 20, 400, 300)),
                    method: HideMethod::MacCornerPark,
                })
                .collect(),
        };

        restore_pending(&driver, &mut state);
        assert_eq!(driver.unhide_calls.load(Ordering::SeqCst), 1);
        assert_eq!(driver.last_batch_len.load(Ordering::SeqCst), 30);
        let remaining: BTreeSet<WindowId> =
            state.hidden_windows.iter().map(|r| r.window_id).collect();
        assert_eq!(remaining, fail_ids);
    }

    #[test]
    fn claim_with_recovery_restores_mac_corner_park_and_app_hide_records() {
        let dir = make_temp_dir("claim-mac");
        let path = dir.0.join("watchdog.json");
        let driver = crate::mock::MockPlatformDriver::with_sample_desktop();
        let initial_windows = driver.list_windows().unwrap();
        let bounds_102 = initial_windows
            .iter()
            .find(|w| w.identity.id == WindowId(102))
            .unwrap()
            .bounds;
        let bounds_103 = initial_windows
            .iter()
            .find(|w| w.identity.id == WindowId(103))
            .unwrap()
            .bounds;

        let hidden = driver.hide_windows(&[WindowId(102), WindowId(103)]);
        assert!(hidden.iter().all(|r| r.success));
        assert!(
            driver
                .list_windows()
                .unwrap()
                .iter()
                .filter(|w| matches!(w.identity.id, WindowId(102) | WindowId(103)))
                .all(|w| w.hidden_by_paneset)
        );

        let crashed = WatchdogState {
            daemon_pid: 999_999,
            clean_shutdown: false,
            hidden_windows: vec![
                HiddenWindowRecord {
                    window_id: WindowId(102),
                    pid: 1002,
                    restore_bounds: Some(bounds_102),
                    method: HideMethod::MacCornerPark,
                },
                HiddenWindowRecord {
                    window_id: WindowId(103),
                    pid: 1003,
                    restore_bounds: Some(bounds_103),
                    method: HideMethod::MacAppHide,
                },
            ],
        };
        fs::write(&path, serde_json::to_vec(&crashed).unwrap()).unwrap();

        let journal = RecoveryJournal::claim_with_recovery(&path, Some(&driver))
            .expect("claim should recover MacCornerPark and MacAppHide records");
        let state = journal.read().unwrap().unwrap();
        assert_eq!(state.daemon_pid, std::process::id());
        assert!(!state.clean_shutdown);
        assert!(state.hidden_windows.is_empty());

        let restored = driver.list_windows().unwrap();
        let w102 = restored
            .iter()
            .find(|w| w.identity.id == WindowId(102))
            .unwrap();
        let w103 = restored
            .iter()
            .find(|w| w.identity.id == WindowId(103))
            .unwrap();
        assert!(!w102.hidden_by_paneset);
        assert!(!w103.hidden_by_paneset);
        assert_eq!(w102.bounds, bounds_102);
        assert_eq!(w103.bounds, bounds_103);
    }
}
