# StageBar

`const { StageBar } = window.PaneSet;`

~~~jsx
<PaneSet.StageBar />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.StageBar"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `state?` | `'off'\|'clear'\|'live'\|'paused'` |  |  |
| `count?` | `number` |  |  |
| `onAction?` | `(state:string)=>void` |  |  |

## Notes

输出状态、来源数量和停止操作持续可见。更换来源时立即清黑。

Preview: `components/StageBar/preview.html`.
