# EmptyState

`const { EmptyState } = window.PaneSet;`

~~~jsx
<PaneSet.EmptyState />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.EmptyState"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `kind?` | `EmptyStateKind` |  |  |
| `onAction?` | `(kind: EmptyStateKind) => void` |  |  |

## Notes

首次使用提示打开至少两个窗口。没有匹配结果或目标屏幕为空时，提供具体的返回操作。

Preview: `components/EmptyState/preview.html`.
