# PaneSet v2 原生界面与交互设计规格（Optical Precision Instrument）

> 对应高保真交互原型：`designs/paneset-v2-ui/index.html`（覆盖全部 4 类原生界面、macOS / Windows 11 双平台材质适配、Obsidian 暗色 / Alabaster 亮色双主题，以及权限降级与 UIPI 诚实边界）。

---

## 1. 审美定位：为什么是「光学板岩 · 精工游标」

PaneSet v0.3 的界面（薄荷绿主色 + 卡通窗口精灵 + 独立表单面板）在验证基础流程时足够友好，但天然带有免费效率小工具的视觉锚点。进入 Phase 2–3 后，PaneSet 面向的是投研、律所、咨询与高管演示场景——用户在合伙人、客户或 LP 面前共享屏幕时，界面本身必须传递出 **平静、克制、外科手术般的确定性**。

因此我们确立三项视觉与交互铁律：

1. **去装饰、重光学（Optical Restraint）**
   - 借鉴精密光学仪器（Leica 取景器分划、Braun 刻度感、Apple Pro Display 材质克制），全产品只保留 **两枚语义色相**，拒绝任何装饰性霓虹渐变、发光卡片或情绪化 emoji：
     - **光学青玉（Optical Jade）**：`#38D39F`（暗）/ `#0D7A67`（亮），承袭 v0.3 松绿基因并去粉化，专用于**选窗编号、空间几何、活组联控**。
     - **播控琥珀（Broadcast Amber）**：`#E8A848`（暗）/ `#B4690E`（亮），专用于**演示态（Stage Mode）与安全边界**，让用户一眼分辨「整理空间」与「客户可见边界」。
     - **克制绯红（Controlled Crimson）**：`#E85D5D`（暗）/ `#C53030`（亮），严格限定于 **Windows UIPI 无法隐匿预警**与**已拦截非白名单弹窗**。
   - **标志升维**：保留用户偏爱的 C1「一主两辅」结构轮廓，去除卡通双眼与微笑，提炼为 **1+2 黄金比例几何印记**（16px 菜单栏单色模板图标清晰锐利，40px 设置页自带光学层级）。

2. **瞬态存在（Ephemeral Instrument）与极速体感**
   - 99% 的工作时间界面完全隐身；唤起即刻到位，确认后立即退场。
   - 遵循高频快捷键零拖泥带水原则：总览 HUD 出现采用 **90–110ms 极速显影**（`scale 0.985 → 1.0` + opacity，绝不从 `scale(0)` 弹跳）；所有按钮在 `pointerdown` / `:active` 即刻响应（`scale 0.975`）；完整支持系统 `prefers-reduced-motion` 与 `prefers-reduced-transparency`。
   - 所有像素尺寸、比例刻度、时间与计数统一采用等宽表格数字（`tabular-nums`），拖动活组中缝时零数字抖动。

3. **退路写在脸上（Visible Trust Chain）**
   - 直接修复 v0.3 评审（`POSITIONING-REVIEW.md`）中最大的信任断点（R1–R7）：持久化多级 `SnapshotStack` 不再藏在收起后的状态栏，而是常驻于 **HUD 底部信任条**、**排布/投放后的非阻塞浮条** 与 **菜单栏/托盘时间线**。单窗拖动投放独立入栈，不再静默覆盖整组排布快照。

---

## 2. 双平台原生尊严（共享语法，原生材质）

两套极薄原生壳均通过本地 JSON-RPC 2.0（Unix Domain Socket / Named Pipe）与零轮询守护进程 `panesetd` 通信，绝不引入 Electron / WebView 内存税。

| 维度 | macOS 原生实现（Swift / AppKit） | Windows 11 原生实现（Rust Direct2D / DirectComposition） |
| --- | --- | --- |
| 窗口载体 | 无边框 `NSPanel`（`.nonactivatingPanel` + `.hudWindow` / `.popover`），不抢占 Space | `WS_EX_LAYERED \| WS_EX_TOOLWINDOW \| WS_EX_NOACTIVATE` + DirectComposition 视觉树 |
| 玻璃材质 | `NSVisualEffectView`（`.hudWindow` / `.popover`，`blendingMode = .behindWindow`） | `DwmSetWindowAttribute(DWMWA_SYSTEMBACKDROP_TYPE)` Mica Alt / Acrylic + 1px 内高光描边 |
| 圆角与字体 | 连续曲率 16px/10px；`SF Pro Display/Text` + `PingFang SC` + `SF Mono` | 锐利 Fluent 10px/7px；`Segoe UI Variable` + `Microsoft YaHei UI` + `Cascadia Mono` |
| 实时窗口预览 | `ScreenCaptureKit`（无录屏权限时自动降级为结构化元数据卡片） | `DwmRegisterThumbnail` 零拷贝合成 |
| 隐匿与隔离 | App 隐藏 + 主屏底角 1px 停泊（免关闭 SIP，单 Space 零动画） | `SetWindowCompositionAttribute(WCA_CLOAK = 17)`，探针失败自动降级 `SW_HIDE` |
| 演示防录屏 | 顶部守卫胶囊设 `NSWindow.sharingType = .none` | 顶部守卫胶囊设 `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` |
| 诚实边界揭示 | 显式回报 `AXIsProcessTrusted` 与屏幕录制权限状态 | 保持 `asInvoker`，排布与演示态前显式标记 `UIPI` 提权窗口，绝不静默失效 |

---

## 3. 四大核心界面与协议映射

### Surface 1 · 瞬态指令与窗口总览 HUD（合并 v0.3 `MainWindow` + `QuickSelectWindow`）
- **形态**：居中浮层（宽 `min(1060px, 94vw)`），浅暗化光学遮罩保留桌面空间锚感。
- **顶栏**：紧凑几何标 + IME 安全搜索框（过滤应用/标题，屏蔽中文输入法合成期回车）+ **MRU 零选窗直达芯片**（`最近 2 窗 ⌘↵` / `最近 3 窗`）+ `全部屏幕 / 仅目标屏` 切换。
- **左侧统一网格**：3 列等大缩略图卡片，顺序编号采用青玉徽章；无录屏权限时自动切换为高质感元数据卡片（应用单字标 + 线框 + 显示器坐标）；底部折叠行诚实披露最小化窗口数量（修复 R6）。
- **右侧空间检视器**：比例化**目标显示器微缩地图**（替代下拉框）+ 4 项图形化布局键（`自动 / 等宽 / 主辅 / 网格`）+ 实时比例蓝图预览 + 有序队列（前移/后移/轮换）+「排布后建为活组」开关 + 主提交按钮。
- **底栏**：常驻 `SnapshotStack` 撤销条，一眼可见步数与上一条快照内容。
- **IPC 映射**：`ListDisplays`、`ListWindows`、`ListSnapshots`、`Arrange`、`ArrangeMru`、`Undo`。

### Surface 2 · 活组空间装饰（LiveGroup Chrome）与拖动投放蓝图（Drag-to-Zone）
- **活组外轮廓**：仅 1.5px 极细光学青玉线框与四角取景器刻度，**零像素侵入文档正文区**。
- **公共中缝游标（Vernier Gutter）**：嵌在既有 12px 窗口间距内部——静止时为 2.5px 隐约玻璃脊线；悬停/拖动展开为 4.5px 高亮游标并实时浮现等宽比例读数（`50 : 50 · 1264 | 1264 px`），带 `33% / 50% / 67%` 柔和磁吸刻度，一拖同步缩放双窗。
- **活组微胶囊**：浮于中缝顶端（高 30px，阅读时自动弱化存在感），提供**同步滚动锁定**（滚动任一合同/代码窗时中缝脉冲反馈并镜像滚动）、**位置互换**、**一键解散并复原**。
- **拖动投放（Shift+Drag）**：全工作区 1px 虚线工程蓝图分区，悬停区呈现磨砂青玉折射 + 像素尺寸读数；顶部 6 项模板微缩停靠条划过即切模板；松手落位后独立写入 `SnapshotStack` 并弹出 5 秒非阻塞可撤销浮条。
- **IPC 映射**：Phase 1 `PlaceWindow`；Phase 2 扩展 `LiveGroupCreate` / `LiveGroupResize` / `LiveGroupSwap` / `LiveGroupDissolve` / `LiveGroupSyncScroll`。

### Surface 3 · 演示态（Stage Mode）登台核验与零泄密守卫
- **登台前气闸核验（Stage Check）**：播控琥珀主调，左右分列「放行上台白名单」与「瞬时隐匿队列」，自动识别企业微信/Slack 等敏感会话并提示隐匿；顶部明确展示 `paneset-watchdog` 就绪状态。
- **UIPI 诚实拦截**：Windows 下检测到管理员权限窗口时，在进入前以绯红/琥珀提示条显式说明系统限制并引导手动移出共享屏。
- **演示态边缘守卫胶囊**：顶部居中 30px 熏黑细胶囊 + 琥珀播控灯（`● 演示态 · 2 窗上台 · 5 窗隐匿 · 截屏不可见`），默认对 Zoom/Teams/录屏隐藏；展开可查看**静默拦截的非白名单弹窗记录**、**临时放行单扇窗口上台**，或一键退出演示态整组复原。
- **IPC 映射**：Phase 3 扩展 `StageAudit`、`StageEnter`、`StageRevealWindow`、`StageExit`。

### Surface 4 · 菜单栏 / 系统托盘浮层与克制偏好设置
- **状态锚点**：macOS 顶部菜单栏 / Windows 右下角托盘点击展开 336px 玻璃浮层，集成守护进程心跳（`0.0 CSW/s · 1.7 MB · Watchdog ✓`）、高频快捷入口、可点击回溯的 `SnapshotStack` 历史队列，以及 2×2 系统能力/权限矩阵。
- **设置入口与双栏偏好设置页**：
  - 三个一致入口：总览 HUD 顶栏右上角齿轮按钮、菜单栏/托盘底部「快捷键与偏好设置…」、以及系统标准快捷键 `⌘,`（macOS）/ `Ctrl+,`（Windows）。
  - 采用左侧 184px 导航栏（`快捷键` / `排布与活组` / `演示态与权限` / `外观与双端`）+ 右侧内容区。
  - 快捷键页按「全局快捷键 / 单窗拖动投放辅助键 / 面板内局部键位（只读参考）」三段分组：支持点击键帽实时录制新组合、逐项启用/禁用开关、一键恢复全部默认，并在 Windows 端对 `Ctrl+Alt+Z`（Adobe Photoshop 多步撤销）与 `Shift+Drag`（PowerToys FancyZones）提供行内冲突与共存提示。

---

## 4. 关键权衡与落地边界

- **性能预算**：原型中的玻璃模糊与微过渡映射到原生层时，macOS 全部交由 WindowServer 合成（零 CPU 绘制），Windows 交由 DirectComposition 合成树（避免 WPF 分层窗口全屏重建）。
- **无障碍与低配降级**：若用户开启减少透明度或高对比度，所有 HUD 自动回退为实心板岩表面（`--hud-bg-solid`）+ 清晰 1px 边框，保证文字对比度 ≥ 7:1。
- **阶段边界**：当前原型中的 LiveGroup 联动缩放、同步滚动与 Stage 弹窗拦截对应 Phase 2–3 守护进程扩展协议；Phase 1 现有 Rust 引擎已完整就绪 Surface 1 与 Surface 2B 所需的全部核心命令。
