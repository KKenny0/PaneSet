use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use paneset_protocol::{
    ArrangementKind, Command, DaemonStatus, DisplayArea, DisplayId, LiveGroupInfo, OperationReport,
    PreDragSnapshot, Request, Response, ResponsePayload, SnapshotSummary, WindowId, WindowInfo,
    ZoneTemplate,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum IpcError {
    #[error("无法连接 panesetd: {0}")]
    Transport(#[from] std::io::Error),
    #[error("请求发出后未收到完整结果，请先核对窗口状态。{0}")]
    Incomplete(std::io::Error),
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

    pub fn overview(&self) -> Result<paneset_protocol::Overview, IpcError> {
        let start = std::time::Instant::now();
        let response = match self.send(Command::HudOverview) {
            Err(IpcError::Daemon { code, .. }) if code == "invalid-request" => {
                self.send(Command::Overview)
            }
            result => result,
        };
        tracing::debug!(roundtrip_us = start.elapsed().as_micros(), "overview_rpc");
        match response {
            Ok(ResponsePayload::Overview(view)) => Ok(view),
            Err(IpcError::Daemon { code, .. }) if code == "invalid-request" => {
                Ok(paneset_protocol::Overview {
                    displays: self.list_displays()?,
                    windows: self.list_windows(None, true)?,
                    snapshots: self.list_snapshots().unwrap_or_default(),
                })
            }
            Ok(other) => Err(IpcError::Protocol(format!(
                "unexpected overview response: {other:?}"
            ))),
            Err(err) => Err(err),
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
        gap: Option<i32>,
    ) -> Result<OperationReport, IpcError> {
        match self.send(Command::ArrangeMru {
            count,
            display_id,
            kind,
            gap,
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
        gap: Option<i32>,
        fallback_display: Option<DisplayId>,
    ) -> Result<OperationReport, IpcError> {
        match self.send(Command::ArrangeScreen {
            display_id,
            kind,
            gap,
            fallback_display,
        })? {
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

    pub fn live_group_create(
        &self,
        window_ids: Vec<WindowId>,
        display_id: Option<DisplayId>,
        kind: ArrangementKind,
        gap: Option<i32>,
    ) -> Result<(OperationReport, Option<LiveGroupInfo>), IpcError> {
        match self.send(Command::LiveGroupCreate {
            window_ids,
            display_id,
            kind,
            gap,
        })? {
            ResponsePayload::LiveGroupOperation { report, group } => Ok((report, group)),
            other => Err(IpcError::Protocol(format!(
                "unexpected live-group-create response: {other:?}"
            ))),
        }
    }

    #[cfg(all(windows, feature = "panels-preview"))]
    pub(crate) fn live_group_replace(
        &self,
        target: crate::replacement::Target,
        pre_drag: Option<PreDragSnapshot>,
    ) -> Result<LiveGroupInfo, IpcError> {
        match self.send(Command::LiveGroupReplace {
            guard: Some(target.guard),
            group_id: target.group_id,
            target_id: target.target_id,
            window_id: target.source_id,
            pre_drag,
        })? {
            ResponsePayload::LiveGroup(Some(group)) => Ok(group),
            _ => Err(IpcError::Protocol("换窗后没有可用的活组".into())),
        }
    }

    pub fn live_group_get(&self) -> Result<Option<LiveGroupInfo>, IpcError> {
        match self.send(Command::LiveGroupGet)? {
            ResponsePayload::LiveGroup(group) => Ok(group),
            other => Err(IpcError::Protocol(format!(
                "unexpected live-group-get response: {other:?}"
            ))),
        }
    }

    pub fn live_group_resize(
        &self,
        seam_index: usize,
        ratio_bps: u16,
        commit: bool,
    ) -> Result<(OperationReport, Option<LiveGroupInfo>), IpcError> {
        match self.send(Command::LiveGroupResize {
            seam_index,
            ratio_bps,
            commit,
        })? {
            ResponsePayload::LiveGroupOperation { report, group } => Ok((report, group)),
            other => Err(IpcError::Protocol(format!(
                "unexpected live-group-resize response: {other:?}"
            ))),
        }
    }

    pub fn live_group_swap(&self) -> Result<(OperationReport, Option<LiveGroupInfo>), IpcError> {
        match self.send(Command::LiveGroupSwap)? {
            ResponsePayload::LiveGroupOperation { report, group } => Ok((report, group)),
            other => Err(IpcError::Protocol(format!(
                "unexpected live-group-swap response: {other:?}"
            ))),
        }
    }

    pub fn live_group_dissolve(
        &self,
        restore: bool,
    ) -> Result<(OperationReport, Option<LiveGroupInfo>), IpcError> {
        match self.send(Command::LiveGroupDissolve { restore })? {
            ResponsePayload::LiveGroupOperation { report, group } => Ok((report, group)),
            other => Err(IpcError::Protocol(format!(
                "unexpected live-group-dissolve response: {other:?}"
            ))),
        }
    }

    pub fn live_group_sync_scroll(&self, enabled: bool) -> Result<Option<LiveGroupInfo>, IpcError> {
        match self.send(Command::LiveGroupSyncScroll { enabled })? {
            ResponsePayload::LiveGroup(group) => Ok(group),
            other => Err(IpcError::Protocol(format!(
                "unexpected live-group-sync-scroll response: {other:?}"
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

fn send_request(socket: &Path, req: &Request) -> Result<Response, IpcError> {
    #[cfg(unix)]
    let mut stream = std::os::unix::net::UnixStream::connect(socket)?;
    #[cfg(windows)]
    let mut stream =
        paneset_platform::windows::connect_pipe(socket, std::time::Duration::from_secs(1))?;

    let mut line = serde_json::to_string(req).map_err(|e| IpcError::Protocol(e.to_string()))?;
    line.push('\n');
    stream
        .write_all(line.as_bytes())
        .map_err(IpcError::Incomplete)?;
    stream.flush().map_err(IpcError::Incomplete)?;

    let mut resp_line = String::new();
    let mut reader = BufReader::new(stream);
    reader
        .read_line(&mut resp_line)
        .map_err(IpcError::Incomplete)?;
    if !resp_line.ends_with('\n') {
        return Err(IpcError::Incomplete(
            std::io::ErrorKind::UnexpectedEof.into(),
        ));
    }
    let response = serde_json::from_str::<Response>(&resp_line)
        .map_err(|e| IpcError::Protocol(e.to_string()))?;
    if response.id != req.id {
        return Err(IpcError::Protocol("响应编号与当前请求不一致".into()));
    }
    Ok(response)
}
