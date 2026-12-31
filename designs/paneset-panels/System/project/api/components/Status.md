# Status

`const { Status } = window.PaneSet;`

~~~jsx
<PaneSet.Status />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.Status"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `text` | `string` |  |  |
| `tone?` | `'normal'\|'ok'\|'warning'\|'alert'` |  |  |

## Notes

圆点与状态文字一起使用。权限不能只靠颜色表达。

Preview: `components/Status/preview.html`.
