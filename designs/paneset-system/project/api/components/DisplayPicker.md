# DisplayPicker

`const { DisplayPicker } = window.PaneSet;`

~~~jsx
<PaneSet.DisplayPicker />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.DisplayPicker"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `value?` | `number` |  |  |
| `items?` | `string[]` |  |  |
| `onChange?` | `(display: number) => void` |  |  |

## Notes

按屏幕相对位置选择。数字和显示器名称保留。

Preview: `components/DisplayPicker/preview.html`.
