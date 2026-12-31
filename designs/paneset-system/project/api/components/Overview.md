# Overview

`const { Overview } = window.PaneSet;`

~~~jsx
<PaneSet.Overview />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.Overview"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `items?` | `WindowItem[]` |  |  |
| `selected?` | `WindowItem['id'][]` |  |  |
| `settings?` | `Preferences` |  |  |
| `display?` | `number` |  |  |
| `layout?` | `0 \| 1 \| 2 \| 3` |  |  |
| `live?` | `boolean` |  |  |
| `stage?` | `boolean` |  |  |
| `onAction?` | `(action: "arrange" \| "stage" \| "settings" \| "close" \| "undo" \| "refresh", selection?: SelectionState) => void` |  |  |

## Notes

在一个键盘流程内完成选窗、换序、选屏、确认。

Preview: `components/Overview/preview.html`.
