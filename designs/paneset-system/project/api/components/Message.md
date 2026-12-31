# Message

`const { Message } = window.PaneSet;`

~~~jsx
<PaneSet.Message />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.Message"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `tone?` | `"ok" \| "error" \| "warn" \| "info"` |  |  |
| `text?` | `string` |  |  |
| `action?` | `string` |  |  |
| `onClick?` | `(event: MouseEvent) => void` |  |  |

## Notes

风险和恢复信息有文字与图标。空间不足时整句换行。

Preview: `components/Message/preview.html`.
