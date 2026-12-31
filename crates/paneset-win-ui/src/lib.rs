#[cfg(windows)]
mod badges;
#[cfg(windows)]
pub mod d2d;
#[cfg(windows)]
pub mod daemon_host;
#[cfg(windows)]
pub mod drag_monitor;
#[cfg(windows)]
pub mod drag_overlay;
#[cfg(windows)]
pub mod hotkeys;
#[cfg(windows)]
pub mod hud_overview;
pub mod ime_input;
pub mod ipc_client;
pub mod layout_box;
#[cfg(windows)]
pub mod live_group_chrome;
#[cfg(feature = "panels-preview")]
pub mod panels;
#[cfg(feature = "paper-ui")]
pub mod paper;
#[cfg(all(windows, feature = "panels-preview"))]
mod replacement;
pub mod settings;
#[cfg(windows)]
pub mod settings_window;
#[cfg(windows)]
mod stage;
#[cfg(windows)]
mod stage_output;
pub mod state;
#[cfg(windows)]
pub mod sync_scroll;
pub mod theme;
#[cfg(windows)]
pub mod thumbnails;
#[cfg(windows)]
pub mod tray;
#[cfg(windows)]
pub mod tray_popover;
#[cfg(windows)]
pub mod undo_toast;

#[cfg(windows)]
pub mod motion;

#[cfg(windows)]
mod icon_pixels;
#[cfg(windows)]
mod icons;
