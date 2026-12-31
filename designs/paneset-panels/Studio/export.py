import json
import re
import sys
from pathlib import Path

root = Path(__file__).resolve().parent.parent
project = root / "System/project"


def read(path):
    return Path(path).read_text(encoding="utf-8")


def put(path, content, check=False):
    if check:
        if read(path) != content:
            raise ValueError(f"产物与源文件不符 {path.name}")
    else:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8", newline="\n")


def as_json(data):
    return json.dumps(data, ensure_ascii=False, indent=2)


def resolve(tokens):
    colors = {item["name"]: item["value"] for item in tokens["color"]["tokens"]}

    def get(name, theme, trail=()):
        if name in trail:
            raise ValueError(trail + (name,))
        value = colors[name][theme]
        if value.startswith("{"):
            return get(value[1:-1], theme, trail + (name,))
        if not re.fullmatch("#[A-Fa-f0-9]{6}(?:[A-Fa-f0-9]{2})?", value):
            raise ValueError(value)
        return value.upper()

    def group(t, k):
        return {
            item["name"]: (
                item["value"][t] if isinstance(item["value"], dict) else item["value"]
            )
            for item in tokens[k]["tokens"]
        }

    themes = {
        t: {
            "color": {name: get(name, t) for name in colors},
            "shadow": group(t, "shadow"),
        }
        for t in (item["id"] for item in tokens["color"]["themes"])
    }
    value = {
        k: group("light", k)
        for k in ("spacing", "size", "shape", "radius", "motion", "opacity")
    }
    value["type"] = {
        s["name"]: {
            "family": g["family"],
            **{
                k: s[k]
                for k in ("fontSize", "lineHeight", "fontWeight", "letterSpacing")
            },
        }
        for g in tokens["type"]["groups"]
        for s in g["styles"]
    }
    return dict(version=tokens["version"], themes=themes, common=value)


def luminance(s):
    def channel(v):
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4

    return sum(
        a * channel(int(s[i : i + 2], 16) / 255)
        for a, i in zip([0.2126, 0.7152, 0.0722], [1, 3, 5])
    )


def contrast(data):
    pairs = [
        (x, y, 4.5)
        for x in ("fg", "fg-soft", "fg-note")
        for y in ("canvas", "workspace", "settings-canvas", "surface", "surface-raised")
    ]
    pairs += [
        (x, y, 4.5)
        for x, y in [
            ("panel-ink", "panel-fill"),
            ("hint-fg", "hint-bg"),
            ("fg-middle", "surface"),
            ("fg-middle", "canvas"),
            ("phone-idle", "workspace"),
            ("accent", "surface"),
            ("brand", "canvas"),
            ("accent-fg", "accent"),
            ("on-action", "action"),
            ("index-fg", "index-bg"),
            ("aim-fg", "aim-bg"),
            ("selected-fg", "selected"),
            ("ok", "ok-soft"),
            ("warning", "warning-soft"),
            ("alert", "alert-soft"),
            ("stage-live", "surface"),
            ("stage-stop", "surface"),
            ("stage-idle", "surface"),
            ("preview-title", "preview-ui"),
            ("preview-title", "preview-sand"),
        ]
    ]
    pairs += [
        (x, y, 3)
        for x in ("edge", "focus", "tile-ring")
        for y in ("surface", "canvas", "workspace")
    ]
    checks = []
    for theme, dicts in data["themes"].items():
        colors = dicts["color"]
        if colors["joint-fill"] != colors["panel-fill"]:
            raise ValueError("接缝颜色与面板不一致")
        for a, b, threshold in pairs:
            l1, l2 = sorted((luminance(colors[a]), luminance(colors[b])))
            ratio = (l2 + 0.05) / (l1 + 0.05)
            checks.append(
                dict(
                    theme=theme,
                    fg=a,
                    bg=b,
                    ratio=round(ratio, 3),
                    minimum=threshold,
                    passed=ratio >= threshold,
                )
            )
    return checks


def dimensions(v):
    if isinstance(v, (float, int)):
        return float(v)
    if v.endswith("%"):
        return float(v[:-1]) / 100
    return float(v.removesuffix("px").removesuffix("ms").removesuffix("em"))


def rgba(value):
    h = value.lstrip("#")
    return "0x" + (h + "FF" if len(h) == 6 else h)


def export_native(data, lang):
    rust = lang == "rust"
    lines = []

    def add(s):
        lines.extend(s.strip("\n").splitlines())

    def variable(name, value, type_name):
        k = re.sub(r"([a-z])([A-Z])", r"\1-\2", name).replace("-", "_").upper()
        if rust:
            lines.append("    pub const " + k + ": " + type_name + " = " + value + ";")
        else:
            k = "".join(
                x if i == 0 else x.capitalize()
                for i, x in enumerate(k.lower().split("_"))
            )
            lines.append(
                "    public static let " + k + ": " + type_name + " = " + value
            )

    def section(name):
        add(
            "pub mod " + name + " {"
            if rust
            else "public enum " + name.capitalize() + " {"
        )

    def end():
        add("}\n")
        lines.append("")

    real = "f64" if rust else "Double"
    for theme, d in data["themes"].items():
        section(theme)
        for name, hex in d["color"].items():
            variable(name, rgba(hex), "u32" if rust else "UInt32")
        for name, s in d["shadow"].items():
            variable(name, json.dumps(s), "&str" if rust else "String")
        end()
    for group, values in data["common"].items():
        section("typography" if group == "type" else group)
        for k, v in values.items():
            if group == "type":
                a = [float(v[z]) for z in ("fontSize", "lineHeight", "fontWeight")] + [
                    dimensions(v["letterSpacing"])
                ]
                variable(
                    k,
                    as_json(a).replace("\n", "").replace("  ", ""),
                    "[f64; 4]" if rust else "[Double]",
                )
                variable(
                    k + "-family", json.dumps(v["family"]), "&str" if rust else "String"
                )
            elif k.startswith("ease-"):
                a = (
                    [0.0, 0.0, 1.0, 1.0]
                    if v == "linear"
                    else [float(n) for n in v[13:-1].split(",")]
                )
                variable(k, json.dumps(a), "[f64; 4]" if rust else "[Double]")
            else:
                variable(k, str(dimensions(v)), real)
        end()
    result = "\n".join(lines)
    if rust:
        return result
    return (
        "public enum PaneSetTokens {\n"
        + "\n".join("    " + line if line else "" for line in result.splitlines())
        + "\n}\n"
    )


def produce(check):
    raw = json.loads(read(project / "tokens.json"))
    data = resolve(raw)
    c = contrast(data)
    errors = [x for x in c if not x["passed"]]
    if errors:
        raise ValueError(errors)
    out = root / "Native"
    put(out / "resolved.json", as_json(data), check)
    put(out / "contrast.json", as_json(c), check)
    put(out / "paneset_tokens.rs", export_native(data, "rust"), check)
    put(out / "PaneSetTokens.swift", export_native(data, "swift"), check)
    print(
        "颜色组合",
        len(c),
        "最低对比度",
        min(i["ratio"] for i in c if i["minimum"] == 4.5),
        min(i["ratio"] for i in c if i["minimum"] == 3),
    )


if __name__ == "__main__":
    produce("--check" in sys.argv[1:])
