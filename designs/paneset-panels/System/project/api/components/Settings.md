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
| `initial?` | `{keys:string[],mods:string[]}` |  |  |
| `onChange?` | `(values:{keys:string[];mods:string[]})=>void` |  |  |

## Notes

快捷键和拖动修饰键共用一组底面。修改只保留在内存中。

Preview: `components/Settings/preview.html`.
