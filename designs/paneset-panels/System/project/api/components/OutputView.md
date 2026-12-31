# OutputView

`const { OutputView } = window.PaneSet;`

~~~jsx
<PaneSet.OutputView />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.OutputView"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `ids` | `number[]` |  |  |
| `state` | `'off'\|'clear'\|'live'\|'paused'` |  |  |

## Notes

只排入已授权的窗口内容。停止、暂停、未授权状态为纯黑画面。

Preview: `components/OutputView/preview.html`.
