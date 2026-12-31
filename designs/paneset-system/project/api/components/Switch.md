# Switch

`const { Switch } = window.PaneSet;`

~~~jsx
<PaneSet.Switch />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.Switch"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `label?` | `string` |  |  |
| `value?` | `boolean` |  |  |
| `disabled?` | `boolean` |  |  |
| `id?` | `string` |  |  |
| `onChange?` | `(enabled: boolean) => void` |  |  |

## Notes

只用于立即生效的二值偏好。开关名称和相邻标签一致。

Preview: `components/Switch/preview.html`.
