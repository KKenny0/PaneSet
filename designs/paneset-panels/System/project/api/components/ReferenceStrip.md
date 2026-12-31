# ReferenceStrip

`const { ReferenceStrip } = window.PaneSet;`

~~~jsx
<PaneSet.ReferenceStrip />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.ReferenceStrip"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `text?` | `string` |  |  |
| `price?` | `string` |  |  |
| `time?` | `string` |  |  |
| `onClear?` | `()=>void` |  |  |

## Notes

展示来源、金额和固定时间。参考值是快照，取消固定后立即移除。

Preview: `components/ReferenceStrip/preview.html`.
