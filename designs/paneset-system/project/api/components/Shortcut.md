# Shortcut

`const { Shortcut } = window.PaneSet;`

~~~jsx
<PaneSet.Shortcut />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.Shortcut"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `keys?` | `string` |  |  |
| `grouped?` | `boolean` |  |  |

## Notes

组合键保留主键，父容器不足时整组另起一行。

Preview: `components/Shortcut/preview.html`.
