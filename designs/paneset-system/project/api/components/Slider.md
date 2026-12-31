# Slider

`const { Slider } = window.PaneSet;`

~~~jsx
<PaneSet.Slider />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.Slider"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `label?` | `string` |  |  |
| `value?` | `number` |  |  |
| `onPreview?` | `(percent: number) => void` |  |  |
| `onChange?` | `(percent: number) => void` |  |  |

## Notes

0% 至 40% 逐点预览，松开保存，Esc 取消。

Preview: `components/Slider/preview.html`.
