# JoinedSurface

`const { JoinedSurface } = window.PaneSet;`

~~~jsx
<PaneSet.JoinedSurface />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.JoinedSurface"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `parts` | `Array<Node \| string \| (Node \| string)[]>` |  |  |
| `axis?` | `'x'\|'y'` |  |  |
| `joins?` | `Array<'child'\|'pair'\|'tight'\|'apart'>` |  |  |
| `compact?` | `boolean` |  |  |
| `title?` | `string` |  |  |

## Notes

按关系逐段组合。主项与说明使用浅开口。独立对象需要完整空隙。

Preview: `components/JoinedSurface/preview.html`.
