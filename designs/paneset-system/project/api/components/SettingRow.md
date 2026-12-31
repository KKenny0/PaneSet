# SettingRow

`const { SettingRow } = window.PaneSet;`

~~~jsx
<PaneSet.SettingRow />
~~~

~~~html
<x-import component-from-global-scope="PaneSet.SettingRow"></x-import>
~~~

## Props

| Prop | Type | Default | Description |
|---|---|---|---|
| `label?` | `string` |  |  |
| `description?` | `string \| null` |  |  |
| `control?` | `Element` |  |  |
| `error?` | `boolean` |  |  |

## Notes

20 与 18 单位的行框相距 4，整行至少 65。冲突说明不折叠。

Preview: `components/SettingRow/preview.html`.
