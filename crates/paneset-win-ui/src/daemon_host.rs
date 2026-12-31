use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command as ProcessCommand};
use std::thread;
use std::time::{Duration, Instant};

use thiserror::Error;
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::{CreateMutexW, DETACHED_PROCESS};
use windows::core::PCWSTR;

use crate::ipc_client::{IpcClient, default_socket_path};

pub const DEFAULT_SINGLE_INSTANCE_MUTEX: &str = if cfg!(feature = "panels-preview") {
    r"Local\PaneSetPanelsPreview"
} else {
    r"Local\PaneSetAppSingleInstance"
};
const READY_TIMEOUT: Duration = Duration::from_millis(1_000);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_millis(2_000);

#[derive(Debug, Error)]
pub enum DaemonHostError {
    #[error("另一个 PaneSet 实例已在运行")]
    AlreadyRunning,
    #[error("无法创建单实例互斥体: {0}")]
    MutexFailed(String),
    #[error("找不到同目录 panesetd.exe: {0}")]
    MissingDaemonBinary(PathBuf),
    #[error("启动 panesetd.exe 失败: {0}")]
    SpawnFailed(#[from] std::io::Error),
    #[error("等待 panesetd 就绪超时（{0}）")]
    ReadyTimeout(String),
}

pub struct SingleInstanceGuard {
    handle: HANDLE,
}

impl SingleInstanceGuard {
    pub fn acquire(name: &str) -> Result<Self, DaemonHostError> {
        let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let handle = unsafe { CreateMutexW(None, false, PCWSTR(wide.as_ptr())) }
            .map_err(|e| DaemonHostError::MutexFailed(e.to_string()))?;
        let last_err = unsafe { GetLastError() };
        if last_err == ERROR_ALREADY_EXISTS {
            unsafe {
                let _ = CloseHandle(handle);
            }
            return Err(DaemonHostError::AlreadyRunning);
        }
        Ok(Self { handle })
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.handle);
            }
            self.handle = HANDLE::default();
        }
    }
}

pub(crate) fn stage_enabled() -> bool {
    std::env::var_os("PANESET_ENABLE_STAGE")
        .map_or(cfg!(feature = "panels-preview"), |value| value == "1")
}

pub struct DaemonHost {
    client: IpcClient,
    spawned_child: Option<Child>,
    state_dir: Option<PathBuf>,
}

impl DaemonHost {
    pub fn connect_or_spawn(
        socket_path: Option<PathBuf>,
        state_dir: Option<PathBuf>,
    ) -> Result<Self, DaemonHostError> {
        let resolved_socket = socket_path.unwrap_or_else(default_socket_path);
        let client = IpcClient::new(resolved_socket);
        let mut host = Self {
            client,
            spawned_child: None,
            state_dir,
        };
        host.ensure_running()?;
        Ok(host)
    }

    pub fn ensure_running(&mut self) -> Result<(), DaemonHostError> {
        if let Some(child) = self.spawned_child.as_mut()
            && matches!(child.try_wait(), Ok(Some(_)))
        {
            self.spawned_child = None;
        }
        if self.client.ping().is_ok() {
            return Ok(());
        }

        let daemon_exe = resolve_daemon_binary()?;
        let mut cmd = ProcessCommand::new(&daemon_exe);
        cmd.creation_flags(DETACHED_PROCESS.0);
        if stage_enabled() {
            cmd.arg("--enable-stage");
        }
        let socket = self.client.socket_path();
        if socket != default_socket_path() {
            cmd.arg("--socket").arg(socket);
        }
        if let Some(dir) = &self.state_dir {
            cmd.arg("--state-dir").arg(dir);
        }
        let writer = std::io::pipe().ok().map(|(reader, writer)| {
            cmd.stdin(reader).env("PANESET_WATCHDOG_STDIN", "1");
            writer
        });
        let mut child = cmd.spawn()?;
        drop(cmd);
        let state = self
            .state_dir
            .clone()
            .unwrap_or_else(paneset_platform::watchdog::default_state_dir);
        if let Some(writer) = writer
            && paneset_platform::watchdog::spawn_watchdog(
                child.id(),
                &state.join("watchdog.json"),
                writer.into(),
            )
            .is_none()
        {
            tracing::warn!("看门狗并行启动失败");
        }

        let deadline = Instant::now() + READY_TIMEOUT;
        while Instant::now() < deadline {
            if self.client.ping().is_ok() {
                self.spawned_child = Some(child);
                return Ok(());
            }
            if let Ok(Some(status)) = child.try_wait() {
                if self.client.ping().is_ok() {
                    return Ok(());
                }
                return Err(DaemonHostError::ReadyTimeout(format!(
                    "panesetd exited early with {status}"
                )));
            }
            thread::sleep(Duration::from_millis(15));
        }

        let _ = child.kill();
        let _ = child.wait();
        Err(DaemonHostError::ReadyTimeout(format!(
            "pipe {}",
            self.client.socket_path().display()
        )))
    }

    pub fn client(&self) -> &IpcClient {
        &self.client
    }

    pub fn spawned_by_us(&self) -> bool {
        self.spawned_child.is_some()
    }

    pub fn state_dir(&self) -> Option<&Path> {
        self.state_dir.as_deref()
    }

    /// Sends `Command::Shutdown` only when this host spawned `panesetd.exe`, then waits
    /// for clean exit so zero zombie processes remain. Idempotent across repeated calls.
    pub fn shutdown(&mut self) {
        let Some(mut child) = self.spawned_child.take() else {
            return;
        };
        let _ = self.client.shutdown();
        let deadline = Instant::now() + SHUTDOWN_TIMEOUT;
        while Instant::now() < deadline {
            if let Ok(Some(_)) = child.try_wait() {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}

impl Drop for DaemonHost {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn resolve_daemon_binary() -> Result<PathBuf, DaemonHostError> {
    let exe = std::env::current_exe()?;
    let sibling = exe.with_file_name("panesetd.exe");
    if sibling.exists() {
        return Ok(sibling);
    }
    Err(DaemonHostError::MissingDaemonBinary(sibling))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_instance_guard_rejects_second_holder_until_dropped() {
        let name = format!(r"Local\PaneSetAppTestMutex-{}", std::process::id());
        let first = SingleInstanceGuard::acquire(&name).expect("first holder");
        assert!(matches!(
            SingleInstanceGuard::acquire(&name),
            Err(DaemonHostError::AlreadyRunning)
        ));
        drop(first);
        let second = SingleInstanceGuard::acquire(&name).expect("re-acquired after drop");
        drop(second);
    }
}
