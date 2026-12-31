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
| `label?` | `string` |  |  |
| `options?` | `string[]` |  |  |
| `icons?` | `IconName[]` |  |  |
| `value?` | `number` |  |  |
| `stack?` | `boolean` |  |  |
| `id?` | `string` |  |  |
| `onChange?` | `(index: number) => void` |  |  |

## Notes

用同一组选项切换屏幕、布局或主题。方向键切换，焦点和选中状态分别绘制。

Preview: `components/Segmented/preview.html`.
