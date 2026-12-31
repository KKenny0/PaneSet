# OrderList

`const { OrderList } = window.PaneSet;`

~~~jsx
<PaneSet.OrderList />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.OrderList"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `ids` | `number[]` |  |  |
| `onMove?` | `(index:number,direction:number)=>void` |  |  |
| `onRemove?` | `(id:number)=>void` |  |  |

## Notes

上下调整顺序时窗口身份保持不变。取消选择只移除此窗口。

Preview: `components/OrderList/preview.html`.
