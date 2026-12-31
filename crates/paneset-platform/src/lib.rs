use std::sync::mpsc::Sender;

use paneset_core::{SyncScrollStrategy, WindowOp, WindowOpResult};
use paneset_protocol::{
    DisplayArea, HiddenWindowRecord, PlatformCapabilities, WindowId, WindowInfo,
};
use thiserror::Error;

pub mod mock;
pub mod watchdog;

#[cfg(target_os = "macos")]
pub mod macos;

#[cfg(target_os = "windows")]
pub mod windows;

#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("系统权限不足: {0}")]
    PermissionDenied(String),
    #[error("平台调用失败: {0}")]
    OsError(String),
    #[error("当前平台暂不支持此操作: {0}")]
    Unsupported(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlatformEvent {
    FocusChanged(WindowId),
    WindowCreated(WindowId),
    WindowDestroyed(WindowId),
    WindowChanged(WindowId),
    MoveSizeEnded(WindowId),
    DisplaysChanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HideResult {
    pub window_id: WindowId,
    pub record: Option<HiddenWindowRecord>,
    pub success: bool,
    pub message: String,
}

/// RAII guard that cleanly stops the background OS event stream when dropped.
pub struct EventStreamGuard {
    stop: Option<Box<dyn FnOnce() + Send>>,
}

impl EventStreamGuard {
    pub fn new(stop: impl FnOnce() + Send + 'static) -> Self {
        Self {
            stop: Some(Box::new(stop)),
        }
    }

    pub fn noop() -> Self {
        Self { stop: None }
    }
}

impl Drop for EventStreamGuard {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop();
        }
    }
}

/// Strict OS boundary implemented separately for macOS, Windows, and deterministic test mocks.
pub trait PlatformDriver: Send + Sync {
    fn capabilities(&self) -> PlatformCapabilities;
    fn list_displays(&self) -> Result<Vec<DisplayArea>, PlatformError>;
    fn list_windows(&self) -> Result<Vec<WindowInfo>, PlatformError>;
    fn stage_candidates(&self) -> Result<Vec<WindowInfo>, PlatformError> {
        self.list_windows()
    }
    fn hud_candidates(&self) -> Result<Vec<WindowInfo>, PlatformError> {
        self.list_windows()
    }
    fn foreground_window(&self) -> Option<WindowId>;
    fn apply_batch(&self, ops: &[WindowOp]) -> Vec<WindowOpResult>;
    fn apply_batch_fast(&self, ops: &[WindowOp]) -> Vec<WindowOpResult> {
        self.apply_batch(ops)
    }
    fn raise_behind(&self, leader: WindowId, followers: &[WindowId]) -> Vec<WindowOpResult>;
    fn send_unfocused_wheel(
        &self,
        target: WindowId,
        delta: i16,
        horizontal: bool,
        strategy: SyncScrollStrategy,
    ) -> Result<(), PlatformError>;
    fn hide_windows(&self, windows: &[WindowId]) -> Vec<HideResult>;
    fn unhide_windows(&self, records: &[HiddenWindowRecord]) -> Vec<WindowOpResult>;
    fn start_event_stream(
        &self,
        tx: Sender<PlatformEvent>,
    ) -> Result<EventStreamGuard, PlatformError>;
}

pub fn init_process_environment() {
    #[cfg(target_os = "windows")]
    {
        windows::init_dpi_awareness();
    }
}

pub fn default_driver() -> Box<dyn PlatformDriver> {
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::MacOsDriver::new())
    }
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WindowsDriver::new())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Box::new(mock::MockPlatformDriver::with_sample_desktop())
    }
}
