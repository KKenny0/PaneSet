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
| `label` | `string` |  |  |
| `keys` | `string` |  |  |
| `occupied?` | `string[]` |  |  |
| `onSave?` | `(candidate:string)=>boolean \| void` |  |  |

## Notes

更改当前动作的按键。先检查冲突，Esc 退出且保留原值。

Preview: `components/KeyEditor/preview.html`.
