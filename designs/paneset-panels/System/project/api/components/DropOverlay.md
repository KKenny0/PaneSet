# DropOverlay

`const { DropOverlay } = window.PaneSet;`

~~~jsx
<PaneSet.DropOverlay />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.DropOverlay"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `modifiers?` | `Array<"Ctrl"\|"Alt"\|"Shift"\|"Win">` |  |  |
| `onDrop?` | `(id:number)=>void` |  |  |

## Notes

按住 Ctrl + Shift 拖入报价，松开即替换。键盘可按 Enter，Ctrl + Z 撤销。

Preview: `components/DropOverlay/preview.html`.
