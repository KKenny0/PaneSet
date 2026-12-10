# ADR-0001：转向 Rust 双端架构（macOS + Windows）与多源对照 / 零泄密演示工作台

- **状态**：已采纳（2026-12-08）
- **影响范围**：根目录 Rust Cargo Workspace（`crates/`）、[GLOSSARY.md](../../GLOSSARY.md)、[PRODUCT.md](../PRODUCT.md)、[POSITIONING-REVIEW.md](../POSITIONING-REVIEW.md)

## 背景

PaneSet v0.3（[src/PaneSet/](../../src/PaneSet/)，C# / .NET 10 / WPF）验证了“跨屏临时选窗 → 平铺到指定屏 → 一键恢复”的交互主张，但在性能、平台覆盖与产品价值上限上暴露出三项结构性限制：

1. **性能债与渲染税**：选窗总览 200ms 全量重枚举、拖动期间 15ms 轮询双重 `OpenProcess`、排布路径串行 `SetWindowPos` + `Thread.Sleep(25)`、UI 线程 1×1 探针窗测 DPI，以及全屏分层 WPF 覆盖层重建，限制了亚帧级手感。
2. **单端绑定**：领域类型直接耦合 Win32（`nint` 句柄、`Native.Placement`），无法覆盖金融、律所、咨询与高管群体高频并存的 macOS + Windows 双端环境。
3. **价值上限**：纯“一次性几何排布”市场锚定在免费工具与 \$10–\$35 买断档位。要支撑长期可持续的高客单产品形态，需要在**完整保留并 100× 提速桌面整理能力**的基础上，向上演进为**活组多源对照（LiveGroup）**与**零泄密演示态（Stage Mode）**。

## 决策

1. **引入根目录 Rust Cargo Workspace（6 个 crate）**：
   - `paneset-protocol`：零 OS 依赖的跨进程 JSON-RPC 2.0 协议与数据 DTO。
   - `paneset-core`：纯状态机（`LayoutEngine`、`DragPlacementStateMachine`、`OverviewSelection`、`WindowIndex` + MRU 焦点栈、持久化多级 `SnapshotStack`、`PaneSetEngine`），禁止任何 `unsafe` 与 OS API 调用。
   - `paneset-platform`：唯一允许调用操作系统接口的隔离边界，内置 macOS 与 Windows 双端驱动及跨平台 `MockPlatformDriver`。
   - `paneset-daemon`（`panesetd`）：零轮询事件驱动守护进程，通过 Unix Domain Socket（macOS）与 Named Pipe（Windows）对外服务，不引入重型异步运行时。
   - `paneset-cli`（`paneset`）：极速命令行客户端，覆盖排布、MRU 零选窗直达、单窗放置、多级撤销与状态查询。
   - `paneset-watchdog`：极简独立看门狗进程，监测主守护进程生命周期，异常崩溃时 100ms 内强制还原全部隐藏/停泊窗口。
2. **明示取代的既有约束**：
   - 本决策正式取代 [PRODUCT.md](../PRODUCT.md) 中“Windows 优先、暂不安排 macOS 实现时间”的早期决定，以及 [GLOSSARY.md](../../GLOSSARY.md) 中“避免工作区/完整恢复”的旧边界和 [POSITIONING-REVIEW.md](../POSITIONING-REVIEW.md) 中延后 C6 平台拆分的安排。
   - 现有 [src/PaneSet/](../../src/PaneSet/) 与 [tests/PaneSet.Checks/](../../tests/PaneSet.Checks/)（C# v0.3.0-preview.3）**原样保留不动**，作为布局算术、五元组窗口身份语义与 Windows 行为对照基线，直到 Rust Windows 端实机追平并完成迁移。
3. **四阶段独立演进**：
   - Phase 1：Rust 双端极速桌面整理核心（完整保留现有整理能力 + MRU 零选窗直达 + 多级持久化撤销栈 + 看门狗 + 双端 CI）。
   - Phase 2：活组（LiveGroup）多源对照（同组同浮、公共中缝联动缩放、白名单跨应用同步滚动）。
   - Phase 3：零泄密演示态（Stage Mode）+ 双端极薄原生 HUD（macOS Swift/AppKit `NSPanel` + Windows Direct2D/DirectComposition）。
   - Phase 4：审阅视图包（Review Bundle）持久化跨拓扑复原与企业合规策略。

## 平台机制取舍与诚实边界

- **Windows 端**：
  - 索引采用 `SetWinEventHook` + PID 进程信息缓存（消除轮询与重复 `OpenProcess`）；DPI 改用 `GetDpiForMonitor` 后台直读；多窗排布优先走单批 `BeginDeferWindowPos` / `DeferWindowPos` / `EndDeferWindowPos`，批量失败时逐窗回退并精确识别 UIPI 提权拒绝（`ERROR_ACCESS_DENIED = 5`）。
  - 隐藏/清场采用动态加载的 `SetWindowCompositionAttribute(WCA_CLOAK)`（零重绘、零动画），启动探针失败时自动降级 `ShowWindow(SW_HIDE / SW_SHOWNOACTIVATE)`；配合独立 `paneset-watchdog` 进程消除崩溃黑洞风险。
  - 保持普通权限 `asInvoker`，不静默提权；演示态进入前显式预警提权窗口边界。
- **macOS 端**：
  - 坚持**免关闭 SIP**，所有托管窗口留在同一原生 Space，避免系统 300ms Space 切换动画。
  - 窗口枚举与操控基于 `CGWindowListCopyWindowInfo`、`AXUIElement`（`_AXUIElementGetWindow` 精确匹配 + 边界回退）与 `AXObserver`；同尺寸移动跳过 `kAXSizeAttribute`（零重排优化），跨屏采用 `position → size → position`。
  - 非活跃窗口隐藏采用 App 隐藏与 AeroSpace 式主屏底角 1px 停泊混合机制，并记录精确 `restore_bounds` 供崩溃与退出还原；启动及状态接口显式回报 `AXIsProcessTrusted` 权限状态。

## 后果

- 正面：核心逻辑双端 100% 共享、零轮询常驻开销、双端从第一天通过 GitHub Actions（`macos-latest` + `windows-latest`）编译与单测门禁。
- 代价：需维护两套 OS 驱动及后续两套极薄原生 HUD；Windows 真机实测（`WCA_CLOAK`、混合 DPI、UIPI）无法在 macOS 开发机上本地执行，必须依托 Windows 实机与 CI 补齐闭环。
