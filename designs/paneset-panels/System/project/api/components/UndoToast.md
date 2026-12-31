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
| `text` | `string` |  |  |
| `onUndo?` | `()=>void` |  |  |

## Notes

显示结果和立即撤销入口。操作后焦点返回之前的任务。

Preview: `components/UndoToast/preview.html`.
