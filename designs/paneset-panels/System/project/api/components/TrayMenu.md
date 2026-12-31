# TrayMenu

`const { TrayMenu } = window.PaneSet;`

~~~jsx
<PaneSet.TrayMenu />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.TrayMenu"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `onSelect?` | `(name:string)=>void` |  |  |

## Notes

展示当前键位。例图沿用个人快捷键，不写入本机设置。

Preview: `components/TrayMenu/preview.html`.
