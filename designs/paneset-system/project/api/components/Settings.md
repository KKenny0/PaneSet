# Settings

`const { Settings } = window.PaneSet;`

~~~jsx
<PaneSet.Settings />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.Settings"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `page?` | `0 \| 1 \| 2 \| 3 \| 4 \| 5` |  |  |
| `settings?` | `Preferences` |  |  |
| `onChange?` | `(settings: Preferences) => void` |  |  |
| `onClose?` | `() => void` |  |  |

## Notes

按页面恢复默认值，保留主题、透明度、快捷键与拖动设置。

Preview: `components/Settings/preview.html`.
