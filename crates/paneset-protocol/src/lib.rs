use serde::{Deserialize, Serialize};

/// Physical or logical pixel rectangle used across layout, snapshots, and platform drivers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Checks whether a point lies inside `[x, x + width) × [y, y + height)` using `i64`
    /// arithmetic so extreme coordinates never overflow.
    pub const fn contains(&self, point: Point) -> bool {
        if self.width <= 0 || self.height <= 0 {
            return false;
        }
        let px = point.x as i64;
        let py = point.y as i64;
        let left = self.x as i64;
        let top = self.y as i64;
        let right = left + self.width as i64;
        let bottom = top + self.height as i64;
        px >= left && py >= top && px < right && py < bottom
    }

    pub const fn right(&self) -> i64 {
        self.x as i64 + self.width as i64
    }

    pub const fn bottom(&self) -> i64 {
        self.y as i64 + self.height as i64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Opaque cross-platform display identifier (`HMONITOR` on Windows, `CGDirectDisplayID` on macOS).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct DisplayId(pub u64);

/// Opaque cross-platform window identifier (`HWND` on Windows, `CGWindowID` on macOS).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct WindowId(pub u64);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisplayArea {
    pub id: DisplayId,
    pub name: String,
    pub work_area: Rect,
    pub bounds: Rect,
    pub scale_factor: f64,
    pub is_primary: bool,
}

/// Five-tuple + generation window identity matching PaneSet's failure-safe model:
/// a recycled OS handle or restarted PID must never match a stale snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WindowIdentity {
    pub id: WindowId,
    pub pid: u32,
    pub thread_id: u32,
    pub started_ticks: i64,
    pub class_name: String,
    pub generation: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowInfo {
    pub identity: WindowIdentity,
    pub app_name: String,
    pub title: String,
    pub bounds: Rect,
    #[serde(default)]
    pub normal_bounds: Option<Rect>,
    pub display_id: DisplayId,
    pub maximized: bool,
    pub minimized: bool,
    pub elevated: bool,
    pub hidden_by_paneset: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArrangementKind {
    #[default]
    Automatic,
    Columns,
    MainAndOthers,
    Grid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ZoneTemplate {
    #[default]
    TwoColumns,
    ThreeColumns,
    MainAndSide,
    SideAndMain,
    TwoRows,
    Grid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SnapshotKind {
    Arrange,
    SingleDrop,
    MruPair,
    Stage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreDragSnapshot {
    pub bounds: Rect,
    #[serde(default)]
    pub normal_bounds: Option<Rect>,
    pub display_id: DisplayId,
    pub maximized: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowStateSnapshot {
    pub identity: WindowIdentity,
    pub title: String,
    pub bounds: Rect,
    #[serde(default)]
    pub normal_bounds: Option<Rect>,
    pub display_id: DisplayId,
    pub maximized: bool,
    pub was_hidden: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotEntry {
    pub id: u64,
    pub created_unix_ms: u64,
    pub label: String,
    pub kind: SnapshotKind,
    pub windows: Vec<WindowStateSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotSummary {
    pub id: u64,
    pub created_unix_ms: u64,
    pub label: String,
    pub kind: SnapshotKind,
    pub window_count: usize,
}

impl From<&SnapshotEntry> for SnapshotSummary {
    fn from(entry: &SnapshotEntry) -> Self {
        Self {
            id: entry.id,
            created_unix_ms: entry.created_unix_ms,
            label: entry.label.clone(),
            kind: entry.kind,
            window_count: entry.windows.len(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HideMethod {
    WinCloak,
    WinShowHide,
    MacCornerPark,
    MacAppHide,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HiddenWindowRecord {
    pub window_id: WindowId,
    pub pid: u32,
    pub restore_bounds: Option<Rect>,
    pub method: HideMethod,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchdogState {
    pub daemon_pid: u32,
    pub clean_shutdown: bool,
    pub hidden_windows: Vec<HiddenWindowRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformCapabilities {
    pub os: String,
    pub accessibility_trusted: bool,
    pub cloak_supported: bool,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DaemonStatus {
    pub version: String,
    pub pid: u32,
    pub uptime_ms: u64,
    pub display_count: usize,
    pub window_count: usize,
    pub snapshot_count: usize,
    pub hidden_count: usize,
    pub capabilities: PlatformCapabilities,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub id: u64,
    pub command: Command,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Command {
    Ping,
    Status,
    ListDisplays,
    ListWindows {
        display_id: Option<DisplayId>,
        include_minimized: bool,
    },
    Arrange {
        window_ids: Vec<WindowId>,
        display_id: Option<DisplayId>,
        kind: ArrangementKind,
        gap: Option<i32>,
    },
    ArrangeMru {
        count: usize,
        display_id: Option<DisplayId>,
        kind: ArrangementKind,
    },
    ArrangeScreen {
        display_id: Option<DisplayId>,
        kind: ArrangementKind,
    },
    PlaceWindow {
        window_id: WindowId,
        display_id: DisplayId,
        template: ZoneTemplate,
        zone_index: usize,
        #[serde(default)]
        gap: Option<i32>,
        #[serde(default)]
        pre_drag: Option<PreDragSnapshot>,
    },
    Undo {
        steps: usize,
    },
    ListSnapshots,
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Response {
    pub id: u64,
    pub payload: Result<ResponsePayload, ErrorPayload>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "kebab-case")]
pub enum ResponsePayload {
    Pong,
    Status(DaemonStatus),
    Displays(Vec<DisplayArea>),
    Windows(Vec<WindowInfo>),
    Operation(OperationReport),
    Snapshots(Vec<SnapshotSummary>),
    Ack,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorPayload {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowOutcome {
    pub window_id: WindowId,
    pub title: String,
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationReport {
    pub outcomes: Vec<WindowOutcome>,
    pub snapshot_id: Option<u64>,
    pub notice: String,
}

impl OperationReport {
    pub fn all_succeeded(&self) -> bool {
        !self.outcomes.is_empty() && self.outcomes.iter().all(|o| o.success)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_contains_handles_negative_and_boundary_coords() {
        let r = Rect::new(-2560, -1440, 2560, 1440);
        assert!(r.contains(Point::new(-2560, -1440)));
        assert!(r.contains(Point::new(-1, -1)));
        assert!(!r.contains(Point::new(0, 0)));
        assert!(!r.contains(Point::new(-2561, -1440)));

        let extreme = Rect::new(i32::MAX - 10, 0, 100, 100);
        assert!(extreme.contains(Point::new(i32::MAX, 50)));
    }

    #[test]
    fn request_response_json_roundtrip() {
        let req = Request {
            id: 42,
            command: Command::ArrangeMru {
                count: 3,
                display_id: Some(DisplayId(1)),
                kind: ArrangementKind::MainAndOthers,
            },
        };
        let wire = serde_json::to_string(&req).expect("serialize request");
        let parsed: Request = serde_json::from_str(&wire).expect("deserialize request");
        assert_eq!(req, parsed);

        let resp = Response {
            id: 42,
            payload: Ok(ResponsePayload::Operation(OperationReport {
                outcomes: vec![WindowOutcome {
                    window_id: WindowId(7),
                    title: "Spec.pdf".into(),
                    success: true,
                    message: "已排布".into(),
                }],
                snapshot_id: Some(9),
                notice: "已排布 1 扇窗口".into(),
            })),
        };
        let resp_wire = serde_json::to_string(&resp).expect("serialize response");
        let resp_parsed: Response = serde_json::from_str(&resp_wire).expect("deserialize response");
        assert_eq!(resp, resp_parsed);
    }

    #[test]
    fn watchdog_state_roundtrip() {
        let state = WatchdogState {
            daemon_pid: 12345,
            clean_shutdown: false,
            hidden_windows: vec![HiddenWindowRecord {
                window_id: WindowId(99),
                pid: 456,
                restore_bounds: Some(Rect::new(100, 200, 800, 600)),
                method: HideMethod::MacCornerPark,
            }],
        };
        let wire = serde_json::to_string(&state).expect("serialize watchdog state");
        let back: WatchdogState = serde_json::from_str(&wire).expect("deserialize watchdog state");
        assert_eq!(state, back);
    }
}
