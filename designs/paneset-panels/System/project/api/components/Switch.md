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
| `text` | `string` |  |  |
| `checked` | `boolean` |  |  |
| `onChange?` | `(checked:boolean)=>void` |  |  |

## Notes

状态以位置和选中属性共同表达。切换联动不会改变选窗顺序。

Preview: `components/Switch/preview.html`.
