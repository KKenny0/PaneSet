# Rust 双端引擎（Phase 1）规格

- **Status**: ready-for-agent
- **Progress**: done（Phase 1 已通过双端 CI 与 Windows/macOS 实机验收，详见 [windows-host-verification.md](windows-host-verification.md)）
- **Branch**: `feat/rust-dual-platform`
- **ADR**: [ADR-0001](../../docs/adr/0001-rust-dual-platform-stage-workbench.md)

## 目标与范围

在独立分支落地 PaneSet v2 Phase 1：跨平台（macOS + Windows）Rust 核心守护进程与 CLI，完整保留 v0.3 桌面整理能力，并补齐 MRU 零选窗直达、多级持久化 `SnapshotStack`、事件驱动热索引（零轮询）与崩溃看门狗。

不修改 `src/PaneSet/`、`tests/PaneSet.Checks/` 及其他 `.scratch/` 目录。

## Workspace 结构

- `crates/paneset-protocol`：纯序列化协议与 DTO（`Rect`、`DisplayArea`、`WindowIdentity`、`WindowInfo`、`ArrangementKind`、`ZoneTemplate`、`SnapshotEntry`、`WatchdogState`、JSON-RPC 2.0 `Request`/`Response`）。
- `crates/paneset-core`：无 `unsafe`、无 OS 依赖核心逻辑（`layout`、`drag`、`selection`、`index` + MRU、`snapshots` 原子持久化、`engine` 计划与提交）。
- `crates/paneset-platform`：`PlatformDriver` trait、`MockPlatformDriver`、macOS 驱动（`AXUIElement` + `CGWindowList` + `AXObserver` + 底角停泊）与 Windows 驱动（`WinEventHook` + PID 缓存 + `DeferWindowPos` + `GetDpiForMonitor` + `WCA_CLOAK` 探针与回退）。
- `crates/paneset-daemon`（`panesetd`）：Unix Domain Socket / Named Pipe 服务端 + 事件流索引 + 看门狗联动。
- `crates/paneset-cli`（`paneset`）：`ping`、`status`、`displays`、`windows`、`arrange`、`mru`、`screen`、`place`、`undo`、`snapshots`、`shutdown`。
- `crates/paneset-watchdog`：监测主进程退出，非正常退出时自动还原全部隐藏窗口。

## 验收标准

1. `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`、`cargo build --workspace --release` 全部通过。
2. 单元测试覆盖：布局边界（奇数像素、负坐标、溢出拒绝、`< 240×160` 拒绝）、拖动状态机、总览选窗、MRU 焦点栈与代际防复用、多级持久化快照与损坏降级、引擎部分失败与撤销。
3. 集成测试覆盖：Mock 守护进程 + 真实 CLI 端到端 IPC 闭环、重启后快照栈恢复、看门狗模拟主进程崩溃恢复。
4. macOS 本机只读冒烟测试：`panesetd` 启动、枚举真实显示器、`paneset status/displays/windows/shutdown` 正常退出且清理 socket。
5. GitHub Actions `.github/workflows/rust-ci.yml` 配置 `macos-latest` 与 `windows-latest` 双端矩阵。
