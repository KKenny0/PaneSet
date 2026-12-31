# Arrangement

`const { Arrangement } = window.PaneSet;`

~~~jsx
<PaneSet.Arrangement />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.Arrangement"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `ids` | `number[]` |  |  |
| `mode?` | `'main'\|'grid'\|'split'` |  |  |
| `ratio?` | `number` |  |  |
| `linked?` | `boolean` |  |  |
| `onChange?` | `(event:string)=>void` |  |  |

## Notes

确认后用实际窗口内容核对位置。选择交换或撤销，保留其他窗口。

Preview: `components/Arrangement/preview.html`.
