# ReferencePanel

`const { ReferencePanel } = window.PaneSet;`

~~~jsx
<PaneSet.ReferencePanel />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.ReferencePanel"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `linked?` | `boolean` |  |  |
| `onChange?` | `(linked:boolean,alternate:boolean,swap:boolean)=>void` |  |  |

## Notes

保留主项位置。只更新替换目标和结果说明，允许解除联动和重新连接。

Preview: `components/ReferencePanel/preview.html`.
