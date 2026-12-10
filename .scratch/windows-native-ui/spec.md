# Windows Native Direct2D App (Milestone A)

- **Status**: ready-for-agent
- **Progress**: implemented and verified on Windows 10 19045; awaiting CI and PR merge before Milestone B
- **Issue**: #2
- **Branch**: `feat/win-native-ui-mvp`
- **ADR**: [ADR-0001](../../docs/adr/0001-rust-dual-platform-stage-workbench.md)

## Scope

Milestone A delivers the Windows desktop entry point `paneset-app.exe` in `crates/paneset-win-ui` with zero new IPC commands, zero new daemon flags, and zero changes to `src/PaneSet/` or `tests/PaneSet.Checks/`.

Included in Milestone A:
1. Single-instance `paneset-app.exe` (`windows_subsystem = "windows"` in release) supervising sibling `panesetd.exe` and `paneset-watchdog.exe` without console windows.
2. System tray icon (`Shell_NotifyIconW`) with programmatic 1+2 optical mark, `TaskbarCreated` recovery, native right-click fallback menu, and Surface 4A 336 dip popover.
3. Global hotkeys (`Ctrl+Alt+Space`, `Ctrl+Alt+2`, `Ctrl+Alt+1`, `Ctrl+Alt+Z`) with non-crashing conflict reporting in Surface 4A.
4. Direct2D, DirectWrite, and DirectComposition renderer using Obsidian (dark) and Alabaster (light) palettes, OS-build-aware backdrop gating, and Per-Monitor V2 DPI scaling.
5. Single-line IME-safe search (`WM_IME_STARTCOMPOSITION`, `WM_IME_COMPOSITION`, `ImmSetCompositionWindow`) and zero-copy live `DwmRegisterThumbnail` pool with viewport scroll clipping and full handle cleanup on hide.
6. Surface 1 Command and Overview HUD bound to existing Phase 1 RPCs (`Status`, `ListDisplays`, `ListWindows`, `ListSnapshots`, `Arrange`, `ArrangeMru`, `ArrangeScreen`, `Undo`, `Shutdown`).

Deferred to Milestone B and later PRs:
- Surface 2B Shift+Drag blueprint overlay.
- Surface 4B two-column settings sheet.
- LiveGroup and Stage Mode.
