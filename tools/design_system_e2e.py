from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright

ROOT = Path(__file__).resolve().parents[1]
PROJECT = ROOT / "designs/paneset-system/project"
NAMES = list(
    json.loads((PROJECT / "native/contract.json").read_text(encoding="utf8"))[
        "components"
    ]
)
SCREENS = ("overview", "settings", "group", "stage", "tray", "library", "tokens")


def key(p, k):
    return p.locator(f'[data-key="{k}"]')


def open_page(p, url, name, theme="light"):
    p.goto(url + f"?theme={theme}#{name}")
    p.locator("#scene > *").first.wait_for()
    p.evaluate("document.fonts.ready")
    expect(p.locator("html")).to_have_attribute("data-theme", theme)


def verify_page(p, where):
    failures = p.evaluate("""() => {
      const errors=[];
      for(const img of document.images) if(!img.complete||img.naturalWidth===0)errors.push("图片加载失败 "+img.className)
      for(const node of document.querySelectorAll('button,input,.ps-key,.ps-message,.ps-stage,.ps-hud,.ps-settings,.ps-setting-copy,.ps-titlebar,.ps-rail,.ps-ordinal,.ps-slider,.ps-stack,.ps-footer,.ps-actions,.ps-segment,.ps-entry,.ps-display,.ps-toast,.ps-drop-line,.ps-window-copy,.ps-toolbar,.ps-range,.ps-field,.ps-pane-index,.ps-stage-name,.ps-toast-copy,.token-value,.ps-setting-row,.ps-navigation,.ps-row-label,.ps-stage-head,.ps-display,.ps-footer,.ps-order,.ps-workbench,.ps-settings-title,.ps-content,.ps-keybind,.ps-body,.ps-overview-main')) {
        if(!node.getClientRects().length)continue;
        if(node.matches("button,input") && !node.getAttribute('aria-label') && !node.innerText.trim())errors.push("缺少名称 "+node.className)
        if(node.matches('.ps-query,.ps-range,.window-name'))continue;
        const o=getComputedStyle(node)
        if(node.scrollWidth > node.clientWidth+2 && !["auto","scroll"].includes(o.overflowX))errors.push([node.className,node.scrollWidth,node.clientWidth])
        if(node.scrollHeight > node.clientHeight+2 && !["auto","scroll"].includes(o.overflowY))errors.push([node.className,node.scrollHeight,node.clientHeight])
      }
      if (document.documentElement.scrollWidth>innerWidth+1)errors.push('页面溢出 '+document.documentElement.scrollWidth)
      return errors
    }""")
    assert not failures, (where, failures[:6])


def get_overlaps(p):
    return p.evaluate("""() => {
      const tip=document.querySelector(".ps-ratio").getBoundingClientRect();
      return Array.from(document.querySelectorAll(".ps-split .ps-pane-index")).filter(n => {
         const r=n.getBoundingClientRect()
         return r.left<tip.right && r.right>tip.left && r.top<tip.bottom && r.bottom>tip.top
      }).map(n=>n.textContent)
    }""")


def move(p, locator, dx, dy=0, abort=False):
    b = locator.bounding_box()
    x, y = b["x"] + b["width"] / 2, b["y"] + b["height"] / 2
    p.mouse.move(x, y)
    p.mouse.down()
    p.mouse.move(x + dx, y + dy, steps=7)
    if abort:
        p.keyboard.press("Escape")
    p.mouse.up()


def check_overview(p, url):
    open_page(p, url, "overview")
    expect(p.locator(".ps-tile")).to_have_count(6)
    expect(p.locator(".ps-tile[aria-pressed=true]")).to_have_count(1)
    expect(key(p, "tile0").locator(".ps-ordinal")).to_have_text("1")
    expect(key(p, "arrange")).to_be_disabled()
    p.keyboard.press("w")
    expect(key(p, "tile1").locator(".ps-ordinal")).to_have_text("2")
    key(p, "tile0").focus()
    p.keyboard.press("ArrowRight")
    expect(key(p, "tile1")).to_be_focused()
    p.keyboard.press("Space")
    expect(key(p, "arrange")).to_be_disabled()
    p.keyboard.press("Space")
    expect(key(p, "arrange")).to_be_enabled()
    key(p, "rotate").click()
    expect(key(p, "tile0").locator(".ps-ordinal")).to_have_text("2")
    key(p, "item0").press("Alt+ArrowUp")
    expect(key(p, "item0")).to_be_focused()
    expect(key(p, "tile0").locator(".ps-ordinal")).to_have_text("1")
    key(p, "remove0").click()
    expect(key(p, "tile0")).to_have_attribute("aria-pressed", "false")
    key(p, "quick3").click()
    expect(p.locator(".ps-order li")).to_have_count(3)
    for i in range(4):
        key(p, "layout" + str(i)).click()
        expect(key(p, "layout" + str(i))).to_have_attribute("aria-checked", "true")
        panes = p.locator(".ps-preview .ps-pane").evaluate_all(
            "els => els.map(el => el.getBoundingClientRect().toJSON())"
        )
        assert len(panes) == 3
        first, second, third = panes
        if i in (0, 1):
            assert max(s["top"] for s in panes) - min(s["top"] for s in panes) < 1
            widths = [s["width"] for s in panes]
            assert max(widths) - min(widths) < 1
        elif i == 2:
            assert abs(first["width"] - 2 * second["width"]) < 1
            assert second["left"] == third["left"] and second["bottom"] < third["top"]
            assert first["top"] == second["top"] and first["bottom"] == third["bottom"]
        else:
            assert first["top"] == second["top"] and first["left"] == third["left"]
            assert first["bottom"] < third["top"]
    key(p, "display0").press("ArrowRight")
    expect(key(p, "display1")).to_have_attribute("aria-checked", "true")
    key(p, "scope1").click()
    expect(p.locator(".ps-tile")).to_have_count(3)
    key(p, "scope0").click()
    p.keyboard.press("Control+f")
    q = key(p, "find")
    expect(q).to_be_focused()
    q.fill("Excel")
    expect(p.locator(".ps-tile")).to_have_count(1)
    q.fill("找不到的文件")
    expect(p.locator(".ps-empty")).to_be_visible()
    p.locator(".ps-empty button").click()
    expect(q).to_be_focused()
    expect(q).to_have_value("")
    q.fill("找不到的文件")
    q.press("Escape")
    expect(p.locator(".ps-tile")).to_have_count(6)
    key(p, "quick2").click()
    key(p, "linked").click()
    key(p, "tile0").press("Enter")
    expect(p.locator(".ps-toast")).to_contain_text("副屏幕")
    p.locator(".ps-toast [data-key=undo]").click()
    expect(p.locator(".ps-hud")).to_be_visible()


def check_keyboard(p, url):
    open_page(p, url, "overview")
    tiles = p.locator(".ps-tile")
    letters = tiles.locator("kbd")
    order = p.locator(".ps-order li")
    expect(letters).to_have_text(list("QWEASD"))
    hint = p.locator(".ps-hints")
    expect(hint).to_contain_text("按住查看快捷键")
    p.keyboard.down("Alt")
    expect(hint.locator("kbd")).to_have_text(["L", "M", "G", "S", "↑↓", "0–3"])
    expect(hint).to_contain_text("自动 / 等宽 / 主辅 / 网格")
    p.keyboard.up("Alt")
    expect(hint).to_contain_text("按住查看快捷键")
    initial = tiles.locator(".ps-title").all_text_contents()
    p.keyboard.press("w")
    p.keyboard.press("s")
    expect(key(p, "tile4").locator(".ps-ordinal")).to_have_text("3")
    p.keyboard.press("Alt+ArrowUp")
    expect(key(p, "tile4").locator(".ps-ordinal")).to_have_text("2")
    p.keyboard.press("Alt+ArrowDown")
    p.keyboard.press("Alt+s")
    expect(key(p, "tile1").locator(".ps-ordinal")).to_have_text("1")
    expect(key(p, "tile4").locator(".ps-ordinal")).to_have_text("2")
    expect(key(p, "tile0").locator(".ps-ordinal")).to_have_text("3")
    assert tiles.locator(".ps-title").all_text_contents() == initial
    for i in (1, 3, 0, 2):
        p.keyboard.press(f"Alt+{i}")
        expect(key(p, f"layout{i}")).to_have_attribute("aria-checked", "true")
    p.keyboard.press("Alt+g")
    expect(key(p, "linked")).to_have_attribute("aria-checked", "true")
    p.keyboard.press("Alt+l")
    expect(letters).to_have_text(list("QWE"))
    p.keyboard.press("Alt+m")
    expect(key(p, "display1")).to_have_attribute("aria-checked", "true")
    expect(tiles).to_have_count(3)
    expect(tiles.locator(".ps-ordinal")).to_have_count(0)
    expect(order).to_have_count(3)
    p.keyboard.press("Control+Enter")
    expect(order).to_have_count(3)
    expect(p.locator(".ps-toast")).to_have_count(0)
    p.keyboard.press("Enter")
    expect(p.locator(".ps-toast")).to_contain_text("副屏幕")
    expect(p.locator(".ps-toolbar")).to_be_visible()
    expect(p.locator(".workbench .window-name")).to_have_text(
        ["Microsoft Excel", "Microsoft Word", "Google Chrome"]
    )

    p.locator(".ps-toast [data-key=undo]").click()
    expect(letters).to_have_text(list("QWEASD"))
    expect(order).to_have_count(1)
    p.keyboard.press("w")
    expect(order).to_have_count(2)
    p.keyboard.press("w")
    p.keyboard.press("Control+Enter")
    expect(order).to_have_count(1)
    expect(key(p, "arrange")).to_be_disabled()
    p.keyboard.press("Control+f")
    q = key(p, "find")
    expect(q).to_be_focused()
    expect(hint).to_contain_text("勾选后继续")
    expect(letters).to_have_count(0)
    p.keyboard.press("Shift+Enter")
    expect(order).to_have_count(1)
    for i, term in enumerate(("excel", "word"), 2):
        p.keyboard.type(term)
        expect(q).to_have_value(term)
        expect(tiles).to_have_count(1)
        p.keyboard.press("Shift+Enter")
        expect(q).to_be_focused()
        expect(q).to_have_value("")
        expect(letters).to_have_count(0)
        expect(order).to_have_count(i)
    q.fill("海报")
    p.keyboard.press("ArrowDown")
    expect(key(p, "arrange")).to_be_disabled()
    p.keyboard.press("Enter")
    expect(order).to_have_count(3)
    expect(p.locator(".ps-toast")).to_have_count(0)
    p.keyboard.press("Control+f")
    q.fill("无匹配窗口")
    p.keyboard.press("Shift+Enter")
    expect(q).to_have_value("无匹配窗口")
    p.keyboard.press("Escape")
    expect(q).to_have_value("")
    expect(letters).to_have_text(list("QWEASD"))
    expect(hint).to_contain_text("按住查看快捷键")
    p.keyboard.press("Escape")
    expect(p.locator(".ps-tray")).to_be_visible()


def check_visible_keys(p, url):
    open_page(p, url, "overview")
    p.evaluate("""() => {
      const items = Array.from({length: 24}, (_,id) => ({
        id, app: '文稿', title: '文稿' + id, reason: id === 1 ? '不可用' : ''
      }));
      document.getElementById("scene").replaceChildren(PaneSet.Overview({items, selected:[0]}))
    }""")
    keys = p.locator(".ps-tile kbd")
    expect(keys).to_have_text(list("QEASD"))
    key(p, "tile0").press("w")
    expect(p.locator(".ps-order li")).to_have_count(1)
    key(p, "tile0").press("e")
    expect(key(p, "tile2").locator(".ps-ordinal")).to_have_text("2")
    board = p.locator(".ps-board")
    board.evaluate("n => n.scrollTop = n.scrollHeight")
    expect(keys).to_have_text(list("QWEASD"))
    expect(key(p, "tile0").locator("kbd")).to_have_count(0)
    expect(key(p, "tile18").locator("kbd")).to_have_text("Q")
    expect(key(p, "tile18")).to_be_focused()
    p.keyboard.press("Space")
    expect(key(p, "tile18").locator(".ps-ordinal")).to_have_text("3")
    expect(key(p, "tile0").locator(".ps-ordinal")).to_have_text("1")
    expect(key(p, "tile18")).to_be_in_viewport()
    board.evaluate("n => n.scrollTop = 0")
    expect(keys).to_have_text(list("QEASD"))
    p.keyboard.press("q")
    expect(key(p, "tile0")).to_have_attribute("aria-pressed", "false")
    expect(key(p, "tile18")).to_have_attribute("aria-pressed", "true")
    board.evaluate("""node => {
       const a = node.children[0].getBoundingClientRect();
       const b = node.children[3].getBoundingClientRect();
       node.style.maxHeight = (b.top - a.top + b.height * .75) + 'px';
    }""")
    expect(keys).to_have_text(list("QE"))
    p.keyboard.press("a")
    expect(key(p, "tile3")).to_have_attribute("aria-pressed", "false")


def check_key_guards(p, url):
    open_page(p, url, "overview")
    p.keyboard.press("w")
    expect(p.locator(".ps-order li")).to_have_count(2)
    for chord in (
        "Shift+s",
        "Alt+Control+s",
        "Control+Shift+Enter",
        "Alt+Enter",
        "Control+Space",
        "Alt+Shift+ArrowDown",
        "Alt+Shift+3",
        "Control+Alt+f",
    ):
        p.keyboard.press(chord)
    p.keyboard.down("s")
    p.keyboard.down("s")
    p.keyboard.up("s")
    expect(key(p, "tile4").locator(".ps-ordinal")).to_have_text("3")
    for flags in (
        {"isComposing": True},
        {"keyCode": 229},
        {"repeat": True},
        {"modifierAltGraph": True},
    ):
        for name in ("Enter", "Escape", "a"):
            key(p, "tile4").dispatch_event("keydown", {"key": name, **flags})
    expect(key(p, "layout0")).to_have_attribute("aria-checked", "true")
    expect(key(p, "tile0").locator(".ps-ordinal")).to_have_text("1")
    expect(p.locator(".ps-order li")).to_have_count(3)
    p.keyboard.press("Control+f")
    q = key(p, "find")
    q.dispatch_event("compositionstart")
    q.fill("海报")
    for chord in ("Shift+Enter", "Control+Enter", "Enter", "Alt+3", "Escape"):
        p.keyboard.press(chord)
    expect(q).to_have_value("海报")
    expect(p.locator(".ps-tile")).to_have_count(6)
    q.dispatch_event("compositionend")
    expect(p.locator(".ps-tile")).to_have_count(1)
    expect(key(p, "layout0")).to_have_attribute("aria-checked", "true")
    p.keyboard.press("Shift+Enter")
    expect(key(p, "tile3").locator(".ps-ordinal")).to_have_text("4")


def check_settings(p, url):
    open_page(p, url, "settings")
    for index in range(6):
        key(p, "nav" + str(index)).click()
        verify_page(p, "设置页 " + str(index))
    key(p, "nav4").click()
    key(p, "theme2").click()
    expect(p.locator(".ps-settings")).to_have_attribute("data-theme", "dark")
    key(p, "theme1").click()
    r = key(p, "alpha")
    r.press("End")
    expect(r).to_have_value("40")
    key(p, "lighter").click()
    expect(r).to_have_value("39")
    old = r.input_value()
    move(p, r, -45, abort=True)
    expect(r).to_have_value(old)
    move(p, r, -28)
    assert 0 < int(r.input_value()) < 39
    key(p, "nav1").click()
    binding = key(p, "binding4")
    screen_switch = key(p, "bind4")
    expect(binding).to_have_accessible_name("本屏选窗 未绑定")
    expect(screen_switch).to_have_attribute("aria-checked", "false")
    screen_switch.click()
    p.keyboard.press("Control+Alt+2")
    expect(p.locator(".ps-reason:visible")).to_contain_text("已在使用")
    expect(key(p, "binding1")).to_contain_text("Ctrl+Alt+2")
    p.keyboard.press("Control+Shift+Z")
    expect(screen_switch).to_have_attribute("aria-checked", "true")
    p.get_by_text("改用 Ctrl+Shift+Z", exact=True).click()
    expect(key(p, "binding3")).to_contain_text("Ctrl+Alt+Z")
    screen_switch.click()
    expect(screen_switch).to_have_attribute("aria-checked", "false")
    key(p, "binding3").click()
    p.keyboard.press("Control+Alt+Space")
    expect(p.locator(".ps-reason:visible")).to_contain_text("已在使用")
    p.keyboard.press("Escape")
    expect(key(p, "binding3")).to_contain_text("Ctrl+Alt+Z")
    p.get_by_text("改用 Ctrl+Shift+Z", exact=True).click()
    expect(key(p, "binding3")).to_contain_text("Ctrl+Shift+Z")
    screen_switch.click()
    expect(screen_switch).to_have_attribute("aria-checked", "false")
    p.keyboard.press("Control+Alt+b")
    expect(binding).to_contain_text("Ctrl+Alt+B")
    expect(screen_switch).to_have_attribute("aria-checked", "true")
    key(p, "nav0").click()
    key(p, "nav1").click()
    expect(binding).to_contain_text("Ctrl+Alt+B")
    expect(screen_switch).to_have_attribute("aria-checked", "true")
    key(p, "modifierShift").click()
    expect(p.get_by_text("至少保留一个修饰键。", exact=True)).to_be_visible()
    mods = ["Ctrl", "Alt", "Shift", "Win"]
    for mask in range(1, 16):
        for enable in [True, False]:
            for i, name in enumerate(mods):
                if bool(mask & (1 << i)) != enable:
                    continue
                button = key(p, "modifier" + name)
                if (button.get_attribute("aria-pressed") == "true") != enable:
                    button.click()
        expected = [name for i, name in enumerate(mods) if mask & (1 << i)]
        assert (
            p.locator(".ps-modifiers [aria-pressed=true]").all_text_contents()
            == expected
        )
    key(p, "reset").click()
    expect(key(p, "binding3")).to_contain_text("Ctrl+Alt+Z")
    expect(binding).to_contain_text("未绑定")
    expect(screen_switch).to_have_attribute("aria-checked", "false")
    expect(p.locator(".ps-modifiers [aria-pressed=true]")).to_have_count(1)
    key(p, "nav4").click()
    assert int(key(p, "alpha").input_value()) > 0
    key(p, "reset").click()
    expect(key(p, "alpha")).to_have_value("0")
    key(p, "settings-close").click()
    expect(p.locator(".ps-hud")).to_be_visible()
    p.evaluate("""() => {
      const settings = {...PaneSet.defaults(), keys:['Ctrl+Alt+Space','Ctrl+Alt+B','Ctrl+Alt+1','Ctrl+Alt+Z'],
                        enabled:[true,true,false,true]};
      document.getElementById('scene').replaceChildren(PaneSet.Settings({page:1,settings}));
    }""")
    expect(key(p, "binding1")).to_contain_text("Ctrl+Alt+B")
    expect(key(p, "bind2")).to_have_attribute("aria-checked", "false")
    expect(binding).to_contain_text("未绑定")
    expect(screen_switch).to_have_attribute("aria-checked", "false")


def check_group(p, url):
    open_page(p, url, "group")
    line = p.locator(".ps-divider")
    assert not get_overlaps(p)
    line.press("ArrowLeft")
    expect(line).to_have_attribute("aria-valuenow", "57")
    move(p, line, 75, abort=True)
    expect(line).to_have_attribute("aria-valuenow", "57")
    move(p, line, 100)
    assert int(line.get_attribute("aria-valuenow")) > 57
    line.press("End")
    expect(line).to_have_attribute("aria-valuenow", "80")
    assert not get_overlaps(p)
    drag = p.locator(".ps-gt-grip")
    before = drag.bounding_box()
    move(p, drag, -80, 12)
    assert abs(drag.bounding_box()["x"] - before["x"]) > 65
    key(p, "sync").click()
    expect(key(p, "sync")).to_have_attribute("aria-pressed", "true")
    key(p, "swap").click()
    expect(p.locator(".ps-split .ps-pane-index").first).to_contain_text("Excel")
    p.get_by_text("预览拖动投放", exact=True).click()
    expect(p.locator(".ps-drop")).to_be_visible()
    p.locator(".ps-zone").last.hover()
    expect(p.locator(".ps-zone").last).to_have_attribute("aria-pressed", "true")
    assert p.evaluate(
        "PaneSet.DropOverlay({required:['Shift'],held:['Alt','Shift']}).hidden"
    )
    templates = p.locator(".ps-drop [role=radio]")
    expect(templates).to_have_text(
        ["1 等宽", "2 主辅", "3 网格", "4 三列", "5 上下", "6 辅主"]
    )
    zones = p.locator(".ps-zone")
    active = p.locator(".ps-zone[aria-pressed=true]")
    fields = p.locator(".ps-fields").bounding_box()
    x, y = fields["x"], fields["y"]
    w, h = fields["width"], fields["height"]
    p.mouse.move(x + w * 0.6, y + h * 0.75)
    expect(active).to_have_accessible_name("右半屏")
    p.keyboard.press("3")
    p.keyboard.press("Shift+Alt+3")
    expect(templates.first).to_have_attribute("aria-checked", "true")
    for digit, widths, target in (
        (2, [2, 1], "左侧主窗"),
        (3, [1, 1, 1, 1], "右下"),
        (4, [1, 1, 1], "中列"),
        (5, [1, 1], "下半屏"),
        (6, [1, 2], "右侧主窗"),
        (1, [1, 1], "右半屏"),
    ):
        p.keyboard.press(f"Shift+{digit}")
        expect(templates.nth(digit - 1)).to_have_attribute("aria-checked", "true")
        expect(active).to_have_accessible_name(target)
        expect(zones).to_have_count(len(widths))
        rects = zones.evaluate_all(
            "els => els.map(el => el.getBoundingClientRect().toJSON())"
        )
        unit = min(r["width"] for r in rects)
        assert all(
            abs(r["width"] - unit * n) < 1 for r, n in zip(rects, widths, strict=True)
        )
        if digit in (3, 5):
            assert rects[-1]["top"] > rects[0]["bottom"]
    p.keyboard.down("Shift")
    p.mouse.wheel(0, -120)
    expect(templates.last).to_have_attribute("aria-checked", "true")
    p.mouse.wheel(0, 120)
    p.keyboard.up("Shift")
    expect(templates.first).to_have_attribute("aria-checked", "true")
    p.mouse.move(x + w / 2, y + h / 2)
    expect(active).to_have_count(0)
    templates.nth(2).hover()
    expect(zones).to_have_count(4)
    expect(active).to_have_count(0)
    zones.last.hover()
    expect(active).to_have_accessible_name("右下")
    p.keyboard.press("Escape")
    expect(p.locator(".ps-drop")).to_have_count(0)
    expect(p.locator(".ps-split .ps-pane-index").first).to_contain_text("Excel")
    p.evaluate("""() => document.querySelector(".workbench").replaceChildren(
      PaneSet.DropOverlay({required:["Win"],held:["Win"]}))""")
    expect(templates.first).to_have_text("等宽")
    templates.first.press("Meta+3")
    expect(zones).to_have_count(2)
    templates.nth(2).hover()
    expect(zones).to_have_count(4)


def check_stage(p, url):
    open_page(p, url, "stage")
    for index in (0, 1, 2, 3):
        key(p, "situation" + str(index)).click()
        verify_page(p, "演示状态 " + str(index))
        if index == 0:
            expect(p.locator(".output-off")).to_be_visible()
        if index == 1:
            expect(p.locator(".output-preview .ps-pane")).to_have_count(2)
            expect(p.locator(".output-preview [data-source]")).to_have_count(2)
            expect(p.locator(".output-preview [data-source='4']")).to_have_count(0)
            key(p, "next").click()
            key(p, "release").click()
            expect(p.locator(".output-preview [data-source='4']")).to_have_count(1)
            expect(
                p.locator(".output-preview .ps-ordinal, .output-preview .ps-pane-index")
            ).to_have_count(0)
            expect(p.locator(".output-preview .ps-pane")).to_have_count(3)
            key(p, "output").click()
            expect(p.locator(".output-off")).to_be_visible()
            key(p, "output").click()
            key(p, "fold").click()
            expect(p.locator(".output-preview .ps-pane")).to_have_count(3)
            p.get_by_text("展开控制栏").click()
        if index == 2:
            expect(p.locator(".ps-stage [role=alert]")).to_contain_text("无法隐藏")
        if index == 3:
            expect(key(p, "output")).to_be_disabled()
            expect(key(p, "leave")).to_have_text("重试恢复")
    key(p, "leave").click()
    expect(p.locator(".ps-hud")).to_be_visible()
    assert p.evaluate(
        """() => !PaneSet.StageBar({hidden:['仅测试的隐藏标题'],excluded:false}).outerHTML.includes('仅测试的隐藏标题')"""
    )


def check_roles(p, url):
    for theme in ("light", "dark"):
        for scene, selector in (
            (
                "overview",
                '.ps-hud .ps-choice[aria-checked="true"],.ps-hud .ps-display[aria-checked="true"]',
            ),
            (
                "settings",
                '.ps-navigation [aria-current="page"], .ps-theme-picker .ps-choice[aria-checked="true"]',
            ),
            ("stage", '.stage-mode .ps-choice[aria-checked="true"]'),
        ):
            open_page(p, url, scene, theme)
            if scene == "overview":
                expect(p.locator(".ps-field .ps-chord > span")).to_have_text(
                    ["Ctrl", "F"]
                )
            if scene == "settings":
                key(p, "nav4").click()
            count = {"overview": 3, "settings": 2, "stage": 1}[scene]
            expect(p.locator(selector)).to_have_count(count)
            p.wait_for_function(
                """sel => Array.from(document.querySelectorAll(sel)).every(el => {
                const sample = document.createElement("span");
                sample.style.background = "var(--selection-fill)";
                sample.style.color = "var(--selection-ink)";
                el.parentNode.appendChild(sample);
                const a=getComputedStyle(el), b=getComputedStyle(sample);
                const ok=a.backgroundColor===b.backgroundColor && a.color===b.color;
                sample.remove();
                return ok;
            })""",
                arg=selector,
            )


def check_gallery(p, url):
    for theme in ("light", "dark"):
        open_page(p, url, "library", theme)
        for name in NAMES:
            p.locator(f'[data-name="{name}"]').click()
            expect(p.locator(f'.ps-demo[data-part="{name}"]')).to_be_visible()
            p.evaluate("Promise.all(Array.from(document.images,i=>i.decode()))")
            verify_page(p, theme + " " + name)
        open_page(p, url, "tokens", theme)
        for n, chain in enumerate(
            (
                ["print-strong", "action", "button-main"],
                ["sea-wash", "selection-fill", "toggle-picked"],
                ["dye-sun", "slot-first", "badge-a"],
                ["paper-nest", "surface-inset", "key-fill"],
            )
        ):
            key(p, "token-role" + str(n)).click()
            expect(p.locator(".token-node code")).to_have_text(chain)
            verify_page(p, theme + " 变量引用 " + str(n))
            targets = (
                ["Button", "Switch", "UndoToast"],
                [
                    "Segmented",
                    "SideNavigation",
                    "DisplayPicker",
                    "ThemePicker",
                    "DropOverlay",
                ],
                ["Sequence", "LayoutPreview", "OrderList"],
                ["Button", "Shortcut", "Segmented", "KeyEditor"],
            )[n]
            related = p.locator(".token-links button")
            assert related.evaluate_all(
                "nodes => nodes.map(el => el.dataset.key).sort()"
            ) == sorted("shared-" + name for name in targets)
            if n == 1:
                for mode, color in [(2, "#333946"), (1, "#E7EAF1")]:
                    key(p, "review-mode" + str(mode)).click()
                    expect(key(p, "token-role1")).to_have_attribute(
                        "aria-checked", "true"
                    )
                    expect(p.locator(".token-node code")).to_have_text(chain)
                    expect(p.locator(".token-node .token-value")).to_have_text(
                        [color] * 3
                    )
                key(p, "review-mode" + ("1" if theme == "light" else "2")).click()
            for name in targets:
                key(p, "shared-" + name).click()
                expect(p.locator(f'.ps-demo[data-part="{name}"]')).to_be_visible()
                p.go_back()
                expect(p.locator(".token-node code")).to_have_text(chain)
        for i in range(10):
            key(p, "category" + str(i)).click()
            verify_page(p, theme + " 变量 " + str(i))
    open_page(p, url, "tray")
    key(p, "selectScreen").click()
    expect(key(p, "scope1")).to_have_attribute("aria-checked", "true")
    expect(p.locator(".ps-order li")).to_have_count(1)
    open_page(p, url, "tray")
    key(p, "settings").click()
    expect(p.locator(".ps-settings")).to_be_visible()


def check_edge_cases(p, url):
    open_page(p, url, "overview")
    p.evaluate("""() => {
     const entries=Array.from({length:105},(_,id)=>({id,app:'文稿',title:'窗口整理与多屏协作项目预研阶段评审意见汇总文档第'+(id+10)+'版（含修订记录）.docx'}))
     document.getElementById("scene").replaceChildren(PaneSet.Overview({items:entries,selected:entries.map(i=>i.id)}))
    }""")
    for layout, copy in enumerate(["网格布局", "等宽布局", "104 个辅窗", "网格布局"]):
        key(p, "layout" + str(layout)).click()
        expect(p.locator(".ps-preview-count")).to_have_text("105 个窗口")
        expect(p.locator(".ps-preview")).to_contain_text(copy)
    hundred = key(p, "tile99")
    hundred.scroll_into_view_if_needed()
    expect(hundred.locator(".ps-ordinal")).to_have_text("100")
    assert hundred.locator(".ps-ordinal").evaluate("n=>n.scrollWidth<=n.clientWidth")
    labels = p.locator(".ps-tile .ps-title").all_text_contents()
    assert len(set(labels)) == 105
    assert labels == p.locator(".ps-entry .ps-elide").all_text_contents()
    assert all(f"第{i + 10}版.docx" in text for i, text in enumerate(labels))
    assert "修订记录" in key(p, "tile1").get_attribute("title")
    key(p, "tile1").press("ArrowRight")
    expect(key(p, "tile2")).to_be_focused()
    p.emulate_media(reduced_motion="reduce")
    assert p.evaluate(
        """() => getComputedStyle(document.querySelector(".ps-pane")).animationName==="none" && getComputedStyle(document.querySelector(".ps-knob")).transitionDuration==="0s" """
    )
    p.emulate_media(forced_colors="active")
    assert p.evaluate(
        """()=>getComputedStyle(document.querySelector(".ps-tile")).outlineStyle!=="none" """
    )
    p.emulate_media(forced_colors="none", reduced_motion="no-preference")
    samples = ["修订稿", "修订稿", "初稿", "校对稿"]
    p.evaluate(
        """revisions => {
      const items = revisions.map((v,id)=>({id,app:"文稿",title:"团队👩‍👩‍👧‍👦é合同年度复核（2026 年度）· "+v+".docx"}))
      document.getElementById("scene").replaceChildren(PaneSet.Overview({items,selected:items.map(i=>i.id)}))
    }""",
        samples,
    )
    labels = p.locator(".ps-tile .ps-title").all_text_contents()
    assert labels[0] == labels[1] and len(set(labels)) == 3
    assert labels == p.locator(".ps-entry .ps-elide").all_text_contents()
    for name, revision in zip(labels, samples, strict=True):
        assert name == f"团队👩‍👩‍👧‍👦é合同…{revision}.docx", name
    p.evaluate(
        """() => document.getElementById("scene").replaceChildren(PaneSet.Overview({items:[]}))"""
    )
    expect(p.locator(".ps-empty-icon svg")).to_be_visible()
    expect(key(p, "arrange")).to_be_disabled()
    expect(key(p, "stage")).to_be_disabled()
    p.evaluate(
        """() => document.getElementById("scene").replaceChildren(PaneSet.Overview({items:PaneSet.sampleItems().slice(0,2),display:1}))"""
    )
    key(p, "scope1").click()
    p.locator(".ps-empty button").click()
    expect(p.locator(".ps-tile")).to_have_count(2)
    expect(key(p, "display1")).to_have_attribute("aria-checked", "true")
    for i, label in enumerate(("刷新窗口", "清空搜索", "显示全部屏幕")):
        open_page(p, url, "library")
        p.locator("[data-name=EmptyState]").click()
        key(p, "empty" + str(i)).click()
        expect(p.locator(".ps-empty button")).to_have_text(label)
        p.get_by_text("打开完整预览", exact=True).click()
        expect(p.locator(".ps-hud .ps-empty button")).to_have_text(label)
        p.locator(".ps-empty button").click()
        expect(p.locator(".ps-tile").first).to_be_visible()
    expect(key(p, "arrange")).to_be_disabled()
    key(p, "tile0").press("Control+Enter")
    expect(p.locator(".workbench .window-name")).to_have_text(
        ["Google Chrome", "Microsoft Excel"]
    )
    expect(p.locator(".ps-toast")).to_contain_text("副屏幕")


def check_sizes(b, url, watch):
    for w, h, scale in (
        (1440, 960, 1),
        (1092, 768, 1.25),
        (912, 692, 1.5),
        (684, 512, 2),
        (390, 844, 1),
    ):
        page = watch(b, w, h, scale)
        for scene in SCREENS:
            open_page(page, url, scene)
            verify_page(page, (scene, w, h, scale))
            if scene == "overview":
                keys = page.locator(".ps-tile kbd")
                expected = {
                    1440: "QWEASD",
                    1092: "QWAS",
                    912: "QWAS",
                    684: "A",
                    390: "A",
                }
                expect(keys).to_have_text(list(expected[w]))
                page.keyboard.press(expected[w][0].lower())
                expect(key(page, "tile0")).to_have_attribute("aria-pressed", "false")
            if scene == "settings":
                for n in range(6):
                    key(page, "nav" + str(n)).click()
                    verify_page(page, (scene, n, w, h, scale))
            if scene == "group":
                assert not get_overlaps(page), (w, h, get_overlaps(page))
                page.get_by_text("预览拖动投放", exact=True).click()
                page.locator(".ps-zone").last.hover()
                page.keyboard.down("Shift")
                page.mouse.wheel(0, 120)
                expect(key(page, "drop1")).to_have_attribute("aria-checked", "true")
                page.mouse.wheel(0, -120)
                expect(key(page, "drop0")).to_have_attribute("aria-checked", "true")
                page.keyboard.up("Shift")
                for index in (2, 3, 4, 5):
                    key(page, f"drop{index}").hover()
                    verify_page(page, ("投放", index, w, h, scale))
        page.context.close()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--channel", default="msedge")
    args = ap.parse_args()
    errors = []

    def watch(b, w, h, scale):
        p = b.new_page(
            viewport={"width": w, "height": h},
            device_scale_factor=scale,
            locale="zh-CN",
            offline=True,
        )
        p.set_default_timeout(4000)
        p.on("pageerror", lambda err: errors.append(str(err)[:120]))
        p.on(
            "console",
            lambda m: errors.append(m.text[:120]) if m.type == "error" else None,
        )
        p.on(
            "request",
            lambda req: (
                errors.append(req.url[:120])
                if not req.url.startswith(("file:", "data:"))
                else None
            ),
        )
        return p

    with TemporaryDirectory(prefix="paneset-design-") as tmp, sync_playwright() as pw:
        preview = Path(tmp) / "PaneSet.html"
        subprocess.run(
            [
                sys.executable,
                str(ROOT / "tools/design_system.py"),
                "--preview",
                str(preview),
            ],
            check=True,
        )
        browser = pw.chromium.launch(
            channel=args.channel,
            headless=True,
            args=["--disable-background-networking"],
        )
        p = watch(browser, 1440, 966, 1)
        for test in (
            check_overview,
            check_keyboard,
            check_key_guards,
            check_visible_keys,
            check_settings,
            check_group,
            check_stage,
            check_roles,
            check_gallery,
            check_edge_cases,
        ):
            test(p, preview.as_uri())
            assert not errors, errors[:4]
            print(test.__name__, "通过", flush=True)
        check_sizes(browser, preview.as_uri(), watch)
        assert not errors, errors[:4]
        browser.close()
        print("7 个页面，5 种视口，4 档设备像素比，双主题和离线交互通过")


if __name__ == "__main__":
    main()
