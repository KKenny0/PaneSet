# Frame

`const { Frame } = window.PaneSet;`

~~~jsx
<PaneSet.Frame />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.Frame"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `id?` | `number` |  |  |
| `index?` | `number` |  |  |
| `active?` | `boolean` |  |  |
| `control?` | `HTMLElement` |  |  |

## Notes

标题与缩略内容同一窗口，右侧仅放与该窗口直接相关的操作。

Preview: `components/Frame/preview.html`.
