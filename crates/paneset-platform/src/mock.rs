use std::sync::Mutex;
use std::sync::mpsc::Sender;

use paneset_core::{SyncScrollStrategy, WindowOp, WindowOpResult};
use paneset_protocol::{
    DisplayArea, DisplayId, HiddenWindowRecord, HideMethod, PlatformCapabilities, Rect, WindowId,
    WindowIdentity, WindowInfo,
};

use crate::{EventStreamGuard, HideResult, PlatformDriver, PlatformError, PlatformEvent};

#[derive(Debug)]
struct MockState {
    displays: Vec<DisplayArea>,
    windows: Vec<WindowInfo>,
    foreground: Option<WindowId>,
}

/// Deterministic in-memory platform driver for cross-platform daemon/CLI/watchdog tests.
pub struct MockPlatformDriver {
    state: Mutex<MockState>,
}

impl MockPlatformDriver {
    pub fn with_sample_desktop() -> Self {
        let displays = vec![
            DisplayArea {
                id: DisplayId(1),
                name: "显示器 1（主屏）".into(),
                work_area: Rect::new(0, 40, 2560, 1400),
                bounds: Rect::new(0, 0, 2560, 1440),
                scale_factor: 2.0,
                is_primary: true,
            },
            DisplayArea {
                id: DisplayId(2),
                name: "显示器 2".into(),
                work_area: Rect::new(2560, 40, 1920, 1040),
                bounds: Rect::new(2560, 0, 1920, 1080),
                scale_factor: 1.0,
                is_primary: false,
            },
        ];
        let windows = vec![
            WindowInfo {
                identity: WindowIdentity {
                    id: WindowId(101),
                    pid: 1001,
                    thread_id: 1,
                    started_ticks: 10_000,
                    class_name: "Chrome_WidgetWin_1".into(),
                    generation: 0,
                },
                app_name: "Chrome".into(),
                title: "Q4 Financial Model - Google Sheets".into(),
                bounds: Rect::new(120, 120, 1100, 820),
                normal_bounds: None,
                display_id: DisplayId(1),
                maximized: false,
                minimized: false,
                elevated: false,
                hidden_by_paneset: false,
            },
            WindowInfo {
                identity: WindowIdentity {
                    id: WindowId(102),
                    pid: 1002,
                    thread_id: 1,
                    started_ticks: 10_001,
                    class_name: "PreviewWindow".into(),
                    generation: 0,
                },
                app_name: "Preview".into(),
                title: "Acquisition_Agreement_v3.pdf".into(),
                bounds: Rect::new(300, 180, 960, 780),
                normal_bounds: None,
                display_id: DisplayId(1),
                maximized: false,
                minimized: false,
                elevated: false,
                hidden_by_paneset: false,
            },
            WindowInfo {
                identity: WindowIdentity {
                    id: WindowId(103),
                    pid: 1003,
                    thread_id: 1,
                    started_ticks: 10_002,
                    class_name: "XLMAIN".into(),
                    generation: 0,
                },
                app_name: "Excel".into(),
                title: "Valuation_Summary.xlsx".into(),
                bounds: Rect::new(2660, 140, 1200, 760),
                normal_bounds: None,
                display_id: DisplayId(2),
                maximized: false,
                minimized: false,
                elevated: false,
                hidden_by_paneset: false,
            },
        ];
        Self {
            state: Mutex::new(MockState {
                displays,
                windows,
                foreground: Some(WindowId(101)),
            }),
        }
    }

    pub fn with_six_window_desktop() -> Self {
        let displays = vec![
            DisplayArea {
                id: DisplayId(1),
                name: "显示器 1（主屏）".into(),
                work_area: Rect::new(0, 40, 2560, 1400),
                bounds: Rect::new(0, 0, 2560, 1440),
                scale_factor: 2.0,
                is_primary: true,
            },
            DisplayArea {
                id: DisplayId(2),
                name: "显示器 2".into(),
                work_area: Rect::new(2560, 40, 1920, 1040),
                bounds: Rect::new(2560, 0, 1920, 1080),
                scale_factor: 1.0,
                is_primary: false,
            },
        ];
        let windows = vec![
            WindowInfo {
                identity: WindowIdentity {
                    id: WindowId(101),
                    pid: 2001,
                    thread_id: 1,
                    started_ticks: 20_000,
                    class_name: "PreviewWindow".into(),
                    generation: 0,
                },
                app_name: "Preview".into(),
                title: "Architecture_Spec_v2.pdf".into(),
                bounds: Rect::new(80, 100, 1040, 760),
                normal_bounds: None,
                display_id: DisplayId(1),
                maximized: false,
                minimized: false,
                elevated: false,
                hidden_by_paneset: false,
            },
            WindowInfo {
                identity: WindowIdentity {
                    id: WindowId(102),
                    pid: 2001,
                    thread_id: 1,
                    started_ticks: 20_000,
                    class_name: "PreviewWindow".into(),
                    generation: 0,
                },
                app_name: "Preview".into(),
                title: "Contract_Appendix_A.pdf".into(),
                bounds: Rect::new(220, 160, 980, 740),
                normal_bounds: None,
                display_id: DisplayId(1),
                maximized: false,
                minimized: false,
                elevated: false,
                hidden_by_paneset: false,
            },
            WindowInfo {
                identity: WindowIdentity {
                    id: WindowId(103),
                    pid: 2002,
                    thread_id: 1,
                    started_ticks: 20_001,
                    class_name: "SafariWindow".into(),
                    generation: 0,
                },
                app_name: "Safari".into(),
                title: "PaneSet Release Checklist".into(),
                bounds: Rect::new(420, 140, 1120, 820),
                normal_bounds: None,
                display_id: DisplayId(1),
                maximized: false,
                minimized: false,
                elevated: false,
                hidden_by_paneset: false,
            },
            WindowInfo {
                identity: WindowIdentity {
                    id: WindowId(104),
                    pid: 2003,
                    thread_id: 1,
                    started_ticks: 20_002,
                    class_name: "TerminalWindow".into(),
                    generation: 0,
                },
                app_name: "Terminal".into(),
                title: "panesetd — zsh".into(),
                bounds: Rect::new(640, 220, 920, 660),
                normal_bounds: None,
                display_id: DisplayId(1),
                maximized: false,
                minimized: false,
                elevated: false,
                hidden_by_paneset: false,
            },
            WindowInfo {
                identity: WindowIdentity {
                    id: WindowId(105),
                    pid: 2004,
                    thread_id: 1,
                    started_ticks: 20_003,
                    class_name: "NotesWindow".into(),
                    generation: 0,
                },
                app_name: "Notes".into(),
                title: "Meeting Minutes 2026".into(),
                bounds: Rect::new(2640, 120, 860, 720),
                normal_bounds: None,
                display_id: DisplayId(2),
                maximized: false,
                minimized: false,
                elevated: false,
                hidden_by_paneset: false,
            },
            WindowInfo {
                identity: WindowIdentity {
                    id: WindowId(106),
                    pid: 2005,
                    thread_id: 1,
                    started_ticks: 20_004,
                    class_name: "XcodeWindow".into(),
                    generation: 0,
                },
                app_name: "Xcode".into(),
                title: "PaneSetMacCore — OverviewState.swift".into(),
                bounds: Rect::new(2860, 180, 1200, 800),
                normal_bounds: None,
                display_id: DisplayId(2),
                maximized: false,
                minimized: false,
                elevated: false,
                hidden_by_paneset: false,
            },
        ];
        Self {
            state: Mutex::new(MockState {
                displays,
                windows,
                foreground: Some(WindowId(101)),
            }),
        }
    }
}

impl PlatformDriver for MockPlatformDriver {
    fn capabilities(&self) -> PlatformCapabilities {
        PlatformCapabilities {
            os: "mock".into(),
            accessibility_trusted: true,
            cloak_supported: true,
            notes: vec!["运行于确定性 Mock 驱动模式。".into()],
        }
    }

    fn list_displays(&self) -> Result<Vec<DisplayArea>, PlatformError> {
        Ok(self.state.lock().unwrap().displays.clone())
    }

    fn list_windows(&self) -> Result<Vec<WindowInfo>, PlatformError> {
        Ok(self.state.lock().unwrap().windows.clone())
    }

    fn foreground_window(&self) -> Option<WindowId> {
        self.state.lock().unwrap().foreground
    }

    fn apply_batch(&self, ops: &[WindowOp]) -> Vec<WindowOpResult> {
        let mut guard = self.state.lock().unwrap();
        let mut results = Vec::with_capacity(ops.len());
        for op in ops {
            if let Some(win) = guard
                .windows
                .iter_mut()
                .find(|w| w.identity.id == op.window_id)
            {
                if win.elevated {
                    results.push(WindowOpResult {
                        window_id: op.window_id,
                        success: false,
                        elevated: true,
                        message: "elevated window".into(),
                    });
                    continue;
                }
                if op.unmaximize {
                    win.maximized = false;
                }
                win.bounds = op.target_bounds;
                win.display_id = op.target_display;
                if op.restore_maximized {
                    win.maximized = true;
                }
                results.push(WindowOpResult {
                    window_id: op.window_id,
                    success: true,
                    elevated: false,
                    message: "已排布".into(),
                });
            } else {
                results.push(WindowOpResult {
                    window_id: op.window_id,
                    success: false,
                    elevated: false,
                    message: "窗口不存在".into(),
                });
            }
        }
        results
    }

    fn raise_behind(&self, _leader: WindowId, followers: &[WindowId]) -> Vec<WindowOpResult> {
        let guard = self.state.lock().unwrap();
        followers
            .iter()
            .map(|&id| {
                if guard.windows.iter().any(|w| w.identity.id == id) {
                    WindowOpResult {
                        window_id: id,
                        success: true,
                        elevated: false,
                        message: "已同组同浮".into(),
                    }
                } else {
                    WindowOpResult {
                        window_id: id,
                        success: false,
                        elevated: false,
                        message: "窗口不存在".into(),
                    }
                }
            })
            .collect()
    }

    fn send_unfocused_wheel(
        &self,
        target: WindowId,
        _delta: i16,
        _horizontal: bool,
        _strategy: SyncScrollStrategy,
    ) -> Result<(), PlatformError> {
        let guard = self.state.lock().unwrap();
        match guard.windows.iter().find(|w| w.identity.id == target) {
            Some(win) if win.elevated => Err(PlatformError::PermissionDenied("elevated".into())),
            Some(_) => Ok(()),
            None => Err(PlatformError::OsError("窗口不存在".into())),
        }
    }

    fn hide_windows(&self, windows: &[WindowId]) -> Vec<HideResult> {
        let mut guard = self.state.lock().unwrap();
        windows
            .iter()
            .map(|&id| {
                if let Some(win) = guard.windows.iter_mut().find(|w| w.identity.id == id) {
                    win.hidden_by_paneset = true;
                    HideResult {
                        window_id: id,
                        record: Some(HiddenWindowRecord {
                            window_id: id,
                            pid: win.identity.pid,
                            restore_bounds: Some(win.bounds),
                            method: HideMethod::WinCloak,
                        }),
                        success: true,
                        message: "已隐藏".into(),
                    }
                } else {
                    HideResult {
                        window_id: id,
                        record: None,
                        success: false,
                        message: "窗口不存在".into(),
                    }
                }
            })
            .collect()
    }

    fn unhide_windows(&self, records: &[HiddenWindowRecord]) -> Vec<WindowOpResult> {
        let mut guard = self.state.lock().unwrap();
        records
            .iter()
            .map(|rec| {
                if let Some(win) = guard
                    .windows
                    .iter_mut()
                    .find(|w| w.identity.id == rec.window_id)
                {
                    win.hidden_by_paneset = false;
                    if let Some(bounds) = rec.restore_bounds {
                        win.bounds = bounds;
                    }
                    WindowOpResult {
                        window_id: rec.window_id,
                        success: true,
                        elevated: false,
                        message: "已恢复显示".into(),
                    }
                } else {
                    WindowOpResult {
                        window_id: rec.window_id,
                        success: false,
                        elevated: false,
                        message: "窗口不存在".into(),
                    }
                }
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
