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
| `ratio?` | `number` |  |  |
| `onChange?` | `(ratio:number)=>void` |  |  |

## Notes

调整主窗比例。显示实际比例，键盘方向键可微调。

Preview: `components/Divider/preview.html`.
