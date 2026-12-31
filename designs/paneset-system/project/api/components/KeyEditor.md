# KeyEditor

`const { KeyEditor } = window.PaneSet;`

~~~jsx
<PaneSet.KeyEditor />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.KeyEditor"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `label?` | `string` |  |  |
| `value?` | `string` |  |  |
| `id?` | `string` |  |  |
| `enabled?` | `boolean` |  |  |
| `validate?` | `(keys: string) => string` |  |  |
| `onChange?` | `(keys: string) => void` |  |  |

## Notes

至少一个修饰键和一个主键。先核对冲突，再保存。

Preview: `components/KeyEditor/preview.html`.
