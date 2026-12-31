# DropOverlay

`const { DropOverlay } = window.PaneSet;`

~~~jsx
<PaneSet.DropOverlay />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.DropOverlay"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `required?` | `Modifier[]` |  |  |
| `held?` | `Modifier[]` |  |  |
| `value?` | `0 \| 1` |  |  |
| `onChange?` | `(side: number) => void` |  |  |

## Notes

修饰键必须精确匹配。以轮廓和文字指明投放位置。

Preview: `components/DropOverlay/preview.html`.
