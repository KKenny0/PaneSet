# Milestone B Specification

- **Status**: ready-for-agent
- **Progress**: implemented and verified on Windows 10 19045; awaiting dual-OS CI and review
- **Issue**: #2
- **Branch**: `feat/win-native-ui-milestone-b`
- **Base**: `main` (`302f42b`)

## Scope

Milestone B delivers three scoped workstreams from Issue #2 with zero new IPC commands, zero new daemon flags, and zero edits to `src/PaneSet/` or `tests/PaneSet.Checks/`:

1. **Surface 2B Drag-to-Zone Blueprint + 5s Undo Toast**:
   - `DragMonitor` (`crates/paneset-win-ui/src/drag_monitor.rs`) wires `paneset_core::DragPlacementStateMachine` to Win32 `EVENT_SYSTEM_MOVESIZESTART/END`, `SM_SWAPBUTTON`-safe primary button checks, configurable drag modifier (`Shift` / `Alt` / `Ctrl+Shift`), drag-only low-level keyboard/mouse hooks, and a drag-only 16 ms timer (0 idle timer wakeups).
   - `DragOverlay` (`crates/paneset-win-ui/src/drag_overlay.rs`) renders the click-through, non-activating (`WS_EX_TRANSPARENT | WS_EX_NOACTIVATE`) Direct2D/DirectComposition 6-template architectural blueprint overlay across the active pointer monitor's work area.
   - `UndoToast` (`crates/paneset-win-ui/src/undo_toast.rs`) renders a 5-second non-activating (`WS_EX_NOACTIVATE`) toast after `PlaceWindow` IPC commits with one-click Undo.
2. **Surface 4B Two-Column Settings (`Ctrl+,`) + Persistence**:
   - `AppSettings` (`crates/paneset-win-ui/src/settings.rs`) persists theme preference, window gap, default layout, drag toggle/modifier, startup preference, and global hotkey bindings atomically to `%LOCALAPPDATA%\PaneSet\settings.json`, plus `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` startup registration.
   - `SettingsWindow` (`crates/paneset-win-ui/src/settings_window.rs`) provides the two-column Direct2D settings window with live shortcut recorder, Adobe Photoshop `Ctrl+Alt+Z` conflict hint with one-click `Ctrl+Shift+Z` fix, PowerToys FancyZones `Shift+Drag` coexistence hint, live theme switching, and startup toggle.
   - Wired into Surface 1 top-bar gear button + `Ctrl+,`, Surface 4A tray popover button + `Ctrl+,`, and native right-click tray menu.
3. **Phase 1 Parity Debt**:
   - Added Windows Named Pipe CLI E2E tests in `crates/paneset-cli/tests/cli_e2e.rs`.
   - Wired `NSWorkspaceDidActivateApplicationNotification`, `NSWorkspaceDidTerminateApplicationNotification`, and per-PID `AXObserver` callbacks in `crates/paneset-platform/src/macos/events.rs` and `ffi.rs`.
