# SearchBox

`const { SearchBox } = window.PaneSet;`

~~~jsx
<PaneSet.SearchBox />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.SearchBox"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `value?` | `string` |  |  |
| `hint?` | `string` |  |  |
| `onChange?` | `(value:string)=>void` |  |  |

## Notes

输入只筛选候选项。清空文本后恢复列表，不改变选中顺序。

Preview: `components/SearchBox/preview.html`.
