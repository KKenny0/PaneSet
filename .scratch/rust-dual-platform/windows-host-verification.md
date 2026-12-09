# PR#1 Windows 实机验证记录

- **日期**: 2026-12-08（周二）
- **PR**: [#1 feat(rust): Phase 1 dual-platform workspace, CI, and crash-safe watchdog](https://github.com/KKenny0/PaneSet/pull/1)
- **分支**: `feat/rust-dual-platform` @ `348d37e`（本地与 `origin` 一致）
- **复测**: 2026-12-09 @ `16e4050`（+`design(ui)` commit），见文末「复测记录」
- **机器**: Windows 10 19045 · x64 · 双屏 2560×1440（AOC ×2）· 均 100% 缩放 · 任务栏置顶 40px
- **工具链**: rustc 1.100.1 / cargo 1.100.1 · stable-x86_64-pc-windows-msvc · VS 2022 Build Tools 17.14 + Windows SDK 10.0.22621.0（本次为验证新装）

## 结论

**7 项全部通过**，其中 2 项存在环境或代码路径导致的覆盖边界，已明确标注。CI 的 `windows-latest` 与 `macos-latest` 4 个 job 均为 SUCCESS（run 48008131847 / 48008073958）。

| # | 清单项 | 结果 | 边界 |
|---|---|---|---|
| 1 | CI green + 本机四条 cargo 命令 | ✅ | — |
| 2 | DPI & 虚拟桌面隔离 | ✅ | 混合 DPI 未覆盖（双屏同为 100%）；`IVirtualDesktopManager` 本机未注册，验证了降级路径 |
| 3 | 原子排布 & DWM 边框补偿 | ✅ | "一帧"不可外部观测，以代码路径 + 事务结果为证 |
| 4 | 跨屏最大化 & undo | ✅ | — |
| 5 | UIPI 提权窗口守卫 | ✅ | — |
| 6 | 重启安全的多步 undo | ✅ | — |
| 7 | Crash-safe watchdog | ✅ | "恢复隐藏窗口"分支为死路径（Phase 1 无 CLI 入口），验证了"无需恢复时干净退出" |

## 逐项证据

### 1. 构建命令块（本机 Windows）

```
cargo fmt --all -- --check                                  exit 0
cargo clippy --workspace --all-targets -- -D warnings       exit 0  (21s, 0 warning)
cargo test --workspace                                      exit 0  (31 passed / 0 failed)
cargo build --workspace --release                           exit 0  (18s)
```

产物：`panesetd.exe` 2000 KB · `paneset.exe` 1068 KB · `paneset-watchdog.exe` 818 KB。

**31 vs PR 正文 36 的差异说明**：PR 的 36 是 mac 视角。`crates/paneset-cli/tests/cli_e2e.rs` 整个文件是 `#[cfg(unix)]`（用 `UnixListener` 模拟 daemon），Windows 上 0 个测试属正常。CI `windows-latest` job 单独取数也是 14+7+1+3+3+1+2 = 31，与本机完全一致。

环境障碍：本机 schannel 吊销服务器不可达（`CRYPT_E_REVOCATION_OFFLINE`），crates.io 拉取失败。已在 `~/.cargo/config.toml` 设 `[http] check-revoke = false` 规避。

### 2. DPI & 虚拟桌面隔离

`paneset displays` 与系统侧交叉对照（`Screen.AllScreens` + `GetDeviceCaps(LOGPIXELSX)`）：

| 屏 | paneset work_area | 系统 WorkingArea | scale |
|---|---|---|---|
| DISPLAY1（主） | 2560×1400 @ (0,40) | 2560×1400 @ (0,40) | 1.00 / 96dpi |
| DISPLAY2 | 2560×1400 @ (2560,40) | 2560×1400 @ (2560,40) | 1.00 / 96dpi |

任务栏置顶 40px 被正确扣除。

`paneset windows` 返回 7 个窗口，与独立 `EnumWindows`（17 个候选）对照，排除项逐个核对：
- Alma 窗口：`IsIconic=TRUE` 且位于 `(-32000,-32000)` → 最小化排除规则生效 ✓
- `Microsoft Text Input Application`：`DWMWA_CLOAKED=2` → WCA_CLOAK 探测生效 ✓
- 其余为 0×0/1×1/2×2 工具窗、覆盖层、Program Manager → `WS_THICKFRAME`/`WS_EX_TOOLWINDOW`/owner 启发式过滤 ✓

**覆盖边界**：
- 双屏均为 100% 缩放，**Per-Monitor V2 混合 DPI 场景本机无法实测**。
- `IVirtualDesktopManager` 的 CLSID 在本机 `CoCreateInstance` 返回 `0x80040154 (REGDB_E_CLASSNOTREG)`，注册表无 `VirtualDesktops` 键。代码路径（`window_ops.rs:121` `VirtualDesktopGuard::try_new()` → `None`）验证了 **COM 不可用时不误排任何窗口**，`if let Some(vdm)` 块整体跳过。真正的跨桌面排除分支未实测。

### 3. 原子排布 & DWM 边框补偿

`paneset arrange --windows <A> --windows <B> --display 65697 --layout columns`，以 `DWMWA_EXTENDED_FRAME_BOUNDS` 量可见边界：

```
A: win=(-7,40) 1288×1407  |  ext=(0,40) 1274×1400
B: win=(1279,40) 1288×1407 |  ext=(1286,40) 1274×1400
seam: A.right=1274  B.left=1286  gap=12 (default gutter)
vertical: top=40 / bottom=1440 两侧一致
1274×2 + 12 = 2560  → 铺满 work area
```

DWM 补偿正确：`GetWindowRect` 含 7px 不可见阴影，paneset 以扩展边界对齐，可见区贴屏边、无重叠。`window_ops.rs:171-201` 走 `BeginDeferWindowPos` → `DeferWindowPos` → `EndDeferWindowPos`，单事务提交。

### 4. 跨屏最大化 & undo

```
maximize A             → showCmd=3 rcNormal=(177,139) 1178×1168  ext=(0,40) 2560×1400
arrange A+B → display2 → A: showCmd=1 rcNormal=(2553,0) 1288×1407  ext=(2560,40) 1274×1400
undo                   → A: showCmd=3 rcNormal=(177,139) 1178×1168  ext=(0,40) 2560×1400
```

`showCmd` 与 `rcNormalPosition` 均精确还原，跨屏后最大化状态恢复正确。

### 5. UIPI 提权窗口守卫

以 `RunAs` 启动 taskmgr（高完整性），普通权限 daemon 执行 `arrange --windows <taskmgr> --windows <A>`：

```
已排布 1/2 扇窗口，部分窗口受限已跳过。
  ✗ [18882748] 任务管理器 — 该窗口以管理员权限运行，PaneSet 无法移动它，已跳过。
  ✓ [2697042] a.txt - 记事本 — 已排布
exit: 0
```

taskmgr 几何未变（ext=(672,189) 1145×1130），未崩溃，未静默失败。

### 6. 重启安全的多步 undo

```
arrange #1: A+B → display1 columns
arrange #2: B+C → display2 main-side       snapshots: #5, #6 → snapshots.json 3013 B
paneset shutdown                            → daemon/watchdog 退出，watchdog.json 删除，snapshots.json 保留
改 Z 序（C→B→A 依次 TopMost）
重启 panesetd（同 state-dir）               → 新 pid，快照 2 条加载回来
undo --steps 2                              → 恢复 4 扇（B 出现两次，两次排列均涉及）
```

最终 A `showCmd=3 rcNormal=(177,139) 1178×1168`、B/C `(184,179) 1164×1161`，与基线完全一致。Z 序变化不影响 durable 5-tuple 匹配。

### 7. Crash-safe watchdog

`Stop-Process -Name panesetd -Force` 后 500ms 内 `panesetd` 与 `paneset-watchdog` 均消失，无僵尸。`watchdog.json` 被清理，`snapshots.json` 完好。

watchdog 逻辑（`main.rs:45`）：`clean_shutdown || hidden_windows.is_empty()` → 直接退出。本次 `hidden_windows=[]`，走"无需恢复"分支，退出干净。

**覆盖边界**：Phase 1 中 `Daemon.hidden` 无任何写入路径（`hide_windows` 从未被调用，CLI 无 hide 子命令），"恢复隐藏窗口"分支在实机上**不可触发**，仅由 `crates/paneset-watchdog/tests/crash_recovery.rs` 的 mock 测试覆盖。

## 顺带发现

- `paneset mru --count 1` 未在 CLI 层校验，打到 daemon 才返回 `MRU 对照至少需要 2 扇窗口`。可在 clap 层加 `value_parser = clap::value_parser!(u64).range(2..)` 提前拦截。
- MRU 焦点顺序依赖 daemon 的 `WinEventHook`，`SetForegroundWindow` 被 Windows 前台锁拦截时不会进入 `focus_history`，`mru_targets` 会 fallback 到空间顺序。这是预期行为，但用户手动"切换窗口后立即 mru"的体感取决于 hook 是否收到事件。

---

## 复测记录 · 2026-12-09 @ `16e4050`

### 变更范围

`348d37e → 16e4050` 只有一个 commit `design(ui): add PaneSet v2 optical workbench prototype and native spec`，9 个文件全部在 `designs/paneset-v2-ui/`（6851 行），**零 Rust / CI / spec 改动**。

### Rust 侧复测

四条构建命令全 exit 0，**31/31 passed**。cargo 增量判定无需重链接，`target/release/*.exe` 时间戳仍为 12-08 15:41——Rust 产物在两个 commit 间字节级相同。

6 项实机行为全部复现，数据与 12-08 逐项一致：

| # | 项 | 关键数据 |
|---|---|---|
| 1 | DPI & 过滤 | displays 2560×1400 @ (0,40) / (2560,40) scale 1.00；windows 排除最小化 Alma 与 cloaked Text Input |
| 2 | 原子排布 | A (0,40) 1274×1400 · B (1286,40) 1274×1400 · gap 12 · 总和 2560 |
| 3 | 跨屏最大化 undo | showCmd=3 rcNormal=(177,139) 1178×1168 → D2 main-side 1698/850 → undo 后 showCmd=3 + rcNormal 精确还原 |
| 4 | UIPI | `已排布 1/2 扇窗口，部分窗口受限已跳过` · taskmgr 几何不变 · exit 0 |
| 5 | 重启多步 undo | 2 排列 → shutdown（无残留、watchdog.json 清、snapshots.json 3010B）→ 改 Z 序 → 重启快照 2 条 → `undo --steps 2` 恢复 4 扇 |
| 6 | Crash watchdog | 291ms 内 daemon+watchdog 全消 · watchdog.json 清 · snapshots.json 保留 |

### 设计原型实测（`designs/paneset-v2-ui/`）

通过 `python -m http.server 4311 --directory designs` + 浏览器实测，React 18 + Babel standalone（unpkg CDN，本机可达）。

- **渲染**：5 个 Surface + Tweaks 面板全部渲染，控制台零错误。
- **Surface 1 总览 HUD**：7 候选卡片（3 缩略图 + 4 元数据降级带「截敏」标签）、显示器微缩地图、4 布局键、已选队列、底部 SnapshotStack 信任条。
- **Surface 2 活组联控**：Vernier Gutter 拖动联动为真实实现——pointerdown/move/up 驱动 `splitRatio`，左/右窗宽度实时变化且总量守恒（628+628 → 314+942 → 942+314），33%/50%/67% 磁吸刻度生效（实测 50% 吸附显示「50 : 50 居中」）。比例读数 `1268 | 1268 px` 为 `2536 × splitRatio` 的模拟值，非实际窗口测量。
- **Surface 3 演示态**：Stage Check 白名单/隐匿队列分列，企业微信/Slack 标「敏感·建议隐匿」；进入演示态后仅白名单 2 窗在台，顶部琥珀守卫胶囊显示「2 窗上台 · 5 窗隐匿 · 截屏不可见」。
- **Surface 4 托盘**：daemon 遥测、可点击 SnapshotStack 时间线、权限矩阵、`Ctrl+,` 入口。
- **Surface 5 设置**：4 导航项、快捷键录制器为真实实现（点键帽进入录制态 → 模拟 `Ctrl+Shift+M` → 键帽更新）；`Ctrl+Alt+Z` 冲突「一键改为 Ctrl+Shift+Z」按钮生效；`Shift+Drag` 的 FancyZones 共存提示在位。
- **双 OS / 双主题**：macOS↔Win11 切换不只是 CSS 变量——窗口 chrome、任务栏/托盘、平台术语（Corner Park→WCA_CLOAK、sharingType→WDA_EXCLUDEFROMCAPTURE、Keynote→PowerPoint）、DPI 标注全部跟随。Windows 亮色下 Stage Check 出现绯红 UIPI 预警条，与实机第 4 项行为一致。
- **规范 ↔ 原型一致性**：`DESIGN_SPEC.md` 列出的 4 Surface 功能点逐条在原型中可见可交互；Surface 1/2B 的 IPC 映射（`ListDisplays` / `ListWindows` / `Arrange` / `ArrangeMru` / `Undo` / `PlaceWindow`）与 `paneset-protocol` 现有命令对得上。

### 覆盖缺口状态（与 12-08 相同，本机无法补）

- 混合 DPI：两屏仍为 100%/100%。
- 虚拟桌面：`VirtualDesktops` 注册表键 12-09 出现但内容为空（无 `SessionDesktops`），`IVirtualDesktopManager` 仍 `0x80040154`。
- watchdog unhide：Phase 1 无入口。

### 原型层备注（非阻塞）

- `handlePointerDown` 中 `setPointerCapture` 未包 try/catch，合成 pointerId 的事件驱动（自动化测试）会抛 `InvalidPointerId` 中断 handler；真实鼠标输入不受影响。
- Surface 2 的比例徽标在窗口较窄时被活组胶囊遮挡，截图 1220px 宽下 `50 : 50 · …` 读数不可见。
