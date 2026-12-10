mod cloak;
mod displays;
mod events;
mod process_cache;
mod window_ops;

use std::sync::mpsc::Sender;

use paneset_core::{WindowOp, WindowOpResult};
use paneset_protocol::{
    DisplayArea, HiddenWindowRecord, PlatformCapabilities, WindowId, WindowInfo,
};

use crate::{EventStreamGuard, HideResult, PlatformDriver, PlatformError, PlatformEvent};

pub fn init_dpi_awareness() {
    use windows_sys::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
    };
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub struct WindowsDriver {
    process_cache: process_cache::ProcessCache,
    cloak_supported: bool,
}

impl Default for WindowsDriver {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowsDriver {
    pub fn new() -> Self {
        init_dpi_awareness();
        let cloak_supported = cloak::probe_cloak_available();
        Self {
            process_cache: process_cache::ProcessCache::default(),
            cloak_supported,
        }
    }
}

impl PlatformDriver for WindowsDriver {
    fn capabilities(&self) -> PlatformCapabilities {
        let mut notes = vec![
            "Windows 原生驱动：WinEventHook 增量索引 + DeferWindowPos 批量提交 + GetDpiForMonitor。".into(),
        ];
        if self.cloak_supported {
            notes.push("支持 SetWindowCompositionAttribute(WCA_CLOAK) 亚帧级隐身。".into());
        } else {
            notes.push("WCA_CLOAK 不可用，隐藏路径将自动降级为 SW_HIDE/SW_SHOWNOACTIVATE。".into());
        }
        PlatformCapabilities {
            os: "windows".into(),
            accessibility_trusted: true,
            cloak_supported: self.cloak_supported,
            notes,
        }
    }

    fn list_displays(&self) -> Result<Vec<DisplayArea>, PlatformError> {
        displays::list_displays()
    }

    fn list_windows(&self) -> Result<Vec<WindowInfo>, PlatformError> {
        window_ops::list_windows(&self.process_cache)
    }

    fn foreground_window(&self) -> Option<WindowId> {
        window_ops::foreground_window()
    }

    fn apply_batch(&self, ops: &[WindowOp]) -> Vec<WindowOpResult> {
        window_ops::apply_batch(ops)
    }

    fn hide_windows(&self, window_ids: &[WindowId]) -> Vec<HideResult> {
        cloak::hide_windows(window_ids, self.cloak_supported)
    }

    fn unhide_windows(&self, records: &[HiddenWindowRecord]) -> Vec<WindowOpResult> {
        cloak::unhide_windows(records)
    }

    fn start_event_stream(
        &self,
        tx: Sender<PlatformEvent>,
    ) -> Result<EventStreamGuard, PlatformError> {
        events::start_event_stream(tx)
    }
}
