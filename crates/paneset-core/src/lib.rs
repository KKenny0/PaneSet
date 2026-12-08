#![forbid(unsafe_code)]

pub mod drag;
pub mod engine;
pub mod index;
pub mod layout;
pub mod selection;
pub mod snapshots;

pub use drag::{
    DragPlacementCommit, DragPlacementStateMachine, DragThumbSlot, DragZoneView,
    ZoneTemplateCatalog,
};
pub use engine::{PaneSetEngine, PlannedBatch, WindowOp, WindowOpResult};
pub use index::{IndexEvent, WindowIndex};
pub use layout::{
    DEFAULT_GAP, LayoutError, MIN_PANE_HEIGHT, MIN_PANE_WIDTH, arrange, validate_min_size, zones,
};
pub use selection::{OverviewItem, OverviewPreview, OverviewSelection};
pub use snapshots::{SnapshotError, SnapshotStack};
