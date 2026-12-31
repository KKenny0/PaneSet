# Surface

`const { Surface } = window.PaneSet;`

~~~jsx
<PaneSet.Surface />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.Surface"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `content` | `Node \| string \| (Node \| string)[]` |  |  |
| `compact?` | `boolean` |  |  |

## Notes

一个独立对象只有一层实色底。内部文字靠间距分层，避免叠加同类容器。

Preview: `components/Surface/preview.html`.
