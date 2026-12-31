# Tokens

Every token is a CSS custom property defined by `tokens.css`.

## Colors

Themes: `light` (浅色), `dark` (深色).

| Token | 浅色 | 深色 | Usage |
|---|---|---|---|
| `--paper-0` | `#ffffff` | `#ffffff` | 纯白与深底反白图形 |
| `--paper-1` | `#fafbf8` | `#fafbf8` | 参考图中心的暖白底 |
| `--paper-2` | `#f1f2ee` | `#f1f2ee` | 浅色窗口底 |
| `--paper-3` | `#e6e8e3` | `#e6e8e3` | 邻接分区 |
| `--paper-4` | `#d8dbd6` | `#d8dbd6` | 弱分隔 |
| `--ink-1` | `#14191b` | `#14191b` | 深墨 |
| `--ink-2` | `#202629` | `#202629` | 深色高层 |
| `--ink-3` | `#2c3336` | `#2c3336` | 深色嵌套 |
| `--ink-4` | `#394044` | `#394044` | 深色选项 |
| `--slate-1` | `#50595d` | `#50595d` | 浅底次文字 |
| `--slate-2` | `#60686a` | `#60686a` | 浅底注释 |
| `--slate-3` | `#aab5ba` | `#aab5ba` | 暗底注释 |
| `--slate-4` | `#c2cacd` | `#c2cacd` | 暗底次文字 |
| `--blue-1` | `#204f82` | `#204f82` | 标志与动作 |
| `--blue-2` | `#accff4` | `#accff4` | 反白与深色动作 |
| `--blue-3` | `#e1ecf7` | `#e1ecf7` | 浅底选中 |
| `--blue-4` | `#233d58` | `#233d58` | 深底选中 |
| `--night-1` | `#101416` | `#101416` | 深色窗口底 |
| `--screen-0` | `#000000` | `#000000` | 演示清屏 |
| `--canvas` | `{paper-2}` | `{night-1}` | 主窗口外底 |
| `--workspace` | `{paper-3}` | `{ink-2}` | 工作区与画布 |
| `--surface` | `{paper-1}` | `{ink-3}` | 同一内容连续底面 |
| `--surface-raised` | `{paper-0}` | `{ink-4}` | 浮层与独立操作 |
| `--surface-subtle` | `{paper-2}` | `{ink-2}` | 当前分区内的非交互衬底 |
| `--settings-canvas` | `{surface-subtle}` | `{surface-subtle}` | 设置窗口的连续底色。默认不叠加桌面，按用户指定的透明度调整。 |
| `--surface-hover` | `#e9ece8` | `#363f42` | 可操作项悬停 |
| `--surface-press` | `#dde1dd` | `#454e51` | 按下即时响应 |
| `--fg` | `{ink-1}` | `{paper-1}` | 主要文字和图标 |
| `--fg-soft` | `{slate-1}` | `{slate-4}` | 次要文字 |
| `--fg-note` | `{slate-2}` | `{slate-3}` | 说明和时间 |
| `--fg-inactive` | `#727a7a` | `#9ca5a9` | 不可用输入的辅助标签 |
| `--rule` | `#d3d8d5` | `#444e51` | 装饰性分隔 |
| `--edge` | `#727c80` | `#94a2a8` | 表单轮廓 |
| `--brand` | `{blue-1}` | `{blue-2}` | 品牌色 |
| `--focus` | `#185da0` | `#9ec9fe` | 输入焦点 |
| `--accent` | `{blue-1}` | `{blue-2}` | 主要交互与键盘焦点 |
| `--accent-fg` | `{paper-0}` | `{night-1}` | 强调色上的文字 |
| `--selected` | `{blue-3}` | `{blue-4}` | 已选择的背景 |
| `--selected-fg` | `#143d69` | `#deedff` | 选中前景 |
| `--action` | `{ink-1}` | `{paper-1}` | 确认与主要动作 |
| `--on-action` | `{paper-1}` | `{ink-1}` | 确认按钮文字 |
| `--target` | `#f8fcff` | `#1d344c` | 放入目标 |
| `--ok` | `#246143` | `#9dd6b6` | 已授权状态 |
| `--ok-soft` | `#e1f1e5` | `#1e3a2d` | 已授权状态底 |
| `--warning` | `#79430a` | `#f4c38a` | 等待和只读 |
| `--warning-soft` | `#faefd9` | `#422f19` | 待处理底色 |
| `--alert` | `#9b2f28` | `#ffada1` | 风险与停止操作 |
| `--alert-soft` | `#f8e8e4` | `#4d2624` | 受阻状态背景 |
| `--glass` | `#f9faf7f2` | `#202629f5` | 只在外部标题条使用 |
| `--shade` | `#14191b26` | `#00000050` | 浮层遮罩 |
| `--blackout` | `{screen-0}` | `{screen-0}` | 暂停与换源时的独立输出 |
| `--preview-title` | `{ink-1}` | `{ink-1}` | 固定的模拟窗口字色 |
| `--preview-ui` | `{paper-1}` | `{paper-1}` | 固定的模拟文档底色 |
| `--preview-line` | `#d1d9d8` | `#d1d9d8` | 窗口内容细线 |
| `--preview-blue` | `#376fa3` | `#376fa3` | 模拟表格曲线 |
| `--preview-green` | `#2c7056` | `#2c7056` | 模拟表格当前项 |
| `--preview-clay` | `#a85d3a` | `#a85d3a` | 模拟报价批注 |
| `--preview-sand` | `#eae3d7` | `#eae3d7` | 模拟文档浅底 |
| `--preview-cloud` | `#c5d7e6` | `#c5d7e6` | 嵌入图表与缩略图 |
| `--panel-fill` | `{surface}` | `{surface}` | 窗口段的实色底 |
| `--joint-fill` | `{panel-fill}` | `{panel-fill}` | 两段间的连接与两段严格同色 |
| `--panel-ink` | `{fg}` | `{fg}` | 共同内容文字色 |
| `--hint-bg` | `{surface-raised}` | `{surface-raised}` | 窗口左上角快捷键 |
| `--hint-fg` | `{fg}` | `{fg}` | 快捷键文字 |
| `--index-bg` | `{accent}` | `{accent}` | 右上角顺序标记 |
| `--index-fg` | `{accent-fg}` | `{accent-fg}` | 排布序号 |
| `--tile-ring` | `{accent}` | `{accent}` | 已选轮廓 |
| `--aim-bg` | `{selected}` | `{selected}` | 悬停投放 |
| `--aim-fg` | `{selected-fg}` | `{selected-fg}` | 投放说明 |
| `--handle-fg` | `{fg-soft}` | `{fg-soft}` | 中缝拖柄 |
| `--stage-live` | `{ok}` | `{ok}` | 输出已授权 |
| `--stage-idle` | `{warning}` | `{warning}` | 授权暂停 |
| `--stage-stop` | `{alert}` | `{alert}` | 停止输出 |
| `--phone-active` | `{action}` | `{action}` | 移动端主要操作 |
| `--phone-idle` | `{fg-note}` | `{fg-note}` | 固定参考的时间戳 |

## Text styles

| Class | Family | Size / line height | Weight | Usage |
|---|---|---|---|---|
| `.display` | var(--font-ui) | 44px / 50px | 570 | 品牌与样张标题，不进入高频工具条 |
| `.headline` | var(--font-ui) | 28px / 36px | 580 | 每个场景的主要操作 |
| `.heading` | var(--font-ui) | 21px / 28px | 590 | 在一段内容内只强调一处 |
| `.subhead` | var(--font-ui) | 16px / 24px | 570 | 设置分组和结果 |
| `.body` | var(--font-ui) | 14px / 21px | 420 | 窗口正文和文件名称 |
| `.bodyMedium` | var(--font-ui) | 14px / 21px | 560 | 按钮和重要控件 |
| `.detail` | var(--font-ui) | 13px / 20px | 415 | 解释操作后果 |
| `.label` | var(--font-ui) | 13px / 18px | 540 | 导航与轻量操作 |
| `.caption` | var(--font-ui) | 12px / 17px | 460 | 补充状态和图例 |
| `.hint` | var(--font-ui) | 12px / 16px | 620 | 键位与次序各自占位 |
| `.amount` | var(--font-ui) | 24px / 30px | 565 | 远程核对的具体值 |
| `.touch` | var(--font-ui) | 16px / 24px | 450 | 手机正文 |
| `.token` | var(--font-code) | 12px / 18px | 400 | 变量名、颜色及技术数值 |

## Font families

- `--font-ui`: Inter, "PaneSet Han", "Segoe UI Variable", "Segoe UI", "PingFang SC", "Microsoft YaHei UI", sans-serif
- `--font-code`: "Cascadia Mono", Consolas, "SFMono-Regular", Menlo, monospace

## Font files

| Family | File | Weight | Style |
|---|---|---|---|
| Inter | `fonts/Inter.ttf` | 100 900 | normal |
| PaneSet Han | `fonts/PaneSetHan.woff2` | 100 900 | normal |

## Shadows

| Token | 浅色 | 深色 | Usage |
|---|---|---|---|
| `--shadow-none` | none | none | 共面内容不投影 |
| `--shadow-window` | 0 12px 52px #16273518 | 0 16px 64px #00000040 | 模拟窗口外框 |
| `--shadow-float` | 0 4px 18px #16273522 | 0 4px 20px #0000004d | 浮动工具条或提示框 |
| `--shadow-key` | 0 1px 2px #1627351c | 0 1px 2px #00000040 | 快捷键与图像分离 |

## Spacing

| Token | Value | Usage |
|---|---|---|
| `--space-0` | `0` | 紧贴 |
| `--space-1` | `1px` | 像素校正 |
| `--space-2` | `2px` | 细节间距 |
| `--space-3` | `3px` | 细图标间隔 |
| `--space-4` | `4px` | 键位之间 |
| `--space-6` | `6px` | 图文之间 |
| `--space-8` | `8px` | 操作之间 |
| `--space-10` | `10px` | 列表之间 |
| `--space-12` | `12px` | 紧凑内边距 |
| `--space-14` | `14px` | 选项组 |
| `--space-16` | `16px` | 普通内边距 |
| `--space-18` | `18px` | 密集窗口内容 |
| `--space-20` | `20px` | 预览内边距 |
| `--space-22` | `22px` | 宽松窗口内容 |
| `--space-24` | `24px` | 外侧边距 |
| `--space-28` | `28px` | 分组留白 |
| `--space-32` | `32px` | 宽松分组 |
| `--space-36` | `36px` | 工具条起点 |
| `--space-40` | `40px` | 段内停顿 |
| `--space-44` | `44px` | 触控尺寸 |
| `--space-48` | `48px` | 横向留白 |
| `--space-56` | `56px` | 状态区 |
| `--space-64` | `64px` | 独立区域 |
| `--space-72` | `72px` | 场景边距 |
| `--space-80` | `80px` | 段内展开 |
| `--space-96` | `96px` | 窗口上界 |
| `--space-112` | `112px` | 主窗留白 |
| `--space-128` | `128px` | 演示分区 |
| `--space-144` | `144px` | 紧凑预览 |
| `--space-160` | `160px` | 宽松预览 |
| `--space-192` | `192px` | 大图预览 |
| `--space-240` | `240px` | 主画面 |

## Radius

| Token | Value | Usage |
|---|---|---|
| `--radius-none` | `0` | 满屏输出 |
| `--radius-symbol` | `2px` | 小尺寸窗口图形和键盘图形 |
| `--radius-key` | `5px` | 键帽 |
| `--radius-control` | `8px` | 按钮与输入 |
| `--radius-tile` | `10px` | 窗口缩略图 |
| `--radius-tray` | `12px` | 紧凑面板 |
| `--radius-panel` | `16px` | 普通面板 |
| `--radius-wide` | `20px` | 宽松场景 |
| `--radius-shell` | `24px` | 展示区 |
| `--radius-device` | `36px` | 手机外壳 |
| `--radius-round` | `999px` | 状态圆点与拖柄 |

## Shape

| Token | Value | Usage |
|---|---|---|
| `--joint-tight` | `6px` | 紧凑工具与从属信息的开口高度 |
| `--joint-child` | `8px` | 从属内容共用面，外缘短开口 |
| `--joint-pair` | `22px` | 已联动窗口之间的开口高度 |
| `--joint-row` | `14px` | 横排两窗开口宽度 |
| `--joint-root` | `9%` | 开口圆头起点距边缘的比例 |
| `--joint-min` | `12px` | 窄面板开口起点下限 |
| `--joint-max` | `34px` | 大面板开口起点上限 |
| `--joint-break` | `0.78` | 拉开行程的断开阈值 |
| `--joint-power` | `2.65` | 两段拉开时内凹深度的幂指数 |
| `--joint-arc` | `0.552285` | 四分之一椭圆的三次贝塞尔系数 |
| `--joint-overlap` | `1.5px` | 填补亚像素接缝 |
| `--joint-travel` | `52px` | 联动段可拉开行程 |
| `--joint-detached` | `18px` | 独立内容间距 |
| `--joint-narrow` | `12px` | 窄屏联动开口 |
| `--pad-ratio` | `6%` | 预览面板内部的左右边距 |
| `--round-ratio` | `4.5%` | 预览外角相对宽度 |
| `--focus-width` | `2px` | 焦点外轮廓 |
| `--focus-offset` | `3px` | 轮廓与控件的间隔 |
| `--stroke` | `1px` | 外沿像素 |
| `--icon-stroke` | `1.65` | 24 单位图标线宽 |

## Size

| Token | Value | Usage |
|---|---|---|
| `--icon-sm` | `14px` | 次图标 |
| `--icon-md` | `18px` | 默认图标 |
| `--icon-lg` | `22px` | 触控图标 |
| `--key-height` | `22px` | 键位 |
| `--seq-diameter` | `22px` | 序号 |
| `--hit-tight` | `28px` | 仅用于高密度鼠标动作 |
| `--hit-standard` | `36px` | 标准按钮 |
| `--hit-touch` | `48px` | 手机触控 |
| `--text-field` | `40px` | 输入框 |
| `--preview-width` | `360px` | 标准关联预览宽度 |
| `--preview-compact` | `304px` | 窄屏预览宽度 |
| `--window-min` | `176px` | 缩略图最小参考宽度 |
| `--bar-height` | `48px` | 浮动条 |
| `--group-handle` | `32px` | 中缝握柄 |
| `--source-min` | `156px` | 演示来源 |
| `--inset-safe` | `16px` | 手机边缘安全区下限 |
| `--tray-width` | `284px` | 托盘宽度 |
| `--shell-max` | `1344px` | 工作区最大宽度 |
| `--tab-height` | `32px` | 模式切换 |
| `--panel-height-a` | `218px` | 展开预览的首段下限 |
| `--panel-height-b` | `180px` | 展开预览的次段下限 |
| `--panel-height-c` | `184px` | 展开预览末段下限 |

## Motion

| Token | Value | Usage |
|---|---|---|
| `--time-now` | `0ms` | 按键、顺序、撤销命令与权限清黑 |
| `--time-fast` | `110ms` | 悬停与按下反馈 |
| `--time-shift` | `165ms` | 移动与重排 |
| `--time-link` | `220ms` | 连接和松开，支持中断 |
| `--time-slow` | `640ms` | 仅供形态页慢放 |
| `--ease-out` | `cubic-bezier(0.2,0.7,0.2,1)` | 短距离移位 |
| `--ease-link` | `cubic-bezier(0.28,0,0.22,1)` | 联动收束 |
| `--ease-force` | `linear` | 指针位移直接映射 |

## Opacity

| Token | Value | Usage |
|---|---|---|
| `--dim` | `0.6` | 非活动示意 |
| `--show` | `1` | 正常 |
| `--hide` | `0` | 完全透明 |
| `--hover` | `0.78` | 非文本装饰 |
