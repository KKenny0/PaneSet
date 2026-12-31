# WindowTile

`const { WindowTile } = window.PaneSet;`

~~~jsx
<PaneSet.WindowTile />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.WindowTile"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `id` | `number` |  |  |
| `index?` | `number` |  |  |
| `hotkey?` | `string` |  |  |
| `focused?` | `boolean` |  |  |
| `onPress?` | `(e:MouseEvent)=>void` |  |  |

## Notes

窗口内容保留原始对比。焦点、已选和序号各有独立标记。

Preview: `components/WindowTile/preview.html`.
