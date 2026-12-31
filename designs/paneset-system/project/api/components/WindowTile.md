# WindowTile

`const { WindowTile } = window.PaneSet;`

~~~jsx
<PaneSet.WindowTile />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.WindowTile"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `item?` | `WindowItem` |  |  |
| `order?` | `number` |  |  |
| `onClick?` | `(id: WindowItem['id']) => void` |  |  |
| `onKey?` | `(event: KeyboardEvent) => void` |  |  |

## Notes

只在缩略图右上角呈现可穿透的编号。聚焦时保留原始标题。

Preview: `components/WindowTile/preview.html`.
