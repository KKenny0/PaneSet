use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::Sender;

use paneset_core::{SyncScrollStrategy, WindowOp, WindowOpResult};
use paneset_protocol::{
    DisplayArea, DisplayId, HiddenWindowRecord, HideMethod, PlatformCapabilities, Rect, WindowId,
    WindowIdentity, WindowInfo,
};
use serde::{Deserialize, Serialize};

use crate::{
    EventStreamGuard, HideResult, PlatformDriver, PlatformError, PlatformEvent,
    deterministic_instance_token,
};

pub const MOCK_STATE_FILE_ENV: &str = "PANESET_MOCK_STATE_FILE";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MockDesktopSnapshot {
    pub displays: Vec<DisplayArea>,
    pub windows: Vec<WindowInfo>,
    pub foreground: Option<WindowId>,
}

#[derive(Debug)]
struct MockState {
    displays: Vec<DisplayArea>,
    windows: Vec<WindowInfo>,
    foreground: Option<WindowId>,
    override_path: Option<PathBuf>,
    last_override_bytes: Option<Vec<u8>>,
}

impl MockState {
    fn new(
        displays: Vec<DisplayArea>,
        windows: Vec<WindowInfo>,
        foreground: Option<WindowId>,
        override_path: Option<PathBuf>,
    ) -> Self {
        Self {
            displays,
            windows,
            foreground,
            override_path,
            last_override_bytes: None,
        }
    }

    fn sync_external_override(&mut self) {
        let Some(path) = self.override_path.as_ref() else {
            return;
        };
        let Ok(bytes) = std::fs::read(path) else {
            return;
        };
        // Why: only reload when the file bytes change so in-memory apply_batch/hide mutations survive between test edits.
        if self.last_override_bytes.as_deref() == Some(bytes.as_slice()) {
            return;
        }
        if let Ok(snapshot) = serde_json::from_slice::<MockDesktopSnapshot>(&bytes) {
            self.displays = snapshot.displays;
            self.windows = snapshot.windows;
            self.foreground = snapshot.foreground;
            self.last_override_bytes = Some(bytes);
        }
    }
}

fn env_override_path() -> Option<PathBuf> {
    std::env::var_os(MOCK_STATE_FILE_ENV)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

pub struct MockPlatformDriver {
    state: Mutex<MockState>,
}

impl MockPlatformDriver {
    pub fn from_snapshot(snapshot: MockDesktopSnapshot, override_path: Option<PathBuf>) -> Self {
        Self {
            state: Mutex::new(MockState::new(
                snapshot.displays,
                snapshot.windows,
                snapshot.foreground,
                override_path,
            )),
        }
    }

    pub fn snapshot(&self) -> MockDesktopSnapshot {
        let mut guard = self.state.lock().unwrap();
        guard.sync_external_override();
        MockDesktopSnapshot {
            displays: guard.displays.clone(),
            windows: guard.windows.clone(),
            foreground: guard.foreground,
        }
    }

    pub fn unplug_display(&self, id: DisplayId) -> bool {
        let mut guard = self.state.lock().unwrap();
        guard.sync_external_override();
        if guard.displays.len() <= 1 || !guard.displays.iter().any(|d| d.id == id) {
            return false;
        }
        guard.displays.retain(|d| d.id != id);
        if !guard.displays.iter().any(|d| d.is_primary)
            && let Some(first) = guard.displays.first_mut()
        {
            first.is_primary = true;
        }
        true
    }

    pub fn recreate_window_same_title(&self, id: WindowId, new_started_ticks: i64) -> bool {
        let mut guard = self.state.lock().unwrap();
        guard.sync_external_override();
        let Some(win) = guard.windows.iter_mut().find(|w| w.identity.id == id) else {
            return false;
        };
        win.identity.started_ticks = new_started_ticks;
        win.identity.generation = 0;
        true
    }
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
            state: Mutex::new(MockState::new(
                displays,
                windows,
                Some(WindowId(101)),
                env_override_path(),
            )),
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
            state: Mutex::new(MockState::new(
                displays,
                windows,
                Some(WindowId(101)),
                env_override_path(),
            )),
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
        let mut guard = self.state.lock().unwrap();
        guard.sync_external_override();
        Ok(guard.displays.clone())
    }

    fn list_windows(&self) -> Result<Vec<WindowInfo>, PlatformError> {
        let mut guard = self.state.lock().unwrap();
        guard.sync_external_override();
        Ok(guard.windows.clone())
    }

    fn foreground_window(&self) -> Option<WindowId> {
        let mut guard = self.state.lock().unwrap();
        guard.sync_external_override();
        guard.foreground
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
                            method: if cfg!(target_os = "macos") {
                                HideMethod::MacCornerPark
                            } else {
                                HideMethod::WinCloak
                            },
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

    fn supports_window_instances(&self) -> bool {
        true
    }

    fn bind_window_instance(&self, identity: &WindowIdentity) -> Result<u64, String> {
        if identity.generation == 0 {
            return Err("窗口身份无效。".into());
        }
        let mut guard = self.state.lock().unwrap();
        guard.sync_external_override();
        let live = guard.windows.iter().any(|w| {
            !w.elevated
                && w.identity.id == identity.id
                && w.identity.pid == identity.pid
                && w.identity.thread_id == identity.thread_id
                && w.identity.started_ticks == identity.started_ticks
                && w.identity.class_name == identity.class_name
        });
        if !live {
            return Err("审阅窗口已变化".into());
        }
        Ok(deterministic_instance_token(identity))
    }

    fn window_instance_matches(&self, identity: &WindowIdentity, instance: u64) -> bool {
        if instance == 0
            || identity.generation == 0
            || instance != deterministic_instance_token(identity)
        {
            return false;
        }
        let mut guard = self.state.lock().unwrap();
        guard.sync_external_override();
        guard.windows.iter().any(|w| {
            !w.elevated
                && w.identity.id == identity.id
                && w.identity.pid == identity.pid
                && w.identity.thread_id == identity.thread_id
                && w.identity.started_ticks == identity.started_ticks
                && w.identity.class_name == identity.class_name
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_token_vector_and_mock_instance_verification() {
        let driver = MockPlatformDriver::with_six_window_desktop();
        assert!(driver.supports_window_instances());

        let mut identity = driver.list_windows().unwrap()[0].identity.clone();
        identity.generation = 1;
        let token = driver
            .bind_window_instance(&identity)
            .expect("bind mock window");
        assert_eq!(token, 0x54cf061f35eee467);
        assert_eq!(token, deterministic_instance_token(&identity));
        assert!(driver.window_instance_matches(&identity, token));
        assert!(!driver.window_instance_matches(&identity, token.wrapping_add(1)));

        let mut zero_gen = identity.clone();
        zero_gen.generation = 0;
        assert!(driver.bind_window_instance(&zero_gen).is_err());
        assert!(!driver.window_instance_matches(&zero_gen, token));

        let mut wrong_class = identity.clone();
        wrong_class.class_name = "OtherWindow".into();
        let wrong_token = deterministic_instance_token(&wrong_class);
        assert!(!driver.window_instance_matches(&wrong_class, wrong_token));
    }

    #[test]
    fn mock_unplug_display_recreate_window_and_override_sync() {
        let driver = MockPlatformDriver::with_sample_desktop();
        assert!(driver.unplug_display(DisplayId(2)));
        assert_eq!(driver.list_displays().unwrap().len(), 1);
        assert!(!driver.unplug_display(DisplayId(1)));

        let mut win103 = driver
            .list_windows()
            .unwrap()
            .into_iter()
            .find(|w| w.identity.id == WindowId(103))
            .unwrap();
        win103.identity.generation = 1;
        let old_token = driver.bind_window_instance(&win103.identity).unwrap();
        assert!(driver.window_instance_matches(&win103.identity, old_token));

        assert!(driver.recreate_window_same_title(WindowId(103), 99_999));
        let recreated = driver
            .list_windows()
            .unwrap()
            .into_iter()
            .find(|w| w.identity.id == WindowId(103))
            .unwrap();
        assert_eq!(recreated.title, win103.title);
        assert_eq!(recreated.app_name, win103.app_name);
        assert_eq!(recreated.identity.started_ticks, 99_999);
        assert!(!driver.window_instance_matches(&win103.identity, old_token));

        let temp_file =
            std::env::temp_dir().join(format!("paneset-mock-override-{}.json", std::process::id()));
        let mut snap = driver.snapshot();
        let file_driver = MockPlatformDriver::from_snapshot(snap.clone(), Some(temp_file.clone()));
        assert_eq!(file_driver.list_displays().unwrap().len(), 1);

        let applied = file_driver.apply_batch(&[WindowOp {
            window_id: WindowId(101),
            pid: 1001,
            target_bounds: Rect::new(10, 40, 800, 600),
            current_bounds: Rect::new(120, 120, 1100, 820),
            normal_bounds: None,
            source_display: DisplayId(1),
            target_display: DisplayId(1),
            unmaximize: false,
            restore_maximized: false,
            raise: false,
        }]);
        assert!(applied[0].success);

        snap.windows
            .iter_mut()
            .find(|w| w.identity.id == WindowId(101))
            .unwrap()
            .bounds = Rect::new(50, 50, 900, 700);
        std::fs::write(&temp_file, serde_json::to_vec(&snap).unwrap()).unwrap();
        let reloaded = file_driver.list_windows().unwrap();
        assert_eq!(
            reloaded
                .iter()
                .find(|w| w.identity.id == WindowId(101))
                .unwrap()
                .bounds,
            Rect::new(50, 50, 900, 700)
        );

        let applied2 = file_driver.apply_batch(&[WindowOp {
            window_id: WindowId(101),
            pid: 1001,
            target_bounds: Rect::new(0, 40, 1274, 1400),
            current_bounds: Rect::new(50, 50, 900, 700),
            normal_bounds: None,
            source_display: DisplayId(1),
            target_display: DisplayId(1),
            unmaximize: false,
            restore_maximized: false,
            raise: false,
        }]);
        assert!(applied2[0].success);
        let kept = file_driver.list_windows().unwrap();
        assert_eq!(
            kept.iter()
                .find(|w| w.identity.id == WindowId(101))
                .unwrap()
                .bounds,
            Rect::new(0, 40, 1274, 1400)
        );
        let _ = std::fs::remove_file(&temp_file);
    }
}
