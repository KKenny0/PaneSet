from __future__ import annotations

import argparse
import base64
import json
import re
import subprocess
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PROJECT = ROOT / "designs/paneset-system/project"
NATIVE = PROJECT / "native"
UI = ROOT / "crates/paneset-win-ui/src"
LIB = PROJECT / "components"
MODES = ("light", "dark")


def read(path):
    return path.read_text(encoding="utf-8")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def unique(pairs):
    result = {}
    for name, value in pairs:
        require(name not in result, f"重复字段 {name}")
        result[name] = value
    return result


def load(path):
    return json.loads(read(path), object_pairs_hook=unique)


def same(actual, expected, name):
    missing = set(expected) - set(actual)
    extra = set(actual) - set(expected)
    require(
        not missing and not extra,
        f"{name} 缺少 {sorted(missing)}，多出 {sorted(extra)}",
    )


def alias(value):
    return (
        value[1:-1]
        if isinstance(value, str) and re.fullmatch(r"\{[\w-]+}", value)
        else None
    )


CONTROL_TYPES = {"controlSpacing": "spacing", "controlSize": "size"}


def tokens(data):
    values, kinds, styles = {}, {}, {}
    for category, group in data.items():
        kind = CONTROL_TYPES.get(category, category)
        entries = group.get("tokens", []) if isinstance(group, dict) else []
        if kind != "color":
            require(len(entries) <= 60, f"{category} 超过编辑器的 60 项上限")
        for token in entries:
            name, value = token["name"], token["value"]
            require(
                name not in values and re.fullmatch("[a-z][a-z0-9-]*", name),
                f"变量名有误 {name}",
            )
            if isinstance(value, dict):
                same(value, MODES, name)
            elif kind in ("color", "shadow"):
                raise ValueError(f"{name} 必须同时提供浅色和深色")
            require(token.get("usage", "").strip(), f"{name} 需要用途")
            kinds[name] = kind
            values[name] = value
    for family, font in data["type"]["families"].items():
        values["font-" + family] = font
    for group in data["type"]["groups"]:
        family = group["family"]
        for item in group["styles"]:
            name = item["name"]
            require(
                name not in styles and "font-" + family in values,
                f"文字样式有误 {name}",
            )
            size, height, weight = (
                item[k] for k in ["fontSize", "lineHeight", "fontWeight"]
            )
            require(
                pixels(size) * (0.9 if name == "cover" else 1) <= pixels(height)
                and 100 <= weight <= 900,
                f"文字行高或字重不合法 {name}",
            )
            styles[name] = (family, pixels(size), pixels(height), weight)
            values["text-" + name] = f"{weight} {size}/{height} var(--font-{family})"
    resolved = {}
    for mode in MODES:

        def resolve(name, seen=()):
            require(name in values, f"缺少变量 {name}，引用方 {seen}")
            require(name not in seen, f"循环引用 {' → '.join((*seen, name))}")
            v = values[name]
            v = v[mode] if isinstance(v, dict) else v
            ref = alias(v)
            if ref:
                return resolve(ref, (*seen, name))
            return str(v)

        resolved[mode] = {n: resolve(n) for n in values}
        for n, k in kinds.items():
            v = resolved[mode][n]
            if k == "color":
                require(
                    re.fullmatch(r"#[\da-fA-F]{6}([\da-fA-F]{2})?", v),
                    f"无效颜色 {mode}.{n}={v}",
                )
            elif k in {"radius", "spacing", "size", "breakpoint"}:
                pixels(v)
            elif k == "opacity":
                require(0 <= float(v) <= 1, f"无效不透明度 {n}")
            elif k == "motion" and n.startswith("time-"):
                require(re.fullmatch(r"\d+ms", v), f"无效时间 {n}")
    return values, kinds, styles, resolved


def pixels(v):
    require(re.fullmatch(r"\d+(?:\.\d+)?px", v), f"无效尺寸 {v}")
    return float(v[:-2])


def luminance(value):
    require(len(value) == 7, f"对比度需使用实色 {value}")

    def linear(n):
        v = int(value[n : n + 2], 16) / 255
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4

    return 0.2126 * linear(1) + 0.7152 * linear(3) + 0.0722 * linear(5)


def check_roles(values):
    surfaces = (
        "canvas",
        "surface",
        "surface-inset",
        "rail-fill",
        "menu-fill",
        "stage-fill",
        "card-first",
        "card-second",
        "pane-base",
    )
    roles = {
        "selection-fill": (
            "nav-active",
            "tab-fill",
            "toggle-picked",
            "control-selected",
            "drag-target",
        ),
        "selection-edge": ("tile-selected",),
        "selection-ink": ("tab-ink", "grip-hover"),
    }
    for mode in MODES:
        for name in surfaces:
            base = name
            while parent := alias(values[base][mode]):
                base = parent
            require(
                base in {"paper-base", "paper-panel", "paper-nest", "preview-fill"},
                f"{mode}.{name} 大面积背景必须引用中性色，当前为 {base}",
            )
        for role, names in roles.items():
            for name in names:
                require(
                    alias(values[name][mode]) == role,
                    f"{mode}.{name} 应引用统一选中状态 {role}",
                )


def linked_dimensions(data, contract, sync):
    groups = {}
    dimensions = {}
    for family in ("size", "spacing", *CONTROL_TYPES):
        for token in data[family]["tokens"]:
            name = token["name"]
            dimensions[name] = token
            groups[name] = CONTROL_TYPES.get(family, family)
    links = contract["dimensionLinks"]
    for name, ref in links.items():
        require(name in dimensions and ref in dimensions, f"缺少尺寸 {name} → {ref}")
        require(groups[ref] == groups[name], f"尺寸引用类型有误 {name} → {ref}")
        seen = {name}
        while ref in links:
            require(ref not in seen, f"尺寸循环引用 {name}")
            seen.add(ref)
            ref = links[ref]
        require(ref in dimensions, f"缺少尺寸 {name} → {ref}")
        expected = dimensions[ref]["value"]
        if sync:
            dimensions[name]["value"] = expected
        require(
            dimensions[name]["value"] == expected,
            f"{name} 尺寸与 {ref} 不一致，运行 --sync-dimensions",
        )


def check_dimensions(contract, values, kinds, styles, resolved):
    components = contract["components"]
    for name, kind in kinds.items():
        if kind not in {"spacing", "size", "radius"}:
            continue
        value = values[name]
        require(not isinstance(value, dict), f"尺寸不能随主题变化 {name}")
        require(not alias(value), f"编辑器需要实际尺寸 {name}")
        if kind != "radius" and not name.startswith(("space-", "size-")):
            require(
                any(name in c["tokens"] for c in components.values()),
                f"尺寸未登记组件 {name}",
            )
    for name in ("segment-height", "hotkey-height", "modifier-height"):
        require(
            contract["dimensionLinks"].get(name) == "control-height",
            f"{name} 应引用共用控件高度",
        )
    for component, roles in {
        "Segmented": (
            "segment-height",
            "segment-inset",
            "layout-height",
            "layout-compact-height",
        ),
        "Settings": ("segment-height", "segment-inset", "modifier-gap"),
        "DisplayPicker": ("segment-inset", "display-height", "display-compact-height"),
        "KeyEditor": ("hotkey-height", "hotkey-row-min", "hotkey-row-height"),
        "DropOverlay": (
            "drag-template-width",
            "drag-template-height",
            "drag-template-gap",
        ),
    }.items():
        for role in roles:
            require(
                role in components[component]["tokens"], f"{component} 缺少尺寸 {role}"
            )

    def dip(name):
        return pixels(resolved["light"][name])

    inset = 2 * dip("segment-inset")
    require(
        dip("segment-height") == dip("segment-hit-height") + inset
        and dip("segment-hit-height")
        >= styles["control"][2] + 2 * dip("segment-padding-y"),
        "分段选项点击区高度与内边距不符",
    )
    require(
        dip("layout-height") > dip("layout-compact-height") >= dip("segment-height")
        and dip("layout-icon-top") + dip("layout-icon-height")
        <= dip("layout-caption-top")
        and dip("layout-caption-top") + styles["detail"][2]
        <= dip("layout-height") - inset,
        "布局图标与文字位置不符",
    )
    for variant, pad, gap in (
        ("", "commit-inset", "commit-gap"),
        ("compact-", "inspector-compact-inset", "space-6"),
    ):
        require(
            dip(f"commit-dock-{variant}height") - 2 * dip(pad) - dip(gap)
            >= dip(f"commit-{variant}height") + dip("switch-height"),
            "排布区高度不足以容纳开关与按钮",
        )
    require(
        dip("display-height") > dip("display-compact-height")
        and dip("display-compact-height") - inset >= styles["detail"][2]
        and dip("display-detail-top") + dip("display-detail-height")
        <= dip("display-height") - inset,
        "显示器选择行高与文字位置不符",
    )
    require(
        dip("key-height") == styles["key"][2] + 2 * dip("key-padding-y")
        and dip("hotkey-row-min") - 2 * dip("hotkey-inset-min") >= dip("key-height")
        and dip("hotkey-height") <= dip("hotkey-row-height"),
        "快捷键行高与内边距不符",
    )
    require(
        dip("switch-height") == dip("switch-knob-size") + 2 * dip("switch-inset")
        and dip("switch-inline-width")
        == dip("switch-height") + dip("switch-knob-size"),
        "开关滑块与轨道尺寸不符",
    )
    require(
        dip("drag-label-height")
        == 2 * dip("drag-label-inset")
        + dip("drag-label-title-height")
        + styles["key"][2],
        "拖动投放说明行高与内边距不符",
    )
    require(
        dip("drag-icon-top") + dip("drag-icon-height") <= dip("drag-caption-top")
        and dip("drag-caption-top") + dip("drag-caption-height")
        <= dip("drag-template-height")
        and 2 * dip("drag-icon-inset") < dip("drag-template-width"),
        "拖动模板图标或文字越界",
    )


def check_contrast(pairs, resolved):
    for mode, colors in resolved.items():
        for group, threshold in (("text", 4.5), ("control", 3)):
            checked = []
            for a, b in pairs[group]:
                x, y = sorted((luminance(colors[a]), luminance(colors[b])))
                ratio = (y + 0.05) / (x + 0.05)
                require(
                    ratio >= threshold,
                    f"{mode} {a}/{b} 对比度 {ratio:.2f} < {threshold}",
                )
                checked.append(ratio)
            print(f"{mode} {group} · {len(checked)} 组，最低 {min(checked):.2f}∶1")


def css_code(data, values):
    lines = ["/* PaneSet — generated from tokens.json */"]
    usage = {
        t["name"]: t["usage"]
        for group in data.values()
        if isinstance(group, dict)
        for t in group.get("tokens", [])
    }
    for group in data["type"]["groups"]:
        for style in group["styles"]:
            usage["text-" + style["name"]] = style["usage"]
    for selector, mode in (
        (':root, [data-theme="light"]', "light"),
        ('[data-theme="dark"]', "dark"),
        (":root", None),
    ):
        lines.append(selector + " {")
        for name, value in values.items():
            if isinstance(value, dict) != bool(mode):
                continue
            if (
                mode == "dark"
                and value["light"] == value["dark"]
                and not alias(value["light"])
            ):
                continue
            v = value[mode] if mode else value
            if ref := alias(v):
                v = f"var(--{ref})"
            note = f" /* {usage[name]} */" if mode != "dark" and name in usage else ""
            lines.append(f"  --{name}: {v};{note}")
        lines.append("}")
    for group in data["type"]["groups"]:
        for style in group["styles"]:
            lines.extend(
                [
                    f".{style['name']} {{",
                    f"  font-family: var(--font-{group['family']});",
                    f"  font-size: {style['fontSize']};",
                    f"  line-height: {style['lineHeight']};",
                    f"  font-weight: {style['fontWeight']};",
                    "  letter-spacing: 0;",
                    "}",
                ]
            )
    return "\n".join(lines) + "\n"


def check_css(values, kinds):
    css = read(LIB / "bundle.css")
    for selector, roles in {
        ".ps-segment": ("segment-inset", "segment-gap"),
        ".ps-choice": ("segment-hit-height", "segment-padding-x", "segment-padding-y"),
        ".ps-stacked .ps-choice": (
            "layout-padding-x",
            "layout-padding-y",
            "layout-icon-gap",
        ),
        ".ps-switch": ("switch-height", "switch-inset"),
        ".ps-chord > span": ("key-height", "key-padding-x"),
        ".ps-modifiers": ("modifier-gap",),
    }.items():
        body = re.search(rf"^{re.escape(selector)}\s*\{{([^}}]+)\}}", css, re.M)
        for role in roles:
            require(
                body and f"var(--{role})" in body[1],
                f"{selector} 组件样式缺少尺寸 {role}",
            )
    fragments = [(LIB / "bundle.css", css)]
    for preview in [*LIB.glob("*/preview.html"), ROOT / "tools/design_preview.html"]:
        html = read(preview)
        fragments.extend(
            (preview, body)
            for body in re.findall(r"<style[^>]*>(.*?)</style>", html, re.S)
        )
        require(not re.search(r"(?i)\bstyle\s*=", html), f"{preview} 请使用组件样式")
    query = r"@(?:container window\s*\(\s*width\s*<|media\s*\(\s*max-width\s*:)\s*(\d+px)\s*\)"
    breaks = Counter(
        b for _, fragment in fragments for b in re.findall(query, fragment)
    )
    require(
        breaks == Counter(v for k, v in values.items() if kinds.get(k) == "breakpoint"),
        "响应式断点与变量表不一致",
    )
    bindings = set(values) | {
        "slot",
        "panel-opacity",
        "cols",
        "rows",
        "leading",
    }
    for path, raw in fragments:
        source = re.sub(query, "", re.sub(r"/\*.*?\*/", "", raw, flags=re.S))
        for match in re.finditer(r"var\(--([\w-]+)", source):
            require(match[1] in bindings, f"{path.name} 未登记变量 {match[1]}")
        for name in re.findall(r"--([\w-]+)\s*:", source):
            require(name not in values, f"{path.name} 禁止覆盖变量 {name}")
        for m in re.finditer(
            r"(?i)#[\da-f]{3,8}\b|\b(?:rgb|hsl|lab|lch|oklab|oklch)a?\(|(?:\d|\.)+(?:px|pt|ms|s)\b",
            source,
        ):
            line = source.count("\n", 0, m.start()) + 1
            raise ValueError(f"{path.name} 第 {line} 行存在固定样式 {m[0]}，请引用变量")
        for prop, v in re.findall(r"(?:^|[;{])\s*([\w-]+)\s*:\s*([^;{}]+)", source):
            if prop in {
                "font",
                "font-family",
                "font-weight",
                "font-size",
                "line-height",
                "transition",
                "animation",
                "animation-duration",
                "box-shadow",
                "border-radius",
                "color",
                "fill",
                "stroke",
                "background-color",
                "background",
                "outline-color",
                "border-color",
            }:
                require(
                    "var(--" in v
                    or v.strip().lower().removesuffix(" !important")
                    in {
                        "inherit",
                        "none",
                        "currentcolor",
                        "transparent",
                        "buttontext",
                        "highlight",
                        "0",
                        "50%",
                        "100%",
                        "initial",
                        "normal",
                    },
                    f"{path.name} {prop} 未引用变量 {v}",
                )


def rust_members(module, kind, name):
    code = read(UI / (module + ".rs"))
    body = re.search(rf"\b{kind}\s+{name}\s*\{{(.*?)^\}}", code, re.S | re.M)
    require(body, f"找不到 {name}")
    return re.findall(r"^\s*(?:pub\s+)?(\w+)\b", body[1], re.M)


def check_components(contract, values, kinds, styles):
    items = contract["components"]
    js = read(LIB / "bundle.js")
    start = re.match(r"/\* @ds-bundle: (.+?) \*/", js)
    require(start, "缺少组件索引")
    names = [item["name"] for item in json.loads(start[1])["components"]]
    same(items, names, "组件注册")
    same(
        [p.parent.name for p in LIB.glob("*/preview.html")],
        names + ["Cover"],
        "组件样例",
    )
    same(
        [i["name"] for i in load(PROJECT / "manifest.json")["components"]],
        names,
        "组件清单",
    )
    require(
        not re.search(
            r"(?i)</script|<!--|\b(?:fetch|eval)\s*\(|\b(?:websocket|xmlhttprequest)\b",
            js,
        ),
        "组件脚本不允许访问网络或动态加载",
    )
    require(
        not re.search(
            r"(?i)#[a-f\d]{3,8}\b|\.style\.(?:color|backgroundColor|borderRadius|font|fontSize)\s*=",
            js,
        ),
        "脚本含直接样式",
    )
    actions = []
    for name, component in items.items():
        folder = LIB / name
        require(component["states"] and component["tokens"], f"缺少状态或样式 {name}")
        require(
            name in read(LIB / "index.d.ts")
            and f"interface {name}Props" in read(folder / (name + ".d.ts")),
            f"缺少类型 {name}",
        )
        require(
            f"P.{name}(" in read(folder / "preview.html") and f"function {name}(" in js,
            f"缺少 {name} 的实现或真实组件样例",
        )
        require(
            (PROJECT / "api/components" / (name + ".md")).exists(),
            f"缺少 {name} 调用接口",
        )
        for k in component["tokens"]:
            require(k in values, f"组件 {name} 依赖未知变量 {k}")
        actions.extend(component["actions"])
    same(actions, rust_members("state", "enum", "HitTarget"), "HitTarget")
    require(len(actions) == len(set(actions)), "交互入口对应多个组件")
    same(
        contract["palette"],
        set(rust_members("theme", "struct", "Palette")) - {"mode", "transparency"},
        "Palette",
    )
    same(contract["typeStyles"], rust_members("d2d", "enum", "TextStyle"), "TextStyle")
    same(contract["track"], rust_members("motion", "enum", "Track"), "Track")
    require(
        set(contract["paperStyles"]) <= set(contract["typeStyles"]),
        "未登记的原生文字样式",
    )
    for kind, section in (("color", "palette"), ("motion", "track")):
        for name, token in contract[section].items():
            require(
                kinds.get(token) == kind, f"原生接口 {name} 缺少 {kind} 变量 {token}"
            )
    for name, token in contract["typeStyles"].items():
        require(token in styles, f"原生接口 {name} 缺少文字样式 {token}")
    subprocess.run(["node", "--check", str(LIB / "bundle.js")], check=True)
    print(
        f"{len(values)} 个 CSS 变量，{len(names)} 个组件，{len(actions)} 个 Windows 操作"
    )


def legacy_styles():
    patterns = {
        "color": r"\b(?:Rgba::from_hex|Color::from_rgb|D2D1::ColorF)\s*\([^()]*\)",
        "paint": r"\b(?:Rgba|D2D1_COLOR_F|D3DCOLORVALUE)\s*\{[^{}]*\}",
        "font": r'\b(?:create_text_format|CreateTextFormat)\s*\([^()]*\)|\b(?:ui|mono)_font\s*=\s*w!\("[^"]+"\)',
        "radius": r"\b\w*RADIUS\w*\s*:\s*f32\s*=\s*\d+\.?\d*|\b(?:fill|stroke)_rounded_rect\(\s*(?:[^(),]|\([^()]*\))*,\s*(\d+\.?\d*)\s*,",
        "duration": r"\bTrack::[^=\n]*=>\s*\d+\.?\d*|^\s*_\s*=>\s*\d+\.(?=,)",
    }
    result = {}
    for file in sorted(UI.rglob("*.rs")):
        text = read(file).split("#[cfg(test)]\nmod tests")[0]
        for label, regex in patterns.items():
            if label == "duration" and file.name != "motion.rs":
                continue
            matches = Counter()
            for m in re.finditer(regex, text, re.M):
                v = m[1] if m.lastindex else m[0]
                if label == "paint" and not re.search(r":\s*[\d.]", v):
                    continue
                key = re.sub(r"\s+", "", v)
                matches[key] += 1
            if matches:
                result[file.relative_to(UI).as_posix() + " / " + label] = dict(
                    sorted(matches.items())
                )
    return result


def check_native():
    for module, roles in {
        "layout_box": (
            "segment-inset",
            "switch-height",
            "drag-template-gap",
            "drag-template-height",
        ),
        "hud_overview": (
            "segment-height",
            "layout-height",
            "layout-compact-height",
            "layout-caption-top",
        ),
        "settings_window": ("segment-height", "hotkey-height", "modifier-gap"),
        "paper": ("key-height", "setting-line-gap"),
        "drag_overlay": ("drag-icon-height", "drag-caption-top"),
    }.items():
        source = read(UI / f"{module}.rs").split("#[cfg(test)]\nmod tests")[0]
        for role in roles:
            symbol = role.upper().replace("-", "_")
            require(
                re.search(rf"\b{symbol}\b", source), f"{module} 原生控件缺少尺寸 {role}"
            )

    legacy = load(NATIVE / "windows-c5.json")
    for file, observed in legacy_styles().items():
        new = Counter(observed) - Counter(legacy.get(file, {}))
        require(not new, f"{file} 新增硬编码 {dict(new)}，改用原生设计变量")


def camel(n):
    head, *tail = n.split("-")
    return head + "".join(s.capitalize() for s in tail)


def native_windows(contract):
    def ref(token):
        return "tokens::" + token.upper().replace("-", "_")

    def variant(tag):
        return tag + ("(_)" if tag in payloads else "")

    tracks = read(UI / "motion.rs")
    body = re.search(r"pub enum Track\s*\{(.*?)^\}", tracks, re.S | re.M)
    require(body, "缺少动效轨道")
    payloads = set(re.findall(r"^\s*(\w+)\s*\(", body[1], re.M))
    code = [
        "use super::tokens;",
        "use crate::theme::{BackdropKind, Palette, Rgba, ThemeMode};",
        "",
        "pub const fn rgba(pair: tokens::ThemePair, mode: ThemeMode) -> Rgba {",
        "    let value = match mode {",
        "        ThemeMode::Light => pair[0],",
        "        ThemeMode::Dark => pair[1],",
        "    };",
        "    Rgba::from_hex(value >> 8, (value & 255) as f32 / 255.)",
        "}",
        "",
        "pub fn palette(mode: ThemeMode, transparency: Option<u8>, backdrop: BackdropKind) -> Palette {",
        "    for_mode(mode).with_transparency(transparency, backdrop)",
        "}",
        "",
        "pub const fn for_mode(mode: ThemeMode) -> Palette {",
        "    let mut p = match mode {",
        "        ThemeMode::Dark => Palette::obsidian(),",
        "        ThemeMode::Light => Palette::alabaster(),",
        "    };",
        *[
            f"    p.{key} = rgba({ref(value)}, mode);"
            for key, value in contract["palette"].items()
        ],
        "    p",
        "}",
        "",
        "#[cfg(windows)]",
        "pub const fn typography(style: crate::d2d::TextStyle) -> tokens::TextStyle {",
        "    use crate::d2d::TextStyle;",
        "    match style {",
        *[
            (
                '        #[cfg(feature = "paper-ui")]\n'
                if key in contract["paperStyles"]
                else ""
            )
            + f"        TextStyle::{key} => {ref('text-' + value)},"
            for key, value in contract["typeStyles"].items()
        ],
        "    }",
        "}",
        "",
        "#[cfg(windows)]",
        "pub const fn duration_ms(track: crate::motion::Track, reduced: bool) -> u64 {",
        "    use crate::motion::Track;",
        "    if reduced {",
        "        return tokens::TIME_STILL_MS;",
        "    }",
        "    match track {",
        *[
            f"        Track::{variant(key)} => {ref(value + '-ms')},"
            for key, value in contract["track"].items()
        ],
        "    }",
        "}",
    ]
    return "\n".join(code) + "\n"


def native_code(kinds, styles, by_mode, contract):
    controls = []
    rust = [
        'include!("controls.rs");',
        "pub type ThemePair = [u32; 2];",
        "pub type TextStyle = (&'static str, f32, f32, u16);",
        "pub type Shadow = (f32, f32, f32, u32);",
    ]
    swift = [
        "public enum PaneSetTokens {",
        "    public typealias ThemePair = (light: UInt32, dark: UInt32)",
        "    public typealias TextStyle = (family: String, size: Double, lineHeight: Double, weight: Int)",
        "    public typealias Shadow = (x: Double, y: Double, blur: Double, rgba: UInt32)",
    ]

    def emit(name, r_type, r_value, s_type, s_value):
        output = controls if kinds.get(name) in {"size", "spacing", "radius"} else rust
        output.append(
            f"pub const {name.upper().replace('-', '_')}: {r_type} = {r_value};"
        )
        swift.append(f"    public static let {camel(name)}: {s_type} = {s_value}")

    def rgba(v):
        return "0x" + (v[1:] + ("ff" if len(v) == 7 else "")).upper()

    def shadows(v):
        parts = []
        for layer in v.split(","):
            x, y, b, color = layer.strip().split()
            geometry = ", ".join(str(float(z.removesuffix("px"))) for z in [x, y, b])
            parts.append(f"({geometry}, {rgba(color)})")
        return "[" + ", ".join(parts) + "]"

    for n, kind in kinds.items():
        v = by_mode["light"][n]
        if kind == "color":
            light, dark = (rgba(by_mode[m][n]) for m in MODES)
            emit(
                n, "ThemePair", f"[{light}, {dark}]", "ThemePair", f"({light}, {dark})"
            )
        elif kind == "shadow":
            light, dark = (shadows(by_mode[m][n]) for m in MODES)
            emit(
                n,
                "(&[Shadow], &[Shadow])",
                f"(&{light}, &{dark})",
                "(light: [Shadow], dark: [Shadow])",
                f"({light}, {dark})",
            )
        elif n.startswith("time-"):
            emit(n + "-ms", "u64", v[:-2], "Int", v[:-2])
        elif n.startswith("ease-"):
            require(
                re.fullmatch(r"cubic-bezier\(\s*(?:[\d.]+,\s*){3}[\d.]+\s*\)", v),
                f"无效动效曲线 {n}",
            )
            curve = str([float(x) for x in v[v.index("(") + 1 : -1].split(",")])
            emit(n, "[f32; 4]", curve, "[Double]", curve)
        else:
            number = str(float(v.removesuffix("px")))
            emit(n, "f32", number, "Double", number)
    for k, v in by_mode["light"].items():
        if k.startswith("font-"):
            stack = [face.strip().strip('"') for face in v.split(",")]
            require(all(stack), f"未指定字体 {k}")
            fonts = json.dumps(stack, ensure_ascii=False)
            emit(k, "&[&str]", "&" + fonts, "[String]", fonts)
    for n, (family, size, height, weight) in styles.items():
        style = f'("{family}", {size}, {height}, {weight})'
        emit("text-" + n, "TextStyle", style, "TextStyle", style)
    swift.append("}")
    return {
        "controls.rs": "\n".join(controls) + "\n",
        "tokens.rs": "\n".join(rust) + "\n",
        "windows.rs": native_windows(contract),
        "PaneSetTokens.swift": "\n".join(swift) + "\n",
    }


def offline_preview(dest, data, contract, resolved):
    component_data = {}
    samples = []
    for name, component in contract["components"].items():
        folder = LIB / name
        preview = read(folder / "preview.html")
        label = re.search(r'subtitle="([^"]+)"', preview)[1]
        description = read(folder / "README.md").split("\n\n", 1)[1].strip()
        component_data[name] = {"label": label, "description": description, **component}
        expression = re.search(
            r"const items\s*=\s*(.*?);\s*document\.querySelector", preview, re.S
        )
        require(
            expression and "</script" not in expression[1].lower(),
            f"{name} 缺少可复用的状态样例",
        )
        samples.append(name + ":P=>(" + expression[1] + ")")

    def encode(value):
        return json.dumps(value, separators=(",", ":"), ensure_ascii=False).replace(
            "<", r"\u003c"
        )

    assets = {}
    for path in (PROJECT / "assets").rglob("*"):
        if path.parent.name == "Icons" or path.suffix not in {".png", ".svg"}:
            continue
        kind = "image/png" if path.suffix == ".png" else "image/svg+xml"
        key = path.relative_to(PROJECT / "assets").as_posix()
        assets[key] = f"data:{kind};base64," + base64.b64encode(
            path.read_bytes()
        ).decode("ascii")
    blocks = {
        "TOKENS": read(PROJECT / "tokens.css"),
        "STYLES": read(LIB / "bundle.css"),
        "ASSETS": encode(assets),
        "LIBRARY": read(LIB / "bundle.js"),
        "DATA": encode(
            {"tokens": data, "resolved": resolved, "components": component_data}
        ),
        "SAMPLES": "{" + ",\n".join(samples) + "}",
    }
    skeleton = read(ROOT / "tools/design_preview.html")
    target = r"/\* PANESET_(\w+) \*/(?:\s*\{\})?"
    same(re.findall(target, skeleton), blocks, "预览模板")
    for key, v in blocks.items():
        require(
            not re.search(r"</(?:script|style)", v, re.I),
            f"预览块中包含非法结束标签 {key}",
        )
    page = re.sub(target, lambda m: blocks[m[1]], skeleton)
    dest.parent.mkdir(exist_ok=True, parents=True)
    dest.write_text(page, encoding="utf-8", newline="\n")
    print(dest)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "--generate-native", action="store_true", help="重新生成 Rust 与 Swift 常量"
    )
    ap.add_argument("--generate-css", action="store_true", help="重新生成 tokens.css")
    ap.add_argument("--preview", type=Path, help="输出单文件离线预览")
    ap.add_argument(
        "--sync-dimensions",
        action="store_true",
        help="将共用尺寸同步到编辑器的控件变量",
    )
    args = ap.parse_args()
    data, contract = load(PROJECT / "tokens.json"), load(NATIVE / "contract.json")
    if args.sync_dimensions:
        linked_dimensions(data, contract, True)
    values, kinds, styles, resolved = tokens(data)
    check_roles(values)
    check_dimensions(contract, values, kinds, styles, resolved)
    linked_dimensions(data, contract, False)
    if args.sync_dimensions and data != load(PROJECT / "tokens.json"):
        (PROJECT / "tokens.json").write_text(
            json.dumps(data, ensure_ascii=False, indent=2) + "\n",
            encoding="utf8",
            newline="\n",
        )
    check_contrast(contract["contrast"], resolved)
    css = css_code(data, values)
    css_path = PROJECT / "tokens.css"
    if args.generate_css and (not css_path.exists() or read(css_path) != css):
        css_path.write_text(css, encoding="utf8", newline="\n")
    require(
        read(css_path) == css,
        "tokens.css 与 tokens.json 不一致，运行 python tools/design_system.py --generate-css",
    )
    check_css(values, kinds)
    check_components(contract, values, kinds, styles)
    check_native()
    for file, source in native_code(kinds, styles, resolved, contract).items():
        dest = NATIVE / file
        if args.generate_native:
            dest.write_text(source, encoding="utf8", newline="\n")
        require(
            dest.exists() and read(dest) == source,
            f"{file} 已过期，运行 python tools/design_system.py --generate-native",
        )
    if args.preview:
        for group, kind in CONTROL_TYPES.items():
            data[kind]["tokens"].extend(data.pop(group)["tokens"])
        offline_preview(args.preview, data, contract, resolved)
    print("设计系统检查通过")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, OSError, subprocess.CalledProcessError) as e:
        raise SystemExit(f"设计系统检查失败 · {e}")
