use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use paneset_protocol::{
    ArrangementKind, Command, DaemonStatus, DisplayArea, DisplayId, OperationReport,
    PreDragSnapshot, Request, Response, ResponsePayload, SnapshotSummary, WindowId, WindowInfo,
    ZoneTemplate,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum IpcError {
    #[error("无法连接 panesetd: {0}")]
    Transport(#[from] std::io::Error),
    #[error("IPC 协议错误: {0}")]
    Protocol(String),
    #[error("{message} [{code}]")]
    Daemon { code: String, message: String },
}

pub fn default_socket_path() -> PathBuf {
    #[cfg(unix)]
    {
        let uid = unsafe { libc::getuid() };
        PathBuf::from(format!("/tmp/paneset-{uid}.sock"))
    }
    #[cfg(windows)]
    {
        PathBuf::from(r"\\.\pipe\paneset-v1")
    }
    #[cfg(not(any(unix, windows)))]
    {
        PathBuf::from("/tmp/paneset.sock")
    }
}

pub struct IpcClient {
    socket_path: PathBuf,
    next_id: AtomicU64,
}

impl IpcClient {
    pub fn new(socket_path: PathBuf) -> Self {
        Self {
            socket_path,
            next_id: AtomicU64::new(1),
        }
    }

    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }

    pub fn send(&self, command: Command) -> Result<ResponsePayload, IpcError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let req = Request { id, command };
        let resp = send_request(&self.socket_path, &req)?;
        match resp.payload {
            Ok(payload) => Ok(payload),
            Err(err) => Err(IpcError::Daemon {
                code: err.code,
                message: err.message,
            }),
        }
    }

    pub fn ping(&self) -> Result<(), IpcError> {
        match self.send(Command::Ping)? {
            ResponsePayload::Pong => Ok(()),
            other => Err(IpcError::Protocol(format!(
                "unexpected ping response: {other:?}"
            ))),
        }
    }

    pub fn status(&self) -> Result<DaemonStatus, IpcError> {
        match self.send(Command::Status)? {
            ResponsePayload::Status(s) => Ok(s),
            other => Err(IpcError::Protocol(format!(
                "unexpected status response: {other:?}"
            ))),
        }
    }

    pub fn list_displays(&self) -> Result<Vec<DisplayArea>, IpcError> {
        match self.send(Command::ListDisplays)? {
            ResponsePayload::Displays(d) => Ok(d),
            other => Err(IpcError::Protocol(format!(
                "unexpected displays response: {other:?}"
            ))),
        }
    }

    pub fn list_windows(
        &self,
        display_id: Option<DisplayId>,
        include_minimized: bool,
    ) -> Result<Vec<WindowInfo>, IpcError> {
        match self.send(Command::ListWindows {
            display_id,
            include_minimized,
        })? {
            ResponsePayload::Windows(w) => Ok(w),
            other => Err(IpcError::Protocol(format!(
                "unexpected windows response: {other:?}"
            ))),
        }
    }

    pub fn list_snapshots(&self) -> Result<Vec<SnapshotSummary>, IpcError> {
        match self.send(Command::ListSnapshots)? {
            ResponsePayload::Snapshots(s) => Ok(s),
            other => Err(IpcError::Protocol(format!(
                "unexpected snapshots response: {other:?}"
            ))),
        }
    }

    pub fn arrange(
        &self,
        window_ids: Vec<WindowId>,
        display_id: Option<DisplayId>,
        kind: ArrangementKind,
        gap: Option<i32>,
    ) -> Result<OperationReport, IpcError> {
        match self.send(Command::Arrange {
            window_ids,
            display_id,
            kind,
            gap,
        })? {
            ResponsePayload::Operation(op) => Ok(op),
            other => Err(IpcError::Protocol(format!(
                "unexpected arrange response: {other:?}"
            ))),
        }
    }

    pub fn arrange_mru(
        &self,
        count: usize,
        display_id: Option<DisplayId>,
        kind: ArrangementKind,
    ) -> Result<OperationReport, IpcError> {
        match self.send(Command::ArrangeMru {
            count,
            display_id,
            kind,
        })? {
            ResponsePayload::Operation(op) => Ok(op),
            other => Err(IpcError::Protocol(format!(
                "unexpected mru response: {other:?}"
            ))),
        }
    }

    pub fn arrange_screen(
        &self,
        display_id: Option<DisplayId>,
        kind: ArrangementKind,
    ) -> Result<OperationReport, IpcError> {
        match self.send(Command::ArrangeScreen { display_id, kind })? {
            ResponsePayload::Operation(op) => Ok(op),
            other => Err(IpcError::Protocol(format!(
                "unexpected screen response: {other:?}"
            ))),
        }
    }

    pub fn place_window(
        &self,
        window_id: WindowId,
        display_id: DisplayId,
        template: ZoneTemplate,
        zone_index: usize,
        gap: Option<i32>,
        pre_drag: Option<PreDragSnapshot>,
    ) -> Result<OperationReport, IpcError> {
        match self.send(Command::PlaceWindow {
            window_id,
            display_id,
            template,
            zone_index,
            gap,
            pre_drag,
        })? {
            ResponsePayload::Operation(op) => Ok(op),
            other => Err(IpcError::Protocol(format!(
                "unexpected place response: {other:?}"
            ))),
        }
    }

    pub fn undo(&self, steps: usize) -> Result<OperationReport, IpcError> {
        match self.send(Command::Undo { steps })? {
            ResponsePayload::Operation(op) => Ok(op),
            other => Err(IpcError::Protocol(format!(
                "unexpected undo response: {other:?}"
            ))),
        }
    }

    pub fn shutdown(&self) -> Result<(), IpcError> {
        match self.send(Command::Shutdown)? {
            ResponsePayload::Ack => Ok(()),
            other => Err(IpcError::Protocol(format!(
                "unexpected shutdown response: {other:?}"
            ))),
        }
    }
}

#[cfg(windows)]
fn open_windows_pipe_with_retry(socket: &Path) -> std::io::Result<std::fs::File> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::ERROR_PIPE_BUSY;
    use windows::Win32::System::Pipes::WaitNamedPipeW;
    use windows::core::PCWSTR;

    let wide: Vec<u16> = socket
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    for attempt in 0..5 {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(socket)
        {
            Ok(file) => return Ok(file),
            Err(err) if err.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32) && attempt < 4 => unsafe {
                let _ = WaitNamedPipeW(PCWSTR(wide.as_ptr()), 1_000);
            },
            Err(err) => return Err(err),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::TimedOut,
        "Named Pipe busy timeout",
    ))
}

fn send_request(socket: &Path, req: &Request) -> Result<Response, IpcError> {
    #[cfg(unix)]
    let mut stream = std::os::unix::net::UnixStream::connect(socket)?;
    #[cfg(windows)]
    let mut stream = open_windows_pipe_with_retry(socket)?;

    let mut line = serde_json::to_string(req).map_err(|e| IpcError::Protocol(e.to_string()))?;
    line.push('\n');
    stream.write_all(line.as_bytes())?;
    stream.flush()?;

    let mut resp_line = String::new();
    let mut reader = BufReader::new(stream);
    reader.read_line(&mut resp_line)?;
    serde_json::from_str::<Response>(&resp_line).map_err(|e| IpcError::Protocol(e.to_string()))
}
