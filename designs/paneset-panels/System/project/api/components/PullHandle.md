# PullHandle

`const { PullHandle } = window.PaneSet;`

~~~jsx
<PaneSet.PullHandle />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.PullHandle"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `joint` | `HTMLElement & {setProgress(v:number): void; animateTo(v:number): void}` |  |  |
| `linked` | `boolean` |  |  |
| `axis?` | `'x'\|'y'` |  |  |
| `label?` | `string` |  |  |
| `onChange?` | `(active:boolean)=>void` |  |  |

## Notes

视觉开口与可操作范围分开设定。按下中缝或使用 Enter 均可切换。

Preview: `components/PullHandle/preview.html`.
