# Overview

`const { Overview } = window.PaneSet;`

~~~jsx
<PaneSet.Overview />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.Overview"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `initial?` | `number[]` |  |  |
| `group?` | `boolean` |  |  |
| `shortcuts?` | `[string,string,string]` |  |  |
| `onApply?` | `(state:object)=>void` |  |  |

## Notes

W、E 继续选择，Alt + 2 切换主辅，Enter 排布，Ctrl + Z 撤销。示例先选中预算表。

Preview: `components/Overview/preview.html`.
