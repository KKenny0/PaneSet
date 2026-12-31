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
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.env("PANESET_WATCHDOG_READY_PIPE", "1")
            .creation_flags(windows_sys::Win32::System::Threading::DETACHED_PROCESS);
    }
    cmd.spawn().ok()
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
                    && state
                        .hidden_windows
                        .iter()
                        .all(|r| matches!(r.method, paneset_protocol::HideMethod::WinStage { .. }))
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
    state.hidden_windows.retain(|record| {
        let results = driver.unhide_windows(std::slice::from_ref(record));
        !results
            .iter()
            .any(|r| r.window_id == record.window_id && r.success)
    });
}
