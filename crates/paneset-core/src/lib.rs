#![forbid(unsafe_code)]

pub mod drag;
pub mod engine;
pub mod index;
pub mod layout;
pub mod live_group;
pub mod selection;
pub mod snapshots;

pub use drag::{
    DragPlacementCommit, DragPlacementStateMachine, DragThumbSlot, DragToolbar, DragZoneView,
    ZoneTemplateCatalog,
};
pub use engine::{PaneSetEngine, PlannedBatch, WindowOp, WindowOpResult};
pub use index::{IndexEvent, WindowIndex};
pub use layout::{
    DEFAULT_GAP, LayoutError, MIN_PANE_HEIGHT, MIN_PANE_WIDTH, arrange, validate_min_size, zones,
};
pub use live_group::{
    COACTIVATE_GUARD_MS, CoActivateDecision, DETENT_33_BPS, DETENT_50_BPS, DETENT_67_BPS,
    DRIFT_TOLERANCE_PX, LiveGroup, SELF_OP_SUPPRESS_MS, SyncScrollStrategy, apply_magnetic_detent,
    compute_live_group_layout, sync_scroll_strategy_for,
};
pub use selection::{OverviewItem, OverviewPreview, OverviewSelection};
pub use snapshots::{SnapshotError, SnapshotStack};
