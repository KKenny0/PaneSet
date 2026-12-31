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
| `text` | `string` |  |  |
| `tone?` | `'normal'\|'ok'\|'warning'\|'alert'` |  |  |

## Notes

在动作附近说明后果。整屏共享风险在演示页持续可见。

Preview: `components/Message/preview.html`.
