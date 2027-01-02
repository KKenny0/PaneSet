mod cloak;
mod displays;
mod events;
mod pipe;
mod process_cache;
pub mod stage;
mod window_ops;

pub use cloak::legacy_visible;
pub use pipe::connect_pipe;
pub use window_ops::ComApartment;

use std::sync::mpsc::Sender;

use paneset_core::{SyncScrollStrategy, WindowOp, WindowOpResult};
use paneset_protocol::{
    DisplayArea, HiddenWindowRecord, PlatformCapabilities, WindowId, WindowIdentity, WindowInfo,
};

use crate::{EventStreamGuard, HideResult, PlatformDriver, PlatformError, PlatformEvent};

pub fn release_startup_memory() {
    use windows_sys::Win32::System::{
        Memory::{HeapOptimizeResources, HeapSetInformation},
        ProcessStatus::K32EmptyWorkingSet,
        SystemServices::{
            HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION, HEAP_OPTIMIZE_RESOURCES_INFORMATION,
        },
        Threading::GetCurrentProcess,
    };

    let info = HEAP_OPTIMIZE_RESOURCES_INFORMATION {
        Version: HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION,
        Flags: 0,
    };
    // Leave the hot set alone after the process enters its normal event loop.
    unsafe {
        HeapSetInformation(
            std::ptr::null_mut(),
            HeapOptimizeResources,
            std::ptr::from_ref(&info).cast(),
            std::mem::size_of_val(&info),
        );
        K32EmptyWorkingSet(GetCurrentProcess());
    }
}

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
        window_ops::list_windows(&self.process_cache, window_ops::BoundsMode::Visible)
    }

    fn stage_candidates(&self) -> Result<Vec<WindowInfo>, PlatformError> {
        window_ops::list_windows(&self.process_cache, window_ops::BoundsMode::Stage)
    }

    fn hud_candidates(&self) -> Result<Vec<WindowInfo>, PlatformError> {
        window_ops::list_windows(&self.process_cache, window_ops::BoundsMode::HudOrder)
    }

    fn foreground_window(&self) -> Option<WindowId> {
        window_ops::foreground_window()
    }

    fn apply_batch(&self, ops: &[WindowOp]) -> Vec<WindowOpResult> {
        window_ops::apply_batch(ops)
    }

    fn apply_batch_fast(&self, ops: &[WindowOp]) -> Vec<WindowOpResult> {
        window_ops::apply_batch_fast(ops)
    }

    fn raise_behind(&self, leader: WindowId, followers: &[WindowId]) -> Vec<WindowOpResult> {
        window_ops::raise_behind(leader, followers)
    }

    fn send_unfocused_wheel(
        &self,
        target: WindowId,
        delta: i16,
        horizontal: bool,
        strategy: SyncScrollStrategy,
    ) -> Result<(), PlatformError> {
        window_ops::send_unfocused_wheel(target, delta, horizontal, strategy)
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

    fn supports_window_instances(&self) -> bool {
        true
    }

    fn bind_window_instance(&self, identity: &WindowIdentity) -> Result<u64, String> {
        stage::bind_review(identity)
    }

    fn window_instance_matches(&self, identity: &WindowIdentity, instance: u64) -> bool {
        stage::review_matches(identity, instance)
    }
}
