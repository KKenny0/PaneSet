# Joint

`const { Joint } = window.PaneSet;`

~~~jsx
<PaneSet.Joint />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.Joint"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `kind?` | `'child'\|'tight'\|'pair'` |  |  |
| `axis?` | `'x'\|'y'` |  |  |
| `progress?` | `number` |  |  |

## Notes

两侧使用切线连续的凹弧。开口随拖动从圆弧变为半椭圆，达到断开阈值后露出背景。

Preview: `components/Joint/preview.html`.
