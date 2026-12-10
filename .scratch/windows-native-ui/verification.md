# Milestone A Windows Hardware Verification

- **Date**: 2026-12-10
- **Issue**: #2 (`feat/win-native-ui-mvp`)
- **Host**: Windows 10 19045.3208 x64, dual 2560x1440 monitors at 100% scale, top taskbar 40px, standard non-elevated user (`Admin=False`)
- **Toolchain**: `rustc 1.100.1`, `cargo 1.100.1`, `stable-x86_64-pc-windows-msvc`

## Build and test gate

All four workspace commands pass on the final tree:

```text
cargo fmt --all -- --check                                  exit 0
cargo clippy --workspace --all-targets -- -D warnings       exit 0
cargo test --workspace                                      exit 0 (44 passed, 0 failed)
cargo build --workspace --release                           exit 0
```

Release binary sizes:
- `paneset-app.exe`: 1.6 MB
- `panesetd.exe`: 2.0 MB
- `paneset.exe`: 1.1 MB
- `paneset-watchdog.exe`: 819 KB

## Measured performance and resource gates

### 1. Summon latency (target: under 16 ms)

Measured on release `paneset-app.exe` across 50 consecutive summon and close cycles on the live desktop with 6 active windows and 6 registered DWM thumbnails (`thumbs=6`, `dpi=96`):

| Stage | n | Min | Median | p90 | Max |
| --- | --- | --- | --- | --- | --- |
| Total (`summon_hud` to visible painted frame) | 50 | 11.22 ms | 13.32 ms | 21.56 ms | 63.37 ms |
| IPC (`ListDisplays` + `ListWindows` + `ListSnapshots`) | 50 | 3.37 ms | 4.78 ms | 9.58 ms | 53.62 ms |
| DWM thumbnail sync (`DwmRegisterThumbnail` + update) | 50 | 2.74 ms | 3.17 ms | 3.87 ms | 4.77 ms |
| Direct2D / DirectWrite / DirectComposition render | 50 | 2.33 ms | 2.56 ms | 2.86 ms | 8.28 ms |
| Window show (`SetWindowPos` + `SetForegroundWindow`) | 50 | 1.75 ms | 2.56 ms | 3.54 ms | 19.61 ms |

- **Verdict**: Warm summon median is **13.32 ms** (under 16 ms), while p90 is **21.56 ms** and first-ever cold open in a fresh process is **38.96 ms** (`ipc=6.50 ms`, `thumbs=3.03 ms`, `render=8.28 ms`, `show=19.61 ms`). Cold open does not meet `< 16 ms` because of one-time DirectWrite CJK glyph cache warm-up (`8.28 ms`) and Windows 10 `ACCENT_ENABLE_ACRYLICBLURBEHIND` first-show DWM shader setup (`19.61 ms`).
- **Limiter on warm runs**: `ipc_ms` (4.78 ms median, 35.9% of total), caused by three sequential Named Pipe roundtrips and live `EnumWindows` inside `panesetd`. Earlier `72 ms` spikes were reduced by coalescing `WinEventHook` bursts in `panesetd` and filtering `WS_EX_TOOLWINDOW` windows inside `events.rs`.

### 2. Idle footprint (target: under 20 MB combined private working set, ~0% CPU)

Measured via `Win32_PerfFormattedData_PerfProc_Process` (`WorkingSetPrivate` and `PercentProcessorTime`) on release binaries while HUD and popover are hidden:

| Process | Startup idle PrivWS | Post-50-cycles idle PrivWS | Idle CPU |
| --- | --- | --- | --- |
| `paneset-app.exe` (WARP) | 8.16 MB | 14.64 MB | 0% |
| `panesetd.exe` | 6.61 MB | 6.76 MB | 0% |
| `paneset-watchdog.exe` | 5.71 MB | 5.76 MB | 0% |
| **Combined (raw on this host)** | **20.48 MB** | **27.16 MB** | **0%** |

- **Verdict**: Raw combined PrivWS on this host (`20.48 MB` startup, `27.16 MB` post-50-cycles) exceeds the `< 20 MB` target; idle CPU is `0%` across all 3 processes.
- **A/B driver measurement (same host)**: Switching Direct3D11 device preference from `D3D_DRIVER_TYPE_HARDWARE` to `D3D_DRIVER_TYPE_WARP` dropped `paneset-app.exe` idle PrivWS from `15.13 MB` to `8.16 MB` at startup and from `24.79 MB` to `14.64 MB` post-HUD because `nvwgf2umx.dll` (83.07 MB) and `nvgpucomp64.dll` (55.60 MB) no longer load into `paneset-app.exe`, while D2D frame time stayed at `2.56 ms` median and DWM thumbnails still composite on the GPU.
- **Measured host limiter**: Module inspection of minimal `paneset-watchdog.exe` (819 KB binary, blocked on one `WaitForSingleObject`) shows this workstation injects 9 endpoint DLP DLLs (`winahdcore64.dll`, `LdWaterMarkHook64.dll`, `LdHook64.dll`, `dtframe64.dll`, `winncap364.dll`, `LdPrintMonitor64.dll`, `TMailHook64.dll`, `dtsframe64.dll`, `winahframe64.dll`) into every user process, adding ~4.8 MB PrivWS per process (~14.4 MB across 3 processes). On a clean Windows host without those injected DLLs, the estimated combined footprint is ~6.1 MB startup and ~12.8 MB post-HUD (inferred), compared with `34.52 MB` PrivWS (`140 MB` WS) for legacy C# WPF `PaneSet` on this same host.

### 3. Handle leak test (50 open/close cycles of Surface 1)

Measured via `GetGuiResources(GR_GDIOBJECTS, GR_USEROBJECTS)` and `GetProcessHandleCount` on `paneset-app.exe`:

| Cycle | GDI handles | USER handles | OS handles |
| --- | --- | --- | --- |
| Cycle 1 | 10 | 21 | 598 |
| Cycle 10 | 10 | 20 | 604 |
| Cycle 25 | 10 | 20 | 604 |
| Cycle 50 | 10 | 20 | 604 |

- **Verdict**: After initial one-time pool warm-up (`598` -> `604` OS handles between cycle 1 and cycle 10), GDI (`10`), USER (`20`), and OS (`604`) handle counts stayed strictly flat through cycle 50.

## Functional verification on Windows 10 19045

| Check | Method | Result |
| --- | --- | --- |
| Daemon supervision and zero console | Launch release `paneset-app.exe` -> auto-spawns `panesetd.exe` + `paneset-watchdog.exe` (`CREATE_NO_WINDOW`) -> quit via host message | Pass; 0 leftover Rust `paneset*` processes |
| External daemon disconnect | Start standalone `panesetd.exe` -> launch `paneset-app.exe` -> quit `paneset-app.exe` | Pass; external `panesetd.exe` stays running |
| Single-instance mutex | Launch second `paneset-app.exe` while first runs | Pass; second instance exits 0 and summons HUD on first instance |
| Surface 1 end-to-end arrange | Two temporary Notepad windows `(127,140) 686x513` and `(327,260) 706x533` -> search `notepad` -> `ArrowRight` + `Space` + `Alt+1` + `Enter` | Pass; DWM extended bounds `(0,40) 1274x1400` and `(1286,40) 1274x1400`, exact 12px seam |
| Cross-display placement | Click Display 2 tile in Surface 1 proportional mini-map + `Enter` | Pass; both windows moved to `(2560,40) 1274x1400` and `(3846,40) 1274x1400` |
| Non-focus-stealing hotkeys and multi-step undo | Trigger `WM_HOTKEY` for `ArrangeMru2` and two `Undo` steps while Notepad is foreground | Pass; foreground HWND preserved; Undo #1 returned Display 1 columns, Undo #2 restored `(127,140) 686x513` and `(327,260) 706x533` |
| Hotkey conflict handling | Run alongside existing C# `PaneSet` holding `Ctrl+Alt+Space` and `Ctrl+Alt+Z` | Pass; `paneset-app.exe` registers remaining 2 hotkeys and displays the 2 conflicts in Surface 4A popover without crashing |
| `TaskbarCreated` recovery | Send `RegisterWindowMessageW("TaskbarCreated")` (`49404`) to `PaneSetAppHostWindow` | Pass; tray re-registration runs cleanly |
| IME composition safety | Send `WM_IME_STARTCOMPOSITION` -> `VK_RETURN` and `VK_ESCAPE` -> `WM_IME_ENDCOMPOSITION` | Partial; synthetic `WM_IME_*` message blocking passes, interactive Microsoft Pinyin popup tracking needs manual spot-check |
| UIPI elevated window badge | Unit-tested `Surface1State` warning notice and non-selection + `OpenProcessToken` / `TokenElevation` probe | Partial; unit tests pass, live elevated `taskmgr.exe` check not run in this non-interactive session |
| Live DWM thumbnails and visual check | Capture screenshots of Surface 1 and Surface 4A on Win10 19045 | Pass; 6/6 live DWM thumbnails render inside clipped card slots with crisp text and 1px borders |
| Post-interrogate hardening (5 findings) | Re-run release `paneset-app.exe` against second-instance launch, `WM_CLOSE` on HUD and popover, `WM_IME_COMPOSITION` with empty `GCS_COMPSTR`, inline Undo candidate refresh, and mid-session `panesetd` crash respawn | Pass; second launch kept HUD visible (`before=True`, `after=True`), `WM_CLOSE` hid both windows with `IsWindow=True` and clean reopen, empty `GCS_COMPSTR` let `Esc` dismiss, inline Undo refreshed Display 1 `TargetScreen` arrange `(0, 1286)`, killing `panesetd` (147972) respawned `panesetd` (184792) with `hud_vis=True` and 0 leftover processes on quit |

## Premise-Collapse Gate assessment

Pure Rust Direct2D, DirectWrite, and DirectComposition met the rendering simplicity (`layout_box.rs` is 210 non-test lines / 299 total including unit tests, zero retained DOM framework), warm summon median (`13.32 ms`, `2.56 ms` D2D render), zero-copy `DwmRegisterThumbnail`, and steady-state zero-leak goals.

- **Recommendation for Milestone B**: Keep Surface 2B (Shift+Drag blueprint) and all overlays in pure Direct2D. Evaluate isolating Surface 4B (two-column Settings) only if form-control complexity grows beyond simple tab lists and keycap buttons.

## Remaining host coverage boundaries

- **Windows 11 `DWMWA_SYSTEMBACKDROP_TYPE`**: Verified by build-gating unit tests (`backdrop_for_os_build(22621, false) == Win11MicaAlt`), not executed live because this host is Windows 10 19045.
- **Mixed-DPI Per-Monitor V2**: Verified by `DpiScale` unit tests (96 DPI and 144 DPI), not executed live because both monitors on this host run at 100% scale.
- **Interactive Microsoft Pinyin candidate window position**: Verified IMM32 message state transitions (`WM_IME_STARTCOMPOSITION` blocking `Enter`/`Esc`) and `ImmSetCompositionWindow` call path; manual Pinyin candidate popup tracking should be spot-checked interactively on a desktop session.
- **Live elevated UIPI window**: Verified `OpenProcessToken` / `TokenElevation` detection path and `Surface1State` UIPI warning badge/block via unit tests; manual verification with an elevated `taskmgr.exe` window was not run in this non-interactive session.
