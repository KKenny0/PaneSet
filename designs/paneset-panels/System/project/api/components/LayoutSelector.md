# LayoutSelector

`const { LayoutSelector } = window.PaneSet;`

~~~jsx
<PaneSet.LayoutSelector />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.LayoutSelector"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `value?` | `number` |  |  |
| `onChange?` | `(index:number)=>void` |  |  |

## Notes

常用四项使用 Alt 加数字。布局顺序在键盘和指针操作时一致。

Preview: `components/LayoutSelector/preview.html`.
