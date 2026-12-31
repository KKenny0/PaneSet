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
| `count?` | `number` |  |  |
| `sync?` | `boolean` |  |  |
| `eligible?` | `boolean` |  |  |
| `onAction?` | `(action: "sync" \| "swap" \| "dissolve", sync: boolean) => void` |  |  |

## Notes

可独立拖动。同步滚动不可用时保留原因，解散不关闭窗口。

Preview: `components/GroupToolbar/preview.html`.
