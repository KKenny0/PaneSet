# UndoToast

`const { UndoToast } = window.PaneSet;`

~~~jsx
<PaneSet.UndoToast />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.UndoToast"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `count?` | `number` |  |  |
| `display?` | `string` |  |  |
| `valid?` | `boolean` |  |  |
| `onAction?` | `(action: "undo" \| "dismiss") => void` |  |  |

## Notes

动作绑定本次操作。缺少对应记录时只说明结果。

Preview: `components/UndoToast/preview.html`.
