# Tokens

Every token is a CSS custom property defined by `tokens.css`.

## Colors

Themes: `light` (浅色 · 暖白), `dark` (深色 · 墨灰).

| Token | 浅色 · 暖白 | 深色 · 墨灰 | Usage |
|---|---|---|---|
| `--paper-base` | `#f5f4f0` | `#1c1b1f` | 窗口底色。保持低饱和，不在正文背后叠加纹理。 |
| `--paper-panel` | `#fdfcf9` | `#252429` | 信息面板与卡片表面。 |
| `--paper-nest` | `#ecebe6` | `#313036` | 输入槽与分段选项的底色。 |
| `--paper-hover` | `#eae9e4` | `#3a393f` | 可操作区域悬停。 |
| `--print-strong` | `#24242a` | `#f4f2ed` | 主要文字与主操作。 |
| `--print-quiet` | `#626269` | `#bbb9bf` | 辅助标签和说明。 |
| `--print-edge` | `#858386` | `#99979e` | 控件边界。 |
| `--print-hair` | `#deddd7` | `#3c3b41` | 面板、行与列的分隔。 |
| `--print-faint` | `#00000010` | `#ffffff0d` | 浮层内部柔和填充。 |
| `--print-inverse` | `#fffefa` | `#1c1b1f` | 主按钮文字。 |
| `--print-fixed` | `#292326` | `#292326` | 彩色编号上的文字。 |
| `--dye-sun` | `#f6df98` | `#e7ce89` | 顺序标注的柔黄。 |
| `--dye-rose` | `#f1bbcb` | `#e4acbe` | 相邻顺序标注的浅粉。 |
| `--signal-focus` | `#485d90` | `#b7c9ff` | 当前键盘焦点。 |
| `--signal-error` | `#9c2535` | `#ff9eac` | 失败、拦截和需要停止的操作。 |
| `--signal-warn` | `#805006` | `#ffd886` | 警告伴随原因和后续操作。 |
| `--signal-ok` | `#1c6455` | `#97d7c6` | 共享目标已指定。 |
| `--wash-error` | `#fde6e7` | `#3c202b` | 失败提示的底面。 |
| `--wash-warn` | `#fbf1d9` | `#3e3322` | 待处理的共享提示。 |
| `--wash-ok` | `#eaf3ef` | `#203630` | 共享状态说明。 |
| `--canvas` | `{paper-base}` | `{paper-base}` | 总览、设置页外壳。 |
| `--surface` | `{paper-panel}` | `{paper-panel}` | 右侧检查区、菜单及卡片。 |
| `--surface-inset` | `{paper-nest}` | `{paper-nest}` | 分组底面。 |
| `--surface-hover` | `{paper-hover}` | `{paper-hover}` | 指针反馈。 |
| `--ink` | `{print-strong}` | `{print-strong}` | 正文，搭配 canvas、surface、surface-inset。 |
| `--ink-muted` | `{print-quiet}` | `{print-quiet}` | 说明，搭配 canvas、surface、surface-inset。 |
| `--border` | `{print-edge}` | `{print-edge}` | 控件边缘，搭配 canvas、surface。 |
| `--line` | `{print-hair}` | `{print-hair}` | 非功能分隔线。 |
| `--focus` | `{signal-focus}` | `{signal-focus}` | 键盘焦点，搭配 canvas、surface、surface-inset。 |
| `--action` | `{print-strong}` | `{print-strong}` | 主操作与选中切换。 |
| `--on-action` | `{print-inverse}` | `{print-inverse}` | 主操作文字。 |
| `--slot-first` | `{dye-sun}` | `{dye-sun}` | 编号与布局位置一一对应。 |
| `--slot-second` | `{dye-rose}` | `{dye-rose}` | 与奇数位置交替，配合顺序号。 |
| `--on-slot-first` | `{print-fixed}` | `{print-fixed}` | 黄色背景上的编号与文字。 |
| `--on-slot-second` | `{print-fixed}` | `{print-fixed}` | 粉色背景上的编号与文字。 |
| `--status-error` | `{signal-error}` | `{signal-error}` | 失败字色，搭配 wash-error。 |
| `--status-warn` | `{signal-warn}` | `{signal-warn}` | 警告字色，搭配 wash-warn。 |
| `--status-ok` | `{signal-ok}` | `{signal-ok}` | 成功字色，搭配 wash-ok。 |
| `--button-main` | `{action}` | `{action}` | 执行排布、确认设置。 |
| `--button-label` | `{on-action}` | `{on-action}` | 主按钮文字。 |
| `--button-soft` | `{surface-inset}` | `{surface-inset}` | 次操作与键盘提示底面。 |
| `--button-hover` | `{surface-hover}` | `{surface-hover}` | 次操作悬停。 |
| `--field-fill` | `{surface}` | `{surface}` | 搜索和快捷键录入。 |
| `--field-edge` | `{border}` | `{border}` | 输入框默认边缘。 |
| `--tile-fill` | `{surface}` | `{surface}` | 窗口条目底面。 |
| `--tile-selected` | `{selection-edge}` | `{selection-edge}` | 选中窗口的连续轮廓。 |
| `--badge-a` | `{slot-first}` | `{slot-first}` | 奇数选窗编号。 |
| `--badge-b` | `{slot-second}` | `{slot-second}` | 偶数选窗编号。 |
| `--badge-ink` | `{print-fixed}` | `{print-fixed}` | 双色编号内文。 |
| `--preview-a` | `{badge-a}` | `{badge-a}` | 仅用于布局示意中的顺序标记。 |
| `--preview-b` | `{badge-b}` | `{badge-b}` | 仅用于布局示意中的顺序标记。 |
| `--switch-track` | `{action}` | `{action}` | 开关开启。 |
| `--switch-knob` | `{on-action}` | `{on-action}` | 开关滑块。 |
| `--toggle-picked` | `{selection-fill}` | `{selection-fill}` | 分段选中项。 |
| `--key-ink` | `{ink-muted}` | `{ink-muted}` | 键位提示。 |
| `--key-fill` | `{surface-inset}` | `{surface-inset}` | 按键底面。 |
| `--rail-fill` | `{surface}` | `{surface}` | 显示器、布局和窗口顺序面板。 |
| `--toast-fill` | `{action}` | `{action}` | 撤销提示。 |
| `--toast-ink` | `{on-action}` | `{on-action}` | 撤销提示前景。 |
| `--stage-warning` | `{status-warn}` | `{status-warn}` | 演示风险。 |
| `--stage-failed` | `{status-error}` | `{status-error}` | 共享受阻。 |
| `--grip-fill` | `{ink}` | `{ink}` | 活组分隔条。 |
| `--grip-hover` | `{selection-ink}` | `{selection-ink}` | 可调节的中缝获得焦点。 |
| `--drag-zone` | `{surface}` | `{surface}` | 其他投放区域。 |
| `--drag-target` | `{selection-fill}` | `{selection-fill}` | 投放区域的预选底色。 |
| `--menu-fill` | `{canvas}` | `{canvas}` | 设置导航和演示工具条的中性底色。 |
| `--card-first` | `{surface}` | `{surface}` | 已选窗口标题栏。沿用中性面板色，编号单独着色。 |
| `--card-second` | `{surface}` | `{surface}` | 已选窗口标题栏。沿用中性面板色，编号单独着色。 |
| `--frame-line` | `{print-edge}` | `{print-edge}` | 独立控件轮廓。 |
| `--tab-fill` | `{selection-fill}` | `{selection-fill}` | 选中的页面或显示器。 |
| `--sea-ink` | `#454e68` | `#c6ccdf` | 参考远景灰蓝，用于选框和选项。 |
| `--sea-wash` | `#e7eaf1` | `#333946` | 当前导航与分区预选。 |
| `--preview-fill` | `#f1f1ef` | `#302f35` | 布局预览面板。 |
| `--tab-ink` | `{selection-ink}` | `{selection-ink}` | 当前设置页、显示器和布局选项。 |
| `--pane-base` | `{preview-fill}` | `{preview-fill}` | 布局示意中承载应用图标与名称的区域。 |
| `--stage-fill` | `{surface}` | `{surface}` | 演示控制栏底色。 |
| `--nav-active` | `{selection-fill}` | `{selection-fill}` | 当前导航背景。 |
| `--control-selected` | `{selection-fill}` | `{selection-fill}` | 可选控件与主题缩略图的选中背景。 |
| `--shell-edge` | `{line}` | `{line}` | 窗口外框和分隔线。 |
| `--selection-fill` | `{sea-wash}` | `{sea-wash}` | 当前选项的底色。 |
| `--selection-ink` | `{sea-ink}` | `{sea-ink}` | 已选项的图标和文字。 |
| `--selection-edge` | `{selection-ink}` | `{selection-ink}` | 当前选项的轮廓。键盘焦点另用焦点色。 |

## Text styles

| Class | Family | Size / line height | Weight | Usage |
|---|---|---|---|---|
| `.heading` | var(--font-sans) | 18px / 26px | 700 | 页面主标题。 |
| `.group` | var(--font-sans) | 14px / 20px | 600 | 分组标题。 |
| `.body` | var(--font-sans) | 14px / 20px | 400 | 说明或输入。 |
| `.label` | var(--font-sans) | 14px / 21px | 600 | 卡片名称与主要操作。 |
| `.control` | var(--font-sans) | 13px / 18px | 600 | 分段按钮、标签和菜单。 |
| `.detail` | var(--font-sans) | 13px / 20px | 400 | 多行说明与风险。 |
| `.caption` | var(--font-sans) | 12px / 18px | 400 | 次要信息。 |
| `.small-label` | var(--font-sans) | 12px / 16px | 600 | 紧凑控件。 |
| `.badge` | var(--font-sans) | 11px / 16px | 700 | 角标与三位数编号。 |
| `.key` | var(--font-mono) | 12px / 18px | 500 | 只显示完整键组。 |
| `.counter` | var(--font-mono) | 13px / 18px | 600 | 计数和百分比。 |
| `.folio` | var(--font-mono) | 11px / 16px | 600 | 图版内的数量和次序。 |
| `.wordmark` | var(--font-serif) | 19px / 24px | 700 | 原生标题栏和托盘里的产品名。其他文字跟随系统。 |
| `.display` | var(--font-serif) | 32px / 42px | 600 | 设计规范的章节标题。 |
| `.number` | var(--font-serif) | 44px / 48px | 400 | 仅用于设计规范中的序号样本。 |
| `.cover` | var(--font-serif) | 84px / 80px | 600 | 组件库封面标题。 |

## Font families

- `--font-sans`: "Segoe UI Variable", "Segoe UI", -apple-system, "Microsoft YaHei UI", "PingFang SC", sans-serif
- `--font-mono`: "Cascadia Mono", "SFMono-Regular", Consolas, "Microsoft YaHei UI", monospace
- `--font-serif`: Georgia, "Songti SC", "Source Han Serif SC", "Noto Serif CJK SC", SimSun, serif

## Shadows

| Token | 浅色 · 暖白 | 深色 · 墨灰 | Usage |
|---|---|---|---|
| `--shadow-shell` | 0 24px 60px #21162029, 0 3px 10px #160e1614 | 0 24px 60px #0000005c, 0 3px 10px #00000040 | 仅用于独立浮窗。 |
| `--shadow-float` | 0 6px 20px #20191c1f | 0 8px 24px #00000055 | 浮动工具条与弹出菜单。 |
| `--shadow-picked` | 0 1px 2px #20191c1a | 0 1px 2px #00000033 | 分段选中指示。 |

## Spacing

| Token | Value | Usage |
|---|---|---|
| `--space-0` | `0px` | 贴合边缘。 |
| `--space-1` | `1px` | 相邻边界。 |
| `--space-2` | `2px` | 焦点偏移与描边。 |
| `--space-3` | `3px` | 分段内边距。 |
| `--space-4` | `4px` | 标题和说明。 |
| `--space-5` | `5px` | 紧凑条目间隔。 |
| `--space-6` | `6px` | 图标和文字。 |
| `--space-7` | `7px` | 模板与布局图标上边距。 |
| `--space-8` | `8px` | 同组控件。 |
| `--space-10` | `10px` | 小控件内边距。 |
| `--space-12` | `12px` | 卡片内边距。 |
| `--space-14` | `14px` | 工具区间隔。 |
| `--space-16` | `16px` | 窗口卡片间隔。 |
| `--space-18` | `18px` | 提示内边距。 |
| `--space-20` | `20px` | 分组间隔。 |
| `--space-22` | `22px` | 面板分组。 |
| `--space-24` | `24px` | 常规面板内边距。 |
| `--space-28` | `28px` | 空状态间距。 |
| `--space-32` | `32px` | 设置内容区。 |
| `--space-36` | `36px` | 大组间距。 |
| `--space-40` | `40px` | 大留白。 |
| `--space-48` | `48px` | 图形与标题。 |
| `--space-56` | `56px` | 卡片说明区。 |
| `--space-64` | `64px` | 宽松布局。 |

## Radius

| Token | Value | Usage |
|---|---|---|
| `--radius-sharp` | `0px` | 信息分区及直线。 |
| `--radius-display` | `3px` | 小尺寸显示器编号。 |
| `--radius-key` | `4px` | 快捷键与小标签。 |
| `--radius-small` | `7px` | 内层图块、紧凑按钮。 |
| `--radius-control` | `8px` | 标准按钮、输入、开关组。 |
| `--radius-tile` | `12px` | 选窗卡片和局部面板。 |
| `--radius-panel` | `12px` | 托盘、弹窗和设置。 |
| `--radius-toast` | `14px` | 撤销提示窗口。 |
| `--radius-shell` | `18px` | 主窗口外沿。 |
| `--radius-pill` | `999px` | 顺序编号、开关和状态点。 |
| `--radius-segment` | `11px` | 纯文字分段控件与设置导航外框圆角。 |
| `--radius-segment-large` | `13px` | 带图标的布局与显示器外框圆角。 |
| `--radius-indicator` | `10px` | C.5带图标选项指示器圆角。 |
| `--radius-field` | `9px` | Windows录入框、修饰键和标题栏按钮圆角。 |
| `--radius-drag-zone` | `14px` | 投放区轮廓圆角。 |
| `--radius-drag-template` | `6px` | 拖动模板圆角。 |
| `--radius-drag-label` | `13px` | 投放说明圆角。 |
| `--radius-drag-dock` | `16px` | 模板工具条与底部提示圆角。 |

## Control spacing

| Token | Value | Usage |
|---|---|---|
| `--segment-inset` | `3px` | 范围、布局、间距与显示器选项的外框内边距。 |
| `--segment-gap` | `2px` | 网页分段选项间距。 |
| `--segment-padding-x` | `10px` | 文字选项水平内边距。 |
| `--segment-padding-y` | `4px` | 文字选项垂直内边距。 |
| `--scope-gap` | `18px` | 范围栏到窗口列表的间隔。 |
| `--layout-icon-gap` | `4px` | 网页布局图标与文字的间隔。 |
| `--layout-padding-x` | `4px` | 网页图文选项水平内边距。 |
| `--layout-padding-y` | `6px` | 网页图文选项垂直内边距。 |
| `--display-label-top` | `4px` | 显示器名称上边距。 |
| `--button-padding-x` | `14px` | 常规操作水平内边距。 |
| `--button-padding-y` | `6px` | 常规操作垂直内边距。 |
| `--button-compact-padding-x` | `8px` | 紧凑操作水平内边距。 |
| `--button-compact-padding-y` | `4px` | 紧凑操作垂直内边距。 |
| `--switch-inset` | `3px` | 开关滑块内边距。 |
| `--key-padding-x` | `6px` | 键帽左右内边距。 |
| `--key-padding-y` | `2px` | 键帽上下内边距。 |
| `--key-gap` | `4px` | 组合键间隔。 |
| `--hint-label-gap` | `6px` | 键帽与说明间距。 |
| `--hint-gap` | `16px` | 按键提示组间距。 |
| `--setting-line-gap` | `4px` | 设置主行与说明间隔。 |
| `--setting-control-gap` | `8px` | 设置文字与选项间距。 |
| `--modifier-gap` | `6px` | 拖动修饰键间距。 |
| `--hotkey-inset-min` | `2px` | 快捷键录入框最小垂直留白。 |
| `--hotkey-padding-x` | `12px` | Windows快捷键文字水平内边距。 |
| `--hotkey-gap` | `12px` | 快捷键录入框与开关间距。 |
| `--nav-gap` | `4px` | 设置导航项间距。 |
| `--theme-gap` | `12px` | 外观样例间距。 |
| `--theme-inset` | `10px` | 外观样例内边距。 |
| `--drag-template-gap` | `8px` | 拖动模板间距。 |
| `--drag-template-top` | `16px` | 模板区距工作区顶部。 |
| `--drag-dock-padding-x` | `10px` | 模板工具条水平内边距。 |
| `--drag-dock-padding-y` | `8px` | 模板工具条垂直内边距。 |
| `--drag-icon-inset` | `12px` | 拖动模板图标水平内边距。 |
| `--drag-caption-inset` | `3px` | 拖动模板文字水平内边距。 |
| `--drag-zone-inset` | `4px` | 投放区轮廓内缩。 |
| `--drag-label-inset` | `8px` | 选中投放区说明内边距。 |
| `--drag-hint-inset` | `14px` | 底部拖动提示水平内边距。 |
| `--inspector-gap-compact` | `8px` | 紧凑检查区分组间距。 |
| `--inspector-header-gap` | `10px` | 标题与选择控件间距。 |
| `--inspector-display-gap` | `20px` | 显示器选择区下方间距。 |
| `--inspector-layout-gap` | `18px` | 布局选择区下方间距。 |
| `--inspector-inset` | `24px` | 总览检查区水平内边距。 |
| `--inspector-narrow-inset` | `12px` | 窄检查区水平内边距。 |
| `--inspector-compact-inset` | `6px` | 紧凑检查区垂直内边距。 |
| `--commit-inset` | `16px` | 排布区垂直内边距。 |
| `--commit-gap` | `14px` | 活组开关与排布按钮间距。 |
| `--layout-icon-top` | `7px` | 布局示意图距点击区顶部。 |
| `--layout-caption-top` | `26px` | 布局文字框距点击区顶部。 |
| `--display-detail-top` | `25px` | 分辨率文字框距点击区顶部。 |
| `--drag-icon-top` | `7px` | 拖动模板图标上边距。 |
| `--drag-caption-top` | `31px` | 拖动模板文字框距顶部。 |

## Motion

| Token | Value | Usage |
|---|---|---|
| `--time-feedback` | `110ms` | 悬停、按下与编号。 |
| `--time-change` | `165ms` | 切换、主题和菜单。 |
| `--time-layout` | `220ms` | 布局调整与预览。 |
| `--ease-standard` | `cubic-bezier(0.2, 0.76, 0.24, 1)` | 沿用 C.5 连续操作曲线。 |
| `--time-still` | `0ms` | 系统关闭动画时立即完成。 |

## Stroke

| Token | Value | Usage |
|---|---|---|
| `--stroke-hair` | `1px` | 常规边界，原生按物理像素对齐。 |
| `--stroke-selected` | `2px` | 选中轮廓。 |
| `--stroke-focus` | `2px` | 键盘焦点环。 |
| `--stroke-icon` | `1.7` | 沿用现有 24 单位图标描边。 |

## Size

| Token | Value | Usage |
|---|---|---|
| `--size-14` | `14px` | 紧凑图标。 |
| `--size-16` | `16px` | 操作图标。 |
| `--size-18` | `18px` | 面板图标。 |
| `--size-20` | `20px` | 重要图标。 |
| `--size-22` | `22px` | 开关轨道高度。 |
| `--size-24` | `24px` | 应用图标及两位编号。 |
| `--size-28` | `28px` | 紧凑操作与宽编号。 |
| `--size-30` | `30px` | 卡片三位编号。 |
| `--size-32` | `32px` | 常规操作。 |
| `--size-34` | `34px` | 设置按钮。 |
| `--size-36` | `36px` | 搜索框。 |
| `--size-38` | `38px` | 常规工具条。 |
| `--size-40` | `40px` | 开关轨道宽度。 |
| `--size-42` | `42px` | 设置导航。 |
| `--size-44` | `44px` | 提交按钮。 |
| `--size-48` | `48px` | 总览底栏。 |
| `--size-52` | `52px` | 撤销提示。 |
| `--size-56` | `56px` | 选窗卡片说明。 |
| `--size-58` | `58px` | 多屏选择区。 |
| `--size-64` | `64px` | 布局选项。 |
| `--size-65` | `65px` | 设置行。 |
| `--size-68` | `68px` | 标准设置行。 |
| `--size-72` | `72px` | 主窗口顶部栏。 |
| `--size-80` | `80px` | 提示宽度。 |
| `--size-88` | `88px` | 紧凑确认区。 |
| `--size-96` | `96px` | 预览图形。 |
| `--size-112` | `112px` | 面板标题。 |
| `--size-128` | `128px` | 工具区。 |
| `--size-144` | `144px` | 摘要区。 |
| `--size-156` | `156px` | 快捷键最小宽度。 |
| `--size-180` | `180px` | 列表标题。 |
| `--size-196` | `196px` | 设置侧栏。 |
| `--size-204` | `204px` | 卡片文字预算。 |
| `--size-220` | `220px` | 设置项右侧。 |
| `--size-240` | `240px` | 缩略图基准。 |
| `--size-262` | `262px` | 小屏侧栏。 |
| `--size-288` | `288px` | 紧凑侧栏。 |
| `--size-310` | `310px` | 预览宽度。 |
| `--size-336` | `336px` | 标准侧栏最小宽度。 |
| `--size-340` | `340px` | 托盘宽度。 |
| `--size-360` | `360px` | 标准侧栏。 |
| `--size-376` | `376px` | 标准侧栏最大宽度。 |
| `--size-420` | `420px` | 对话框宽度。 |
| `--size-448` | `448px` | 撤销提示宽度。 |
| `--size-548` | `548px` | 演示控制栏宽度。 |
| `--size-560` | `560px` | 提示最大宽度。 |
| `--size-640` | `640px` | 折叠区域。 |
| `--size-660` | `660px` | 设置高度。 |
| `--size-740` | `740px` | 桌面内容宽度。 |
| `--size-800` | `800px` | 总览高度。 |
| `--size-880` | `880px` | 设置宽度。 |
| `--size-1240` | `1240px` | 总览宽度。 |
| `--size-1120` | `1120px` | 小屏评审页最大尺寸。 |
| `--size-130` | `130px` | 演示栏高度。 |
| `--size-54` | `54px` | 徽标区。 |
| `--size-304` | `304px` | 托盘内容宽度。 |
| `--size-152` | `152px` | 布局预览。 |
| `--size-256` | `256px` | 图案单元。 |
| `--size-960` | `960px` | 组件库封面和单独的 16∶9 演示输出宽度。 |

## Control size

| Token | Value | Usage |
|---|---|---|
| `--segment-hit-height` | `28px` | 纯文字选项的点击区高度。 |
| `--control-height` | `34px` | 设置与工具栏的标准控件高度。 |
| `--segment-height` | `34px` | 总览范围与设置分段控件的外框高度。 |
| `--scope-width` | `158px` | 总览范围选择宽度。 |
| `--layout-height` | `64px` | 总览带图标布局选项的外框高度。 |
| `--layout-compact-height` | `40px` | 紧凑总览隐藏图标后的布局栏高度。 |
| `--layout-icon-width` | `24px` | 总览布局示意图宽度。 |
| `--layout-icon-height` | `18px` | 总览布局示意图高度。 |
| `--display-height` | `58px` | 总览显示器选择区高度。 |
| `--display-compact-height` | `36px` | 紧凑总览显示器选择区高度。 |
| `--display-label-height` | `22px` | 显示器名称行高。 |
| `--display-detail-height` | `18px` | 分辨率行高。 |
| `--display-option-height` | `44px` | 网页显示器选项最小高度。 |
| `--button-height` | `36px` | 常规操作高度。 |
| `--button-compact-height` | `28px` | 紧凑操作高度。 |
| `--button-square-size` | `34px` | 网页方形图标按钮边长。 |
| `--button-primary-height` | `42px` | 网页主要操作最小高度。 |
| `--commit-height` | `44px` | 总览排布按钮高度。 |
| `--commit-compact-height` | `36px` | 紧凑总览排布按钮高度。 |
| `--switch-height` | `22px` | 开关轨道高度。 |
| `--switch-width` | `40px` | Windows开关轨道宽度。 |
| `--switch-inline-width` | `38px` | 网页开关轨道宽度。 |
| `--switch-knob-size` | `16px` | 开关滑块直径。 |
| `--key-height` | `22px` | 键帽高度和最小宽度。 |
| `--key-separator-width` | `16px` | 组合键加号占宽。 |
| `--hint-row-step` | `28px` | 按键提示换行步长。 |
| `--setting-height` | `68px` | 常规设置行高度。 |
| `--setting-min-height` | `36px` | 紧凑设置行最小高度。 |
| `--setting-control-width` | `246px` | 设置分段选项与拖动修饰键共用宽度。 |
| `--setting-inline-width` | `256px` | 网页设置分段选项最小宽度。 |
| `--hotkey-row-height` | `65px` | 快捷键行与网页设置行高度。 |
| `--hotkey-row-min` | `32px` | 快捷键行最小高度。 |
| `--hotkey-height` | `34px` | 快捷键录入框目标高度。 |
| `--hotkey-min-width` | `156px` | Windows快捷键录入框最小宽度。 |
| `--hotkey-inline-height` | `32px` | 网页快捷键录入框最小高度。 |
| `--hotkey-inline-width` | `112px` | 网页快捷键录入框最小宽度。 |
| `--nav-height` | `42px` | Windows设置导航高度。 |
| `--nav-inline-height` | `40px` | 网页设置导航高度。 |
| `--theme-height` | `124px` | 外观样例高度。 |
| `--theme-compact-height` | `92px` | 紧凑外观样例高度。 |
| `--drag-template-width` | `84px` | 拖动模板感应区宽度。 |
| `--drag-template-height` | `50px` | 拖动模板感应区高度。 |
| `--drag-icon-height` | `22px` | 拖动模板图标高度。 |
| `--drag-caption-height` | `16px` | 拖动模板文字框高度。 |
| `--drag-label-width` | `196px` | 选中投放区说明宽度。 |
| `--drag-label-height` | `54px` | 选中投放区说明高度。 |
| `--drag-hint-height` | `32px` | 底部拖动提示高度。 |
| `--inspector-compact-limit` | `550px` | 总览检查区切换到紧凑模式的高度。 |
| `--inspector-header-height` | `22px` | 显示器与布局标题高度。 |
| `--commit-dock-height` | `118px` | 排布按钮与活组开关所在区域高度。 |
| `--commit-dock-compact-height` | `88px` | 紧凑总览排布区高度。 |
| `--hotkey-compact-limit` | `400px` | 快捷键页切换为紧凑模式的内容区高度。 |
| `--hotkey-footer-height` | `108px` | 冲突提示、拖动修饰键入口与按键说明的预留高度。 |
| `--hotkey-footer-compact-height` | `52px` | 紧凑快捷键页下方预留高度。 |
| `--drag-label-title-height` | `20px` | 投放说明标题行高。 |
| `--modifier-height` | `34px` | 拖动修饰键按钮高度。 |

## Opacity

| Token | Value | Usage |
|---|---|---|
| `--opacity-disabled` | `0.48` | 不可操作项，保留原因。 |
| `--opacity-max` | `0.4` | 自定义背景透明度上限。 |
| `--opacity-full` | `1` | 实色背景。 |

## Breakpoint

| Token | Value | Usage |
|---|---|---|
| `--break-two-columns` | `1110px` | 总览切换为两列。 |
| `--break-one-column` | `810px` | 总览切换为单列。 |
| `--break-stacked` | `625px` | 排布控制区移到列表后。 |
| `--break-narrow-preferences` | `780px` | 缩小设置导航的留白。 |
| `--break-compact-preferences` | `520px` | 设置导航切换为图标。 |
| `--break-review` | `1050px` | 离线评审页的索引转为水平排列。 |
| `--break-review-compact` | `700px` | 离线评审页改用单列内容。 |
