# LayoutPreview

`const { LayoutPreview } = window.PaneSet;`

~~~jsx
<PaneSet.LayoutPreview />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.LayoutPreview"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `count?` | `number` |  |  |
| `layout?` | `0 \| 1 \| 2 \| 3` |  |  |
| `display?` | `number` |  |  |
| `items?` | `WindowItem[]` |  |  |

## Notes


编号对应已选窗口的顺序。空间不足时改为总数和布局摘要，完整顺序保留在列表中。

Preview: `components/LayoutPreview/preview.html`.
