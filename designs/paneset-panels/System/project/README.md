# PaneSet

按关系组织窗口，保留每次操作的位置和次序。

## 形态

用邻近表达相关，用同一底面表达从属，用连续的凹弧表达一起操作。分离后保留位置、焦点、顺序和撤销入口。一个设置项和说明使用浅开口。两扇已联动的窗口使用深开口。窗口未联动时保留完整间隙。

## 字体与尺寸

宽松预览以 360 逻辑像素为基准，16 圆角，20 至 22 内边距。紧凑操作优先保证标题、按键和触控区域的尺寸。数字用等宽数字。界面使用 Inter 与从 Noto Sans SC 生成的示例字形子集 PaneSet Han。实际文件名保留系统字体回退。字体许可见 assets/Licenses 目录。

## 交互

左上角字母选择窗口，右上角数字表示次序。鼠标与键盘都能确认或撤销。切换窗口与重新授权是两个动作。动作结果即时生效，轨迹可中断，减少动态效果时直接切换终态。

## 适配

颜色使用语义变量，连续处与面板底色保持一致。真实缩略图不改色。背景素材只用于预览样张。演示与手机均为本机离线交互示意，所有文件和金额为示例。

<!-- open-artifacts:usage (generated, do not edit) -->
## Consuming this system (generated — do not edit)

Load the compiled tokens; every token is a CSS custom property and every text style a class:

```html
<link rel="stylesheet" href="tokens.css">
```

Themes: `light`, `dark`. The first applies by default; set `data-theme="<id>"` on any element to switch its subtree.

For example `var(--paper-0)`, `var(--space-0)`, `var(--radius-none)`.

Text styles are classes: `<h1 class="display">`.

Components are exports on `window.PaneSet` after loading `components/bundle.js` and `components/bundle.css`:

```js
const { Brand, Icon, Button } = window.PaneSet;
```

- Inter (100 900, normal): `fonts/Inter.ttf`.
- PaneSet Han (100 900, normal): `fonts/PaneSetHan.woff2`.

## Index (generated — do not edit)

- `api/tokens.md` — Tokens
- `api/components/Brand.md` — Brand
- `api/components/Icon.md` — Icon
- `api/components/Button.md` — Button
- `api/components/IconButton.md` — IconButton
- `api/components/Keycap.md` — Keycap
- `api/components/Shortcut.md` — Shortcut
- `api/components/Segmented.md` — Segmented
- `api/components/Switch.md` — Switch
- `api/components/SearchBox.md` — SearchBox
- `api/components/Slider.md` — Slider
- `api/components/KeyEditor.md` — KeyEditor
- `api/components/SettingRow.md` — SettingRow
- `api/components/Surface.md` — Surface
- `api/components/Joint.md` — Joint
- `api/components/JoinedSurface.md` — JoinedSurface
- `api/components/PullHandle.md` — PullHandle
- `api/components/RelationPair.md` — RelationPair
- `api/components/ReferencePanel.md` — ReferencePanel
- `api/components/Sequence.md` — Sequence
- `api/components/ContentPreview.md` — ContentPreview
- `api/components/WindowTile.md` — WindowTile
- `api/components/Frame.md` — Frame
- `api/components/LayoutPreview.md` — LayoutPreview
- `api/components/Miniature.md` — Miniature
- `api/components/DisplayPicker.md` — DisplayPicker
- `api/components/LayoutSelector.md` — LayoutSelector
- `api/components/OrderList.md` — OrderList
- `api/components/Divider.md` — Divider
- `api/components/GroupToolbar.md` — GroupToolbar
- `api/components/Status.md` — Status
- `api/components/Message.md` — Message
- `api/components/UndoToast.md` — UndoToast
- `api/components/EmptyState.md` — EmptyState
- `api/components/TrayMenu.md` — TrayMenu
- `api/components/StageBar.md` — StageBar
- `api/components/OutputView.md` — OutputView
- `api/components/ReferenceStrip.md` — ReferenceStrip
- `api/components/Overview.md` — Overview
- `api/components/Arrangement.md` — Arrangement
- `api/components/DropOverlay.md` — DropOverlay
- `api/components/Settings.md` — Settings
- `api/components/Presentation.md` — Presentation
- `api/components/Remote.md` — Remote
- `api/assets.md` — Assets
- `api/assets/Identity.md` — Identity
- `api/assets/Scenes.md` — Scenes
- `api/assets/Licenses.md` — Licenses
- `api/README.md` — PaneSet — agent reference
<!-- /open-artifacts:usage -->
