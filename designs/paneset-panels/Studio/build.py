import argparse
import html
from pathlib import Path
import base64
import json
import re
from export import (
    read,
    put as output,
    as_json as js,
    root as out,
    project as proj,
    produce,
    resolve,
)

w = out / "Studio"
assets = proj / "assets"
src = proj / "components/src"
specs = json.loads(read(w / "components.json"))
args = argparse.ArgumentParser()
args.add_argument("--check", action="store_true")
mode = args.add_mutually_exclusive_group()
mode.add_argument("--html-only", action="store_true")
mode.add_argument(
    "--standalone", type=Path, metavar="FILE", help="只生成可单文件分享的离线交互原型"
)
options = args.parse_args()
check = options.check


def put(path, content):
    output(path, content, check)


def uri(f):
    f = Path(f)
    return (
        "data:"
        + {
            ".svg": "image/svg+xml",
            ".png": "image/png",
            ".ttf": "font/ttf",
            ".woff2": "font/woff2",
            ".ico": "image/x-icon",
        }[f.suffix]
        + ";base64,"
        + base64.b64encode(f.read_bytes()).decode()
    )


def getjs():
    return "\n".join(
        read(src / x) for x in ["core.js", "relation.js", "reference.js", "parts.js"]
    )


def getcss():
    return "\n".join(read(src / x) for x in ["core.css", "reference.css", "parts.css"])


def make_tokens(theme):
    sections = []

    def css(k, v):
        if k in ("radius", "spacing"):
            return str(v) + ("px" if v else "")
        if isinstance(v, str) and v.startswith("{"):
            return "var(--" + v[1:-1] + ")"
        return str(v).lower() if k == "color" else str(v)

    def rule(item, k, v, meta=True):
        name = item["name"]
        suffix = " /* " + item["usage"] + " */" if meta else ""
        return f"  --{name}: {css(k, v)};" + suffix

    sections.append("/* PaneSet — generated from tokens.json */")
    for th in (item["id"] for item in theme["color"]["themes"]):
        sections.append(
            (":root, " if th == "light" else "") + f'[data-theme="{th}"] {{'
        )
        for key in ("color", "shadow"):
            for prop in theme[key]["tokens"]:
                v = prop["value"]
                if th != "light" and (
                    not isinstance(v, dict)
                    or (v[th] == v["light"] and not str(v[th]).startswith("{"))
                ):
                    continue
                sections.append(
                    rule(prop, key, v[th] if isinstance(v, dict) else v, th == "light")
                )
        sections.append("}")
    sections.append(":root {")
    for key in ("spacing", "radius", "shape", "size", "motion", "opacity"):
        sections.extend(rule(p, key, p["value"]) for p in theme[key]["tokens"])
    spec = theme["type"]
    for name, f in spec["families"].items():
        sections.append(f"  --font-{name}: {f};")
    declarations = []
    for g in spec["groups"]:
        f = "var(--font-" + g["family"] + ")"
        for st in g["styles"]:
            a = st["name"]
            size = str(st["fontSize"]) + "px"
            line = str(st["lineHeight"]) + "px"
            weight = st["fontWeight"]
            sp = st["letterSpacing"]
            sections.append(
                f"  --text-{a}: {weight} {size}/{line} {f}; /* " + st["usage"] + " */"
            )
            declarations.extend(
                [
                    "." + a + " {",
                    f"  font-family: {f};",
                    f"  font-size: {size};",
                    f"  line-height: {line};",
                    f"  font-weight: {weight};",
                    f"  letter-spacing: {sp};",
                    "}",
                ]
            )
    sections.append("}")
    sections.extend(declarations)
    for font in spec["fonts"]:
        fmt = "truetype" if font["file"].endswith(".ttf") else "woff2"
        sections.append(
            '@font-face { font-family: "'
            + font["family"]
            + '"; src: url("'
            + font["file"]
            + '") format("'
            + fmt
            + '"); font-weight: '
            + font["weight"]
            + "; font-style: "
            + font["style"]
            + "; font-display: swap; }"
        )
    return "\n".join(sections) + "\n"


def tokenCSS():
    x = read(proj / "tokens.css")
    for p in (proj / "fonts").glob("*"):
        if p.suffix in [".ttf", ".woff2"]:
            x = x.replace("fonts/" + p.name, uri(p))
    return x


def assemble(css, script, body, js, add="", imgs=None, title="PaneSet"):
    met = (
        '<html lang="zh-CN"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>'
        + title
        + "</title>"
    )
    if imgs:
        extra = "".join(
            ".ps .ps-"
            + name.lower()
            + ".ps-"
            + name.lower()
            + ".ps-"
            + name.lower()
            + '{background-image:url("'
            + uri(assets / "Scenes" / f"{name}.png")
            + '");background-position:center;background-size:cover}'
            for name in imgs
        )
    else:
        extra = ""
    name = (
        '<template id="font-licenses">'
        + html.escape(
            read(proj / "assets/Licenses/OFL.txt")
            + "\n\n"
            + read(proj / "assets/Licenses/OFL-Noto.txt")
        )
        + "</template>"
    )
    return (
        "<!doctype html>"
        + met
        + '<link rel="icon" href="'
        + uri(assets / "Identity/App.svg")
        + '">'
        + add
        + "<style>"
        + tokenCSS()
        + css
        + extra
        + '</style><body class="ps">'
        + body
        + name
        + "<script>"
        + script
        + "\n"
        + js
        + "</script></body></html>"
    )


def catalogue():
    return [{k: v for k, v in item.items() if k != "example"} for item in specs]


def bundle():
    names = ",".join(d["name"] for d in specs)
    header = {
        "format": 4,
        "namespace": "PaneSet",
        "components": [{"name": d["name"]} for d in specs],
    }
    demo = ",".join(d["name"] + ":()=>[" + d["example"] + "]" for d in specs)
    extra = read(src / "examples.js") + "\nconst previews={" + demo + "};\n"
    extra += """
function sample(name) {
 const n=div('ps ps-samples',previews[name]());
 const target=n.firstElementChild;
 if(target?.handle){
  n.tabIndex=0;n.addEventListener('keydown',target.handle);if(target.release)n.addEventListener('keyup',target.release)
 }
 return n
}
"""
    return (
        "/* @ds-bundle: "
        + json.dumps(header, ensure_ascii=False, separators=(",", ":"))
        + " */\n"
        + getjs()
        + extra
        + "\nwindow.PaneSet={"
        + names
        + ",sample,library:"
        + js(catalogue())
        + ",tools:{h,div,span,txt,label,attr,toggle,on,action,val,num,reduced,ic,key,btn,ib,seg,docs,icons,svg}};\n})();\n"
    )


def make():
    root = proj / "components"
    entries = []
    for spec in specs:
        name = spec["name"]
        d = root / name
        props = spec["props"].replace("; ", ";\n  ")
        ret = "SVGSVGElement" if name in ("Icon", "Brand") else "HTMLElement"
        if name == "Joint":
            ret += " & {setProgress(v: number): void; animateTo(v: number, slow?: boolean): void; refresh(): void}"
        if name == "JoinedSurface":
            ret += ' & {joints: HTMLElement[];setAxis(axis:"x"|"y"): void; setLinked(active:boolean,slow?:boolean): void}'
        if name == "PullHandle":
            ret += " & {sync(active:boolean): void}"
        if name == "RelationPair":
            ret += ' & {setState(state:"apart"|"selected"|"linked", animate?: boolean, slow?: boolean): void}'
        if name == "ReferencePanel":
            ret += " & {setRelation(v:boolean, notify?:boolean, animate?:boolean, slow?:boolean):void; swap():void}"
        declaration = (
            "export interface "
            + name
            + "Props {\n"
            + ("  " + props if props else "")
            + "\n}\nexport declare function "
            + name
            + "(props: "
            + name
            + "Props): "
            + ret
            + ";\n"
        )
        entries.append('export * from "./' + name + "/" + name + '";')
        width = " width=" + str(spec["width"]) if spec["width"] else ""
        preview = (
            '<!-- @dsCard group="'
            + spec["group"]
            + '" height='
            + str(spec["height"])
            + width
            + ' subtitle="'
            + spec["title"]
            + '" -->\n<style>body{background-color:var(--canvas);--preview-image-fog:url("../../assets/Scenes/Fog.png");--preview-image-sea:url("../../assets/Scenes/Sea.png")}</style><div id="demo"></div><script>document.getElementById("demo").append(PaneSet.sample("'
            + name
            + '"))</script>\n'
        )
        put(d / (name + ".d.ts"), declaration)
        put(d / "preview.html", preview)
        put(d / "README.md", "# " + name + "\n\n" + spec["desc"] + "\n")
    put(
        root / "index.d.ts",
        "export as namespace PaneSet;\n"
        + "\n".join(entries)
        + "\nexport declare function sample(name:string): HTMLElement;\nexport declare const library: ReadonlyArray<{name:string;title:string;group:string;desc:string;props:string;height:number;width:number}>;\n",
    )
    put(root / "bundle.js", bundle())
    put(
        root / "bundle.css",
        getcss()
        + """
.ps .ps-demo-thumb{width:var(--space-240);max-width:100%}
.ps .ps-demo-thumb>.ps-frame{min-height:var(--space-160)}
.ps .ps-demo-order{min-width:min(100%,var(--tray-width))}
.ps.ps-samples .ps-layout-choose{max-width:var(--preview-width)}
.ps.ps-samples>.ps-relation{width:var(--preview-width)}
.ps.ps-samples>.ps-spine:not(.ps-relation,.ps-bar,.ps-stage-bar,.ps-reference){min-width:var(--space-128)}
.ps.ps-samples>.ps-drop{min-width:0}
.ps.ps-samples>.ps-output{max-width:var(--preview-width)}
.ps.ps-samples>.ps-stack{text-align:center}
.ps.ps-samples .ps-reference .ps-actions{display:flex}
.ps .ps-fog.ps-fog.ps-fog{background-image:var(--preview-image-fog,url("../assets/Scenes/Fog.png"));background-position:center;background-size:cover}
.ps .ps-sea.ps-sea.ps-sea{background-image:var(--preview-image-sea,url("../assets/Scenes/Sea.png"));background-position:center;background-size:cover}
""",
    )


def prototype_colors():
    aliases = {
        "ink": "fg",
        "soft": "fg-soft",
        "line": "hairline",
        "mid": "field-wash",
        "hover": "hover-wash",
        "accent": "accent",
        "on": "paper-0",
        "primary": "action",
        "base": "workspace",
        "paper": "surface",
        "rim": "window-rim",
        "inside": "canvas",
        "wash": "selected",
        "brand": "brand",
        "back": "backdrop",
        "tint": "zone-wash",
        "key": "hint-bg",
        "ink2": "fg-middle",
        "inverse": "on-action",
        "glow": "index-halo",
        "alert": "alert",
        "alert-wash": "alert-soft",
    }
    colors = resolve(json.loads(read(proj / "tokens.json")))["themes"]
    swatches = "".join(
        f"--sample-{index}:{colors[name]['color']['surface']};"
        for index, name in enumerate(("light", "paper", "dark"))
    )
    blocks = [":root{" + swatches + "}"]
    for mode, selector in (
        ("light", ":root"),
        ("paper", ':root[data-color="paper"]'),
        ("dark", ':root[data-color="night"]'),
    ):
        values = colors[mode]["color"]
        body = "".join(f"--{name}:{values[token]};" for name, token in aliases.items())
        blocks.append(
            selector
            + "{"
            + body
            + ("color-scheme:dark" if mode == "dark" else "")
            + "}"
        )
    return "\n".join(blocks)


def prototype(standalone):
    folder = w / "Prototype"

    def resource(path):
        if not path.is_file():
            raise FileNotFoundError(path)
        return uri(path) if standalone else path.relative_to(out).as_posix()

    data = {
        "workbench": None if standalone else "Workbench.html",
        "icons": json.loads(read(folder / "icons.json")),
        "apps": [resource(folder / f"{i}.svg") for i in range(6)],
        "win": resource(folder / "windows.png"),
        "fog": resource(assets / "Scenes/Fog.png"),
        "logo": re.sub(
            r'fill="#[0-9a-fA-F]+"',
            'fill="currentColor"',
            read(assets / "Identity/Mark-Primary.svg").strip(),
        ),
        "old": {
            k: resource(out / "Views/Windows" / f"{v}.png")
            for k, v in (
                ("settings", "Shortcuts"),
                ("overview", "Select"),
                ("drag", "Drop"),
            )
        },
    }
    licenses = ""
    if standalone:
        texts = [
            assets / "Licenses/OFL.txt",
            assets / "Licenses/OFL-Noto.txt",
            folder / "lucide-LICENSE.txt",
            folder / "vscode-icons-LICENSE.txt",
        ]
        licenses = (
            '<template id="licenses">'
            + html.escape("\n\n".join(map(read, texts)))
            + "</template>"
        )
    return (
        read(folder / "s.html")
        .replace("@sources@", "data: blob:" if standalone else "'self'")
        .replace("@licenses@", licenses)
        .replace("@colors@", prototype_colors())
        .replace("@inter@", resource(proj / "fonts/Inter.ttf"))
        .replace("@han@", resource(proj / "fonts/PaneSetHan.woff2"))
        .replace(
            "@styles@",
            "\n".join(
                read(folder / f"{name}.css")
                for name in ("overview", "more", "narrow", "review")
            ),
        )
        .replace("@assets@", js(data))
        .replace(
            "@scripts@",
            "\n".join(
                read(folder / f"{name}.js")
                for name in ("core", "overview", "drag", "more", "review", "events")
            ),
        )
    )


if options.standalone:
    put(options.standalone, prototype(True))
    print("单文件原型", options.standalone, "校验通过" if check else "已导出")
    raise SystemExit(0)

if not options.html_only:
    produce(check)
    put(proj / "tokens.css", make_tokens(json.loads(read(proj / "tokens.json"))))
    make()
put(out / "PaneSet.html", prototype(False))
c = proj / "components"
jslib = read(c / "bundle.js")
style = read(c / "bundle.css")
style = re.sub(r"\.ps \.ps-(fog|sea)\.ps-[^\n]+\n", "\n", style)
logo = out / "Logo"
cfg = {
    "horizontal": "Horizontal-Primary",
    "vertical": "Stacked-Primary",
    "mark": "Mark-Primary",
    "word": "Wordmark-Ink",
    "app": "App",
    "stack": "Stacked-Reverse",
}
logos = {
    n: re.sub(
        r' width="\d+" height="\d+"', "", read(logo / "SVG" / (f + ".svg")), count=1
    )
    for n, f in cfg.items()
}
for i in (16, 24, 32, 48, 64):
    logos["p" + str(i)] = uri(logo / "Mark" / ("dark-" + str(i) + ".png"))
shots = {
    theme: [
        uri(out / "Views/Windows" / f"{version}Shortcuts{suffix}.png")
        for version in ("", "Current/")
    ]
    for theme, suffix in (("light", ""), ("dark", "Dark"))
}
prefix = (
    "const SETTINGS_SHOTS="
    + js(shots)
    + ";\n"
    + "const LOGOS="
    + js(logos)
    + ";\nconst TOKENS="
    + read(proj / "tokens.json")
    + ";\n"
)
jsApp = read(w / "studio.js")
styleApp = read(w / "studio.css")
put(
    out / "Workbench.html",
    assemble(
        style + styleApp,
        jslib,
        "",
        prefix + jsApp,
        imgs=["Fog", "Sea"],
        title="PaneSet · 窗口关系",
    ),
)

print("组件", len(specs), "校验通过" if check else "已导出")
