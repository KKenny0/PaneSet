# Segmented

`const { Segmented } = window.PaneSet;`

~~~jsx
<PaneSet.Segmented />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.Segmented"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `items` | `Array<string \| [string,string]>` |  |  |
| `active?` | `number` |  |  |
| `title?` | `string` |  |  |
| `onChange?` | `(index:number)=>void` |  |  |

## Notes

同一维度只选择一项。多个互不影响的修饰键使用独立开关。

Preview: `components/Segmented/preview.html`.
