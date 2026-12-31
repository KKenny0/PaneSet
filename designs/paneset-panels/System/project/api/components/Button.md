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
| `text` | `string` |  |  |
| `variant?` | `'plain' \| 'subtle' \| 'primary' \| 'danger' \| 'text'` |  |  |
| `icon?` | `string` |  |  |
| `keys?` | `string` |  |  |
| `disabled?` | `boolean` |  |  |
| `onPress?` | `(e: MouseEvent) => void` |  |  |

## Notes

同一任务只突出一个确认动作。危险操作显示文字，颜色用于辅助判断。

Preview: `components/Button/preview.html`.
