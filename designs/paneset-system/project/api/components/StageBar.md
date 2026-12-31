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
| `allowed?` | `number` |  |  |
| `hidden?` | `string[]` |  |  |
| `blocked?` | `number` |  |  |
| `active?` | `boolean` |  |  |
| `pending?` | `boolean` |  |  |
| `excluded?` | `boolean` |  |  |
| `onAction?` | `(action: "output" \| "retry" \| "exit" \| "fold" \| "release", value?: string \| boolean) => void` |  |  |

## Notes

分开显示演示输出、本机隐藏与未保护风险。提醒用户共享独立输出窗口。

Preview: `components/StageBar/preview.html`.
