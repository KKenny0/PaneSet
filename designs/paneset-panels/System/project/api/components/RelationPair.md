# RelationPair

`const { RelationPair } = window.PaneSet;`

~~~jsx
<PaneSet.RelationPair />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.RelationPair"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `state?` | `'apart'\|'selected'\|'linked'` |  |  |
| `axis?` | `'x'\|'y'` |  |  |
| `names?` | `[string,string]` |  |  |
| `onChange?` | `(state:string)=>void` |  |  |

## Notes

独立保留两条边，已选加序号，联动后通过连续轮廓表示共同移动。

Preview: `components/RelationPair/preview.html`.
