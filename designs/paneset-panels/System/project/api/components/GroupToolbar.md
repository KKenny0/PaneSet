# GroupToolbar

`const { GroupToolbar } = window.PaneSet;`

~~~jsx
<PaneSet.GroupToolbar />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.GroupToolbar"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `linked?` | `boolean` |  |  |
| `ratio?` | `number` |  |  |
| `onLink?` | `(value:boolean)=>void` |  |  |
| `onSwap?` | `()=>void` |  |  |
| `onUndo?` | `()=>void` |  |  |
| `swapLabel?` | `string` |  |  |
| `undoDisabled?` | `boolean` |  |  |

## Notes

工具条把联动和比例放在一侧，交换和撤销放在另一侧。鼠标操作保留紧凑高度。

Preview: `components/GroupToolbar/preview.html`.
