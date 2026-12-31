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
| `layout?` | `'main'\|'aux'\|'grid'\|'split'\|'rows'\|'columns'` |  |  |
| `count?` | `number` |  |  |
| `ratio?` | `number` |  |  |
| `showOrder?` | `boolean` |  |  |
| `selected?` | `number` |  |  |
| `labels?` | `string[]` |  |  |

## Notes

只表达目标位置与比例，突出当前投放区。未联动的分区保持间隔。

Preview: `components/LayoutPreview/preview.html`.
