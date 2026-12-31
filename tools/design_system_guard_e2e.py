from pathlib import Path
import json
import os
import shutil
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]
PROJECT = Path("designs/paneset-system/project")
UI = Path("crates/paneset-win-ui/src")


def run(root, error=None):
    check = subprocess.run(
        [sys.executable, "-B", "tools/design_system.py"],
        cwd=root,
        env=dict(os.environ, PYTHONUTF8="1"),
        text=True,
        encoding="utf8",
        capture_output=True,
    )
    if error is None:
        if check.returncode != 0:
            raise AssertionError((check.stderr, check.stdout))
    elif check.returncode == 0 or error not in check.stderr:
        raise AssertionError((error, check.returncode, check.stderr, check.stdout))


def verify(root):
    for folder in (PROJECT, UI):
        shutil.copytree(ROOT / folder, root / folder)
    (root / "tools").mkdir()
    for file in ("design_system.py", "design_preview.html"):
        shutil.copy(ROOT / "tools" / file, root / "tools")
    run(root)

    def reject(file, change, error):
        old = file.read_text(encoding="utf8")
        altered = change(old)
        if old == altered:
            raise AssertionError(file)
        file.write_text(altered, encoding="utf8")
        try:
            run(root, error)
        finally:
            file.write_text(old, encoding="utf8")
        print(file.name, error)

    p = root / PROJECT

    def color(value, name="paper-base", mode="light"):
        def replace(content):
            data = json.loads(content)
            next(c for c in data["color"]["tokens"] if c["name"] == name)["value"][
                mode
            ] = value
            return json.dumps(data)

        return replace

    def dimension(name, value):
        def replace(content):
            data = json.loads(content)
            token = next(
                t
                for group in ("size", "spacing", "controlSize", "controlSpacing")
                for t in data[group]["tokens"]
                if t["name"] == name
            )
            token["value"] = value
            return json.dumps(data)

        return replace

    for name, value, error in (
        ("segment-inset", "{space-3}", "编辑器需要实际尺寸"),
        ("button-height", "41px", "尺寸与"),
        ("segment-inset", "4px", "分段选项点击区"),
        ("layout-compact-height", "64px", "布局图标"),
        ("layout-caption-top", "24px", "布局图标"),
        ("display-compact-height", "58px", "显示器选择"),
        ("commit-dock-compact-height", "64px", "排布区高度"),
        ("key-height", "20px", "快捷键行高"),
        ("hotkey-row-min", "24px", "快捷键行高"),
        ("switch-inset", "4px", "开关滑块"),
        ("drag-label-inset", "10px", "拖动投放说明"),
        ("drag-template-height", "46px", "拖动模板"),
        ("drag-icon-top", {"light": "7px", "dark": "8px"}, "尺寸不能随主题变化"),
    ):
        reject(p / "tokens.json", dimension(name, value), error)
    for name, target, error in (
        ("segment-height", "size-34", "共用控件高度"),
        ("segment-padding-x", "size-14", "尺寸引用类型"),
        ("key-padding-x", "key-padding-x", "尺寸循环引用"),
        ("key-padding-x", "missing-space", "缺少尺寸"),
    ):

        def relink(raw):
            doc = json.loads(raw)
            doc["dimensionLinks"][name] = target
            return json.dumps(doc)

        reject(p / "native/contract.json", relink, error)
    reject(
        p / "native/contract.json",
        lambda s: s.replace('"segment-height",', "", 1),
        "Segmented 缺少尺寸",
    )
    reject(
        p / "components/bundle.css",
        lambda s: s.replace("--segment-inset", "--space-3", 1),
        "组件样式缺少尺寸",
    )
    reject(
        root / UI / "settings_window.rs",
        lambda s: s.replace("dim::SEGMENT_HEIGHT", "34.", 1),
        "原生控件缺少尺寸",
    )
    for value, error in (
        ("{canvas}", "循环引用"),
        ("{missing}", "缺少变量"),
        ("#24242a", "对比度"),
    ):
        reject(p / "tokens.json", color(value), error)
    for name, mode, value, error in (
        ("rail-fill", "light", "{badge-b}", "大面积背景"),
        ("stage-fill", "dark", "{dye-sun}", "大面积背景"),
        ("nav-active", "light", "{surface}", "统一选中状态"),
        ("tab-fill", "dark", "{sea-wash}", "统一选中状态"),
        ("tab-ink", "light", "{ink}", "统一选中状态"),
        ("tile-selected", "dark", "{border}", "统一选中状态"),
    ):
        reject(p / "tokens.json", color(value, name, mode), error)
    reject(
        p / "tokens.css",
        lambda s: s.replace("--time-layout:", "--time-layout: 1ms ", 1),
        "不一致",
    )
    for definition, error in (
        ("color:#badbad", "固定样式"),
        ("color:var(--missing)", "未登记变量"),
        ("border-radius:13px", "固定样式"),
        ("font:14px/2 sans-serif", "固定样式"),
        ("transition:all 123ms", "固定样式"),
        ("--ink:var(--canvas)", "禁止覆盖变量"),
    ):
        reject(
            p / "components/bundle.css",
            lambda s: s + "\n.ps-new{" + definition + ";}\n",
            error,
        )
    reject(
        root / UI / "state.rs",
        lambda s: s.replace("enum HitTarget {", "enum HitTarget {\n    NewControl,", 1),
        "HitTarget",
    )
    for text in (
        "let fill = Rgba::from_hex(0xABABAB, 1.0);",
        "let f = create_text_format(&factory, name, weight, 18.0, true);",
        "p.fill_rounded_rect(tile, 17., color);",
    ):
        reject(
            root / UI / "paper.rs",
            lambda s: s + "\nfn unregistered(){" + text + "}\n",
            "新增硬编码",
        )
    for source in ("controls.rs", "windows.rs", "tokens.rs", "PaneSetTokens.swift"):
        reject(p / "native" / source, lambda s: s + "\n\n", "已过期")
    run(root)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="paneset-contract-") as tmp:
        verify(Path(tmp))
