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
| `label` | `string` |  |  |
| `value` | `number` |  |  |
| `min?` | `number` |  |  |
| `max?` | `number` |  |  |
| `step?` | `number` |  |  |
| `onChange?` | `(value:number)=>void` |  |  |

## Notes

用于透明度和窗口比例。数值常驻，减弱动画不影响滑动。

Preview: `components/Slider/preview.html`.
