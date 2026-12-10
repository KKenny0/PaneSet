# Milestone B Verification

- **Date**: 2026-12-10
- **Issue**: #2 (`feat/win-native-ui-milestone-b`)
- **Host**: Windows 10 19045.3208 x64, dual 2560x1440 monitors at 100% scale, top taskbar 40px, non-elevated user (`Admin=False`)
- **Toolchain**: `rustc 1.100.1`, `cargo 1.100.1`, `stable-x86_64-pc-windows-msvc`

## Build and test gate

```text
cargo fmt --all -- --check                                  exit 0
cargo clippy --workspace --all-targets -- -D warnings       exit 0
cargo test --workspace                                      exit 0 (54 passed, 0 failed)
cargo build --workspace --release                           exit 0
```

Release binary sizes:
- `paneset-app.exe`: 1.8 MB
- `panesetd.exe`: 2.0 MB
- `paneset.exe`: 1.1 MB
- `paneset-watchdog.exe`: 819 KB

## Verified checks on Windows 10 19045

| Check | Method | Result |
| --- | --- | --- |
| Windows Named Pipe CLI E2E | `cargo test -p paneset-cli --test cli_e2e` (`windows_cli_exits_nonzero_when_all_window_ops_fail`, `windows_cli_named_pipe_roundtrip_ping_displays_place_and_undo`) | Pass; all 3 tests pass (text + `--json` failure exit codes and `ping`, `displays`, `place`, `undo` roundtrip) |
| Settings persistence and startup registry | Unit tests (`settings_json_roundtrip_and_corrupt_fallback`, `hotkey_capture_validation_and_duplicate_detection`, `drag_modifier_exact_matching_rejects_extra_keys`, `startup_registry_helper_roundtrips_isolated_value`) | Pass; atomic save/load, corrupt fallback, and `HKCU\...\Run` write/read/delete verified |
| Surface 4B UI and Photoshop conflict fix | Launch release `paneset-app.exe` -> open Surface 1 -> click gear button -> verify HUD hides and Settings opens -> click `一键改为 Ctrl+Shift+Z` -> inspect `settings.json`, `PrintWindow` screenshots (Light + Dark tabs), and Surface 4A popover | Pass; `settings.json` saved `modifiers=6, vk=90`, Win32 `RegisterHotKey` rebound `Ctrl+Shift+Z` cleanly (conflicts dropped from 2 to 1), Surface 4A updated Undo keycap to `Ctrl+Shift+Z`, Appearance tab switched live to Obsidian Dark |
| Surface 4B `WM_CLOSE` survival | Send `WM_CLOSE` (`0x0010`) to `PaneSetSettingsWindow`, then reopen via Surface 4A popover button | Pass; `IsWindow=True`, `hidden=True`, reopened cleanly |
| Surface 2B overlay and Undo Toast properties | Unit render tests (`drag_overlay_is_click_through_non_activating_and_renders_cleanly`, `undo_toast_is_non_activating_and_renders_cleanly`) + live HWND style inspection on release `paneset-app.exe` | Pass; `PaneSetDragOverlayWindow` has `WS_EX_TRANSPARENT | WS_EX_NOACTIVATE`; `PaneSetUndoToastWindow` has `WS_EX_NOACTIVATE` |
| `PlaceWindow` IPC and Undo | Place live Notepad window via `paneset place --template main-side --zone 0` against `paneset-app`-supervised daemon, then `undo --steps 1` | Pass; `(147,160)` -> `(0,40) 1698x1400` -> restored `(147,160)` |
| Live interactive drag loop (`SM_SWAPBUTTON=1`) | Unlocked Windows 10 desktop with UTF-8 BOM `settings.json` (`drag_modifier=alt` to avoid colliding with running C# `PaneSet`'s `Shift`): real mouse drag on Notepad title bar at `(307,260) 666x493` -> hold `Alt` -> hover template slot #3 (`MainAndSide`) -> hover Zone 0 -> release swapped primary button -> click `撤销` on 5 s `UndoToast` | Pass; Surface 2B blueprint overlay engaged (`CopyFromScreen` verified 2/3 Optical Jade zone + reticle + 6-template dock + bottom pill), Notepad snapped to `(0,40) 1698x1400`, `UndoToast` appeared without stealing focus (`focus_not_toast=True`), clicking Toast `撤销` dismissed toast and restored exact pre-drag bounds `(307,260) 666x493` (`exact_match=True`) |
| Idle footprint and clean quit | Sample `WorkingSetPrivate` and `PercentProcessorTime` after opening HUD, Settings, and Popover, then send `WM_APP_QUIT` | Pass; `paneset-app` 13.96 MB, `panesetd` 6.61 MB, `paneset-watchdog` 5.76 MB, 0% CPU across all 3 (includes ~4.8 MB/process host DLP injection), 0 leftover Rust processes |

## Remaining host coverage boundaries

- **UI startup toggle -> reboot check**: `startup_registry_helper_roundtrips_isolated_value` verified `HKCU\...\Run` write, read, and delete on an isolated test value name; toggling the live `PaneSet` startup entry and rebooting was not run so the host's existing Run entry stayed untouched.
- **macOS `NSWorkspace` + `AXObserver` live callbacks**: `macos-latest` CI verifies compilation, clippy, pure mapping (`maps_ax_notifications_to_platform_events`), and `EventStreamGuard` `< 100 ms` teardown; live `AXObserver` and `NSWorkspace` event delivery requires a macOS host with Accessibility permission granted.
