# ThemePicker

`const { ThemePicker } = window.PaneSet;`

~~~jsx
<PaneSet.ThemePicker />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.ThemePicker"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `value?` | `0 \| 1 \| 2` |  |  |
| `onChange?` | `(value: 0 \| 1 \| 2) => void` |  |  |

## Notes

用三张相同布局的缩略图比较跟随系统、浅色和深色。选中项显示轮廓。左右方向键切换，焦点保留在同一组内。

Preview: `components/ThemePicker/preview.html`.
