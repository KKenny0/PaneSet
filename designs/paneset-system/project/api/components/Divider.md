# Divider

`const { Divider } = window.PaneSet;`

~~~jsx
<PaneSet.Divider />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.Divider"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `value?` | `number` |  |  |
| `min?` | `number` |  |  |
| `max?` | `number` |  |  |
| `onChange?` | `(ratio: number) => void` |  |  |

## Notes

支持拖动、方向键调整和 Esc 取消。比例同时显示数值。

Preview: `components/Divider/preview.html`.
