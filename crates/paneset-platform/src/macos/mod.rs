mod displays;
mod events;
mod ffi;
mod windows;

use std::sync::mpsc::Sender;

use paneset_core::{SyncScrollStrategy, WindowOp, WindowOpResult};
use paneset_protocol::{
    DisplayArea, HiddenWindowRecord, PlatformCapabilities, WindowId, WindowInfo,
};

use crate::{EventStreamGuard, HideResult, PlatformDriver, PlatformError, PlatformEvent};

pub struct MacOsDriver {
    process_cache: windows::ProcessCache,
}

impl Default for MacOsDriver {
    fn default() -> Self {
        Self::new()
    }
}

impl MacOsDriver {
    pub fn new() -> Self {
        Self {
            process_cache: windows::ProcessCache,
        }
    }
}

impl PlatformDriver for MacOsDriver {
    fn capabilities(&self) -> PlatformCapabilities {
        let trusted = ffi::is_accessibility_trusted();
        let mut notes = vec![
            "macOS 免 SIP 单 Space 架构：使用 AXUIElement + CGWindowList + 底角 1px 停泊。".into(),
        ];
        if !trusted {
            notes.push("尚未授予辅助功能（Accessibility）权限：可枚举窗口，但移动/调整窗口需在系统设置中授权。".into());
        }
        PlatformCapabilities {
            os: "macos".into(),
            accessibility_trusted: trusted,
            cloak_supported: false,
            notes,
        }
    }

    fn list_displays(&self) -> Result<Vec<DisplayArea>, PlatformError> {
        displays::list_displays()
    }

    fn list_windows(&self) -> Result<Vec<WindowInfo>, PlatformError> {
        let displays = displays::list_displays()?;
        windows::list_windows(&self.process_cache, &displays)
    }

    fn foreground_window(&self) -> Option<WindowId> {
        windows::foreground_window()
    }

    fn apply_batch(&self, ops: &[WindowOp]) -> Vec<WindowOpResult> {
        windows::apply_batch(ops)
    }

    fn raise_behind(&self, leader: WindowId, followers: &[WindowId]) -> Vec<WindowOpResult> {
        let displays = displays::list_displays().unwrap_or_default();
        windows::raise_behind(&self.process_cache, &displays, leader, followers)
    }

    fn send_unfocused_wheel(
        &self,
        _target: WindowId,
        _delta: i16,
        _horizontal: bool,
        _strategy: SyncScrollStrategy,
    ) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(
            "macOS 非聚焦同步滚动将在 Milestone E 实测后启用".into(),
        ))
    }

    fn hide_windows(&self, window_ids: &[WindowId]) -> Vec<HideResult> {
        let displays = displays::list_displays().unwrap_or_default();
        windows::hide_windows(&self.process_cache, &displays, window_ids)
    }

    fn unhide_windows(&self, records: &[HiddenWindowRecord]) -> Vec<WindowOpResult> {
        windows::unhide_windows(records)
    }

    fn start_event_stream(
        &self,
        tx: Sender<PlatformEvent>,
    ) -> Result<EventStreamGuard, PlatformError> {
        events::start_event_stream(tx)
    }
}
