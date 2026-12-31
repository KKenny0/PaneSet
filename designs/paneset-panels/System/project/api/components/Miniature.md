# Miniature

`const { Miniature } = window.PaneSet;`

~~~jsx
<PaneSet.Miniature />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.Miniature"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `count?` | `number` |  |  |
| `layout?` | `'main'\|'grid'\|'split'` |  |  |
| `linked?` | `boolean` |  |  |
| `ratio?` | `number` |  |  |

## Notes

将同一个连接规则压缩到布局缩略图中。单窗不生成连接。

Preview: `components/Miniature/preview.html`.
