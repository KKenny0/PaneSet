# Button

`const { Button } = window.PaneSet;`

~~~jsx
<PaneSet.Button />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.Button"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `label` | `string` |  |  |
| `icon?` | `IconName` |  |  |
| `kind?` | `"main" \| "quiet" \| "soft" \| "outline" \| "danger"` |  |  |
| `compact?` | `boolean` |  |  |
| `iconOnly?` | `boolean` |  |  |
| `disabled?` | `boolean` |  |  |
| `pressed?` | `boolean` |  |  |
| `tip?` | `string` |  |  |
| `id?` | `string` |  |  |
| `onClick?` | `(event: MouseEvent) => void` |  |  |

## Notes

一次排布只保留一个主操作。关闭、换位等图标按钮同时提供完整名称。

Preview: `components/Button/preview.html`.
