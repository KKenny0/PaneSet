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
| `items?` | `WindowItem[]` |  |  |
| `onChange?` | `(items: WindowItem[], focusKey: string \| null) => void` |  |  |

## Notes

可用上下移动或移除。重排后焦点跟随原窗口。

Preview: `components/OrderList/preview.html`.
