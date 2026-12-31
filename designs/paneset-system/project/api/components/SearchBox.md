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
| `placeholder?` | `string` |  |  |
| `onChange?` | `(query: string) => void` |  |  |
| `onKey?` | `(event: KeyboardEvent) => void` |  |  |

## Notes

保留用户原文和组合输入，使用原生单行输入框。

Preview: `components/SearchBox/preview.html`.
