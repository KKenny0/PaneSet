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
    LiveGroup,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacement_of: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instances: Option<std::collections::BTreeMap<WindowId, u64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_scroll_before: Option<bool>,
}

impl SnapshotEntry {
    pub fn requires_readback(&self) -> bool {
        self.instances.is_some() || self.replacement_of.is_some()
    }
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

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HideMethod {
    WinStage {
        identity: WindowIdentity,
        token: u64,
    },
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
pub struct StageCheck {
    pub allowed: Vec<WindowId>,
    pub hide_candidates: Vec<WindowId>,
    pub elevated: Vec<WindowId>,
    pub unavailable: Vec<WindowId>,
    pub watchdog_ready: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StagePhase {
    Idle,
    Active,
    RecoveryPending,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageSource {
    pub identity: WindowIdentity,
    pub token: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageStatus {
    #[serde(default)]
    pub sources: Vec<StageSource>,
    pub phase: StagePhase,
    pub allowed: Vec<WindowId>,
    pub hidden: Vec<WindowId>,
    #[serde(default)]
    pub blocked: Vec<WindowId>,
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
    #[serde(default)]
    pub watchdog_ready: bool,
    pub capabilities: PlatformCapabilities,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub id: u64,
    pub command: Command,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewWindow {
    #[serde(flatten)]
    pub identity: WindowIdentity,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewBundle {
    pub version: u32,
    pub windows: Vec<ReviewWindow>,
    pub display_id: DisplayId,
    pub display_name: String,
    pub layout: ArrangementKind,
    pub gap: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplacementGuard {
    pub source_instance: u64,
    pub target_instance: u64,
    pub target_bounds: Rect,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Command {
    Ping,
    Status,
    ListDisplays,
    StageCheck {
        allow: Vec<WindowId>,
    },
    Overview,
    HudOverview,
    StageEnter {
        allow: Vec<WindowId>,
    },
    StageStatus,
    StageRelease {
        window_id: WindowId,
    },
    StageExit,
    ListWindows {
        display_id: Option<DisplayId>,
        include_minimized: bool,
    },
    PrepareReview {
        window_ids: Vec<WindowId>,
        display_id: Option<DisplayId>,
        layout: ArrangementKind,
        gap: Option<i32>,
    },
    RestoreReview {
        bundle: ReviewBundle,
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
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gap: Option<i32>,
    },
    ArrangeScreen {
        display_id: Option<DisplayId>,
        kind: ArrangementKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gap: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fallback_display: Option<DisplayId>,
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
    LiveGroupCreate {
        window_ids: Vec<WindowId>,
        display_id: Option<DisplayId>,
        kind: ArrangementKind,
        gap: Option<i32>,
    },
    LiveGroupGet,
    LiveGroupResize {
        seam_index: usize,
        ratio_bps: u16,
        commit: bool,
    },
    LiveGroupSwap,
    LiveGroupReplace {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        guard: Option<ReplacementGuard>,
        group_id: u64,
        target_id: WindowId,
        window_id: WindowId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pre_drag: Option<PreDragSnapshot>,
    },
    LiveGroupDissolve {
        restore: bool,
    },
    LiveGroupSyncScroll {
        enabled: bool,
    },
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveGroupSeam {
    pub index: usize,
    pub x: i32,
    pub y: i32,
    pub height: i32,
    /// Cumulative split ratio in basis points (`0..=10000`, e.g. `5000` = 50.00%).
    pub ratio_bps: u16,
    pub left_width: i32,
    pub right_width: i32,
    #[serde(default)]
    pub detent_label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveGroupInfo {
    pub id: u64,
    pub display_id: DisplayId,
    pub work_area: Rect,
    pub kind: ArrangementKind,
    pub gap: i32,
    pub member_ids: Vec<WindowId>,
    pub member_bounds: Vec<Rect>,
    pub bounding_box: Rect,
    pub seams: Vec<LiveGroupSeam>,
    pub sync_scroll: bool,
    pub sync_scroll_eligible: bool,
    #[serde(default)]
    pub sync_scroll_reason: Option<String>,
    #[serde(default)]
    pub origin_snapshot_id: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Overview {
    pub displays: Vec<DisplayArea>,
    pub windows: Vec<WindowInfo>,
    pub snapshots: Vec<SnapshotSummary>,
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
    Overview(Overview),
    Review(ReviewBundle),
    Status(DaemonStatus),
    StageCheck(StageCheck),
    Stage(StageStatus),
    Displays(Vec<DisplayArea>),
    Windows(Vec<WindowInfo>),
    Operation(OperationReport),
    Snapshots(Vec<SnapshotSummary>),
    LiveGroup(Option<LiveGroupInfo>),
    LiveGroupOperation {
        report: OperationReport,
        group: Option<LiveGroupInfo>,
    },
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
                gap: Some(24),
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

    #[test]
    fn live_group_command_and_response_roundtrip() {
        let create = Request {
            id: 10,
            command: Command::LiveGroupCreate {
                window_ids: vec![WindowId(1), WindowId(2)],
                display_id: Some(DisplayId(1)),
                kind: ArrangementKind::Columns,
                gap: Some(12),
            },
        };
        let wire = serde_json::to_string(&create).expect("serialize create");
        let back: Request = serde_json::from_str(&wire).expect("deserialize create");
        assert_eq!(create, back);

        let resize = Request {
            id: 11,
            command: Command::LiveGroupResize {
                seam_index: 0,
                ratio_bps: 5000,
                commit: false,
            },
        };
        let wire_r = serde_json::to_string(&resize).expect("serialize resize");
        let back_r: Request = serde_json::from_str(&wire_r).expect("deserialize resize");
        assert_eq!(resize, back_r);

        let info = LiveGroupInfo {
            id: 1,
            display_id: DisplayId(1),
            work_area: Rect::new(0, 40, 2560, 1400),
            kind: ArrangementKind::Columns,
            gap: 12,
            member_ids: vec![WindowId(1), WindowId(2)],
            member_bounds: vec![
                Rect::new(0, 40, 1274, 1400),
                Rect::new(1286, 40, 1274, 1400),
            ],
            bounding_box: Rect::new(0, 40, 2560, 1400),
            seams: vec![LiveGroupSeam {
                index: 0,
                x: 1280,
                y: 40,
                height: 1400,
                ratio_bps: 5000,
                left_width: 1274,
                right_width: 1274,
                detent_label: Some("50 : 50 居中".into()),
            }],
            sync_scroll: false,
            sync_scroll_eligible: false,
            sync_scroll_reason: Some("未验证应用".into()),
            origin_snapshot_id: Some(3),
        };
        let resp = Response {
            id: 10,
            payload: Ok(ResponsePayload::LiveGroupOperation {
                report: OperationReport {
                    outcomes: Vec::new(),
                    snapshot_id: Some(3),
                    notice: "已建立活组".into(),
                },
                group: Some(info),
            }),
        };
        let resp_wire = serde_json::to_string(&resp).expect("serialize live group resp");
        let resp_back: Response =
            serde_json::from_str(&resp_wire).expect("deserialize live group resp");
        assert_eq!(resp, resp_back);
    }
}
