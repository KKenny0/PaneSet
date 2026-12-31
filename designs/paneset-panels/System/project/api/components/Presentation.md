# Presentation

`const { Presentation } = window.PaneSet;`

~~~jsx
<PaneSet.Presentation />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.Presentation"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `initialState?` | `'live'\|'paused'\|'off'` |  |  |

## Notes

切换来源时先清黑，随后重新组合。仅演示本地画面状态。

Preview: `components/Presentation/preview.html`.
