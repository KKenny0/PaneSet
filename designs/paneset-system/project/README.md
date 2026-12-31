# PaneSet

在已打开的窗口里选出需要并排的几份资料。先读标题和编号，再核对目标屏幕与顺序，最后执行排布。

## 窗口与顺序

- 使用 WindowTile、Sequence、OrderList 和 LayoutPreview。顺序标记交替使用柔黄和浅粉。侧栏、卡片、控制栏使用中性色。数字是顺序依据。窗口内容保留原色，编号放在右上角。
- 同一应用的长标题优先展示差异和版本号。保留完整标题用于搜索。布局示意按顺序显示图标和应用名，主题选项复用界面缩略图。
- 活组工具条和中缝可以独立操作。撤销只关联刚完成的动作。演示栏始终写出共享目标、受阻或恢复状态。

## 文字与状态

- 常规中文用系统界面字体。衬线只用于字标和设计样例的标题。组合键用等宽字体，空间不足时整组换行。设置主行 20、说明 18，间距 4。窄屏按可用高度省略说明。
- 区分选中轮廓、键盘焦点和无法操作。风险配合文字和图标，禁止只靠黄粉色表示状态。系统要求减少动态效果时立即切换，关闭透明效果时保留实色面板。
- 跟随系统、浅色和深色使用相同名称。基础色只定义在 tokens.json，组件先用专属变量，再用语义变量。交互反馈、状态切换和排布使用 110、165、220 毫秒。

## 开发

从 components/index.d.ts 获取接口。给容器加 ps-root，指定 data-theme 为 light 或 dark。每个组件返回一个 DOM 元素，实际窗口操作由宿主接收事件。原型与样例在本地运行，不访问用户窗口。

原生适配使用 native/contract.json。Windows 默认使用 C.5。构建 paneset-win-ui 时添加 --features paper-ui 即可使用新外观。新增界面操作先登记到现有组件或补齐新组件的输入、状态与样例，运行 python tools/design_system.py 检查。

<!-- open-artifacts:usage (generated, do not edit) -->
## Consuming this system (generated — do not edit)

Load the compiled tokens; every token is a CSS custom property and every text style a class:

```html
<link rel="stylesheet" href="tokens.css">
```

Themes: `light`, `dark`. The first applies by default; set `data-theme="<id>"` on any element to switch its subtree.

For example `var(--paper-base)`, `var(--space-0)`, `var(--radius-sharp)`.

Text styles are classes: `<h1 class="heading">`.

Components are exports on `window.PaneSet` after loading `components/bundle.js` and `components/bundle.css`:

```js
const { Icon, Button, Sequence } = window.PaneSet;
```


## Index (generated — do not edit)

- `api/tokens.md` — Tokens
- `api/components/Icon.md` — Icon
- `api/components/Button.md` — Button
- `api/components/Sequence.md` — Sequence
- `api/components/Shortcut.md` — Shortcut
- `api/components/Segmented.md` — Segmented
- `api/components/Switch.md` — Switch
- `api/components/Slider.md` — Slider
- `api/components/SearchBox.md` — SearchBox
- `api/components/Message.md` — Message
- `api/components/SettingRow.md` — SettingRow
- `api/components/KeyEditor.md` — KeyEditor
- `api/components/SideNavigation.md` — SideNavigation
- `api/components/WindowTile.md` — WindowTile
- `api/components/DisplayPicker.md` — DisplayPicker
- `api/components/LayoutPreview.md` — LayoutPreview
- `api/components/OrderList.md` — OrderList
- `api/components/ThemePicker.md` — ThemePicker
- `api/components/EmptyState.md` — EmptyState
- `api/components/GroupToolbar.md` — GroupToolbar
- `api/components/Divider.md` — Divider
- `api/components/DropOverlay.md` — DropOverlay
- `api/components/StageBar.md` — StageBar
- `api/components/UndoToast.md` — UndoToast
- `api/components/TrayMenu.md` — TrayMenu
- `api/components/Overview.md` — Overview
- `api/components/Settings.md` — Settings
- `api/assets.md` — Assets
- `api/assets/Brand.md` — Brand
- `api/assets/Icons.md` — Icons
- `api/assets/Samples.md` — Samples
- `api/README.md` — PaneSet — agent reference
<!-- /open-artifacts:usage -->
