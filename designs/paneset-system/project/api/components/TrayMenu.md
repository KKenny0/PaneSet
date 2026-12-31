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
| `settings?` | `Preferences` |  |  |
| `history?` | `string[]` |  |  |
| `conflict?` | `boolean` |  |  |
| `onAction?` | `(action: "open" \| "mru" \| "screen" \| "undo" \| "settings" \| "refresh" \| "quit" \| `restore${number}`) => void` |  |  |

## Notes

保留当前会话历史。长键组整行放到动作下方。

Preview: `components/TrayMenu/preview.html`.
