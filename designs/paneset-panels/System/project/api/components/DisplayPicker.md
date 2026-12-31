# DisplayPicker

`const { DisplayPicker } = window.PaneSet;`

~~~jsx
<PaneSet.DisplayPicker />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.DisplayPicker"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `active?` | `number` |  |  |
| `onChange?` | `(index:number)=>void` |  |  |

## Notes

目标屏幕决定落点，窗口范围决定候选列表。两者各有控件。

Preview: `components/DisplayPicker/preview.html`.
