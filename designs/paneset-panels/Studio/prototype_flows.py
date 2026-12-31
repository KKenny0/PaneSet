from pathlib import Path
import argparse
from playwright.sync_api import sync_playwright
from review_flows import review

root = Path(__file__).resolve().parent.parent


def action(page, name):
    return page.locator(f'[data-do="{name}"]').first


def center(loc):
    box = loc.bounding_box()
    return box["x"] + box["width"] / 2, box["y"] + box["height"] / 2


def sheet(page):
    return page.locator(".sheetWindow").bounding_box()


def begin_drag(page, modifier="Alt"):
    page.mouse.move(*center(page.locator("#handle")))
    if modifier:
        page.keyboard.down(modifier)
    page.mouse.down()


def release(page, modifier="Alt"):
    page.mouse.up()
    if modifier:
        page.keyboard.up(modifier)


def drag(page, entry):
    page.goto(entry + "#drag")
    page.evaluate("document.fonts.ready")
    templates = [
        ["左半屏 · 50%", "右半屏 · 50%"],
        ["主工作区 · 2/3", "侧对照栏 · 1/3"],
        ["左上象限", "右上象限", "左下象限", "右下象限"],
        ["左栏 · 1/3", "中栏 · 1/3", "右栏 · 1/3"],
        ["上半屏 · 50%", "下半屏 · 50%"],
        ["侧参考栏 · 1/3", "主工作区 · 2/3"],
    ]
    k, m, loc = page.keyboard, page.mouse, page.locator
    for index, names in enumerate(templates):
        for slot, label in enumerate(names):
            original = sheet(page)
            begin_drag(page)
            k.press(str(index + 1))
            assert loc(".z-name").count() == len(names)
            target = loc(".z").nth(slot)
            m.move(*center(target))
            selected = loc(".z.sel")
            assert label in selected.inner_text(), (index, label)
            expected = target.bounding_box()
            release(page)
            assert "已投放至" + label in loc(".toast").inner_text()
            assert sheet(page) == expected, (index, label, expected, sheet(page))
            action(page, "undodrop").click()
            assert sheet(page) == original
    begin_drag(page)
    m.move(*center(action(page, "zone-0")))
    assert "移入分区再松手" in loc(".dTip").inner_text()
    assert loc(".z.sel").count() == 0
    release(page)
    assert "模板栏只用于选择，请在高亮分区内松手" in loc(".toast").inner_text()
    for reason, text in [("fixed", "固定"), ("denied", "管理员"), ("busy", "暂时")]:
        action(page, "again").click()
        action(page, reason).click()
        assert text in loc(".toast").inner_text()
        assert action(page, "retry").count() == int(reason == "busy")
    action(page, "retry").click()
    assert "已投放至" in loc(".toast").inner_text()
    k.press("Control+Alt+z")
    assert loc(".flag").is_visible()
    original = sheet(page)
    begin_drag(page)
    m.move(*center(loc(".z").last))
    k.press("Escape")
    release(page)
    assert "已取消" in loc(".toast").inner_text() and sheet(page) == original
    begin_drag(page)
    m.move(*center(loc(".z").last))
    m.down(button="right")
    m.up(button="right")
    release(page)
    assert "已取消" in loc(".toast").inner_text() and sheet(page) == original
    begin_drag(page)
    m.move(*center(loc(".z").last))
    k.up("Alt")
    assert not loc("#dragToolkit").count()
    m.move(750, 410)
    m.up()
    assert "普通移动" in loc(".toast").inner_text() and sheet(page) != original
    action(page, "practice").click()
    begin_drag(page, None)
    m.move(611, 380)
    k.down("Alt")
    assert loc("#dragToolkit").is_visible()
    k.down("Shift")
    assert not loc("#dragToolkit").count()
    k.up("Shift")
    m.move(*center(loc(".desk")))
    release(page)
    assert "分区外" in loc(".toast").inner_text()
    action(page, "again").click()
    begin_drag(page)
    m.move(*center(action(page, "zone-3")))
    assert loc(".z").count() == 3
    m.move(*center(loc(".z").last))
    release(page)
    assert "右栏" in loc(".toast").inner_text()
    action(page, "undodrop").click()
    for index, names in enumerate(templates):
        action(page, "again").click()
        k.press(str(index + 1))
        begin_drag(page)
        m.move(*center(loc(".z").first))
        expected = loc(".z").first.bounding_box()
        release(page)
        loc("#reviewToggle").click()
        loc(".reviewPanel select").select_option("result")
        page.reload()
        assert "已投放至" + names[0] in loc(".toast[data-highlight]").inner_text()
        k.press("Escape")
        assert sheet(page) == expected
        action(page, "undodrop").click()
    print("六模板 15 个落点、撤销、取消、修饰键、工具条、间隙及失败反馈通过")


def selection(page, entry):
    page.goto(entry + "#overview")
    k, loc = page.keyboard, page.locator
    assert loc(".traybar .pane b").all_inner_texts() == ["1", "2"]
    assert loc(".tile:focus").get_attribute("data-do") == "select-1"
    k.press("Tab")
    assert loc(".tile:focus").get_attribute("data-do") == "select-2"
    assert (
        loc(".tile .thumb").evaluate_all(
            """nodes=>nodes.filter(n=>getComputedStyle(n,'::after').borderTopColor==='rgb(36, 82, 152)').length"""
        )
        == 1
    )
    k.press("Space")
    assert loc(".selected").count() == 3
    k.press("Enter")
    assert "已排布 3 窗" in loc(".toast").inner_text()
    action(page, "undo").click()
    action(page, "select-2").click()
    k.press("Enter")
    assert loc(".map .pane").count() == 2
    k.press("Escape")
    action(page, "link").focus()
    k.press("Enter")
    assert action(page, "link").get_attribute("aria-checked") == "true"
    assert not loc(".map").count()
    k.press("Control+f")
    k.type("post")
    k.press("Alt+o")
    assert loc(".rail").is_visible() and loc("#query:focus").input_value() == "post"
    k.press("Alt+o")
    assert loc(".traybar").is_visible() and loc("#query:focus").input_value() == "post"
    assert loc(".tile .token").all_inner_texts() == ["Q", "W"]
    assert loc(".keytips kbd").first.inner_text() == "Q"
    assert "E" not in loc("#guide").inner_text().replace("Enter", "")
    k.press("ArrowDown")
    k.press("q")
    assert "posts.ts" in loc(".tile:focus").inner_text()
    assert loc(".keytips kbd").first.inner_text() == "W"
    k.press("Enter")
    assert loc(".map .pane").count() == 3
    k.press("Escape")
    k.press("Escape")
    k.press("s")
    k.press("Alt+l")
    assert "范围外 1 窗" in loc("#guide").inner_text()
    assert loc(".tile").count() == 4 and loc(".selected").count() == 3
    assert "确认排布 4 窗" in action(page, "apply").inner_text()
    k.down("Enter")
    k.down("Enter")
    k.up("Enter")
    assert loc("[data-do=apply]:focus").count() == 1 and not loc(".map").count()
    loc(".tile").first.focus()
    k.press("Enter")
    assert loc("[data-do=apply]:focus").count() == 1 and not loc(".map").count()
    k.press("Enter")
    assert (
        loc(".map .pane").count() == 4
        and "主屏已排布 4 窗" in loc(".toast").inner_text()
    )
    k.press("Escape")
    k.press("Control+z")
    assert loc(".tile").count() == 6 and "The Alpine Report" in loc(
        ".preview .pane"
    ).last.get_attribute("title")
    k.press("Control+Shift+2")
    assert loc(".tile").count() == 4 and loc(".selected").count() == 1
    k.press("w")
    k.press("Alt+2")
    k.press("Alt+s")
    assert "年度预算" in loc(".preview .pane").first.get_attribute("title")
    k.press("Enter")
    assert "年度预算" in loc(".map .pane").first.get_attribute("title")
    k.press("Escape")
    loc(".traybar .miniToggle").click()
    assert loc(".rail").is_visible()
    loc(".rail .miniToggle").click()
    assert loc(".traybar").is_visible()
    k.press("Alt+o")
    assert loc(".rail").is_visible()
    k.press("Alt+o")
    assert loc(".traybar").is_visible()
    k.press("Alt+o")
    page.reload()
    assert loc(".rail").is_visible()
    k.press("Control+f")
    k.type("xxx")
    assert loc(".keytips kbd").first.inner_text() == "Esc"
    k.press("Escape")
    k.type("post")
    k.press("Enter")
    assert (
        loc(".tile:focus").get_attribute("aria-pressed") == "true"
        and not loc(".map").count()
    )
    k.press("Enter")
    assert loc(".map .pane").count() == 3
    k.press("Escape")
    k.press("Escape")
    k.press("Alt+ArrowUp")
    assert "posts.ts" in loc(".winList .ell").nth(1).inner_text()
    k.press("Alt+ArrowDown")
    assert "posts.ts" in loc(".winList .ell").last.inner_text()
    action(page, "rise-2").focus()
    k.press("Alt+ArrowUp")
    assert "posts.ts" in loc(".winList .line:focus-within").inner_text()
    k.press("Alt+ArrowDown")
    assert "posts.ts" in loc(".winList .line:focus-within").inner_text()
    k.press("Alt+s")
    assert loc(".winList .ell").all_inner_texts() == [
        "年度预算.xlsx",
        "posts.ts",
        "The Alpine Journal",
    ]
    action(page, "menu-scope").click()
    action(page, "scope-2").click()
    assert "范围外 3 窗" in loc("#guide").inner_text()
    k.press("Enter")
    assert loc("[data-do=apply]:focus").count() and not loc(".map").count()
    k.press("Enter")
    assert "副屏已排布 3 窗" in loc(".toast").inner_text()
    print("Tab 焦点、空格、跨屏两次 Enter、搜索、侧栏切换、交换、轮换及调序通过")


def settings(page, entry):
    page.goto(entry + "#settings")
    k, loc = page.keyboard, page.locator

    def click(name):
        action(page, name).click()

    click("keyguide")
    for key in ["Alt+O", "Alt+S", "Alt+↑/↓", "两次 Enter"]:
        assert key in loc(".hints").inner_text()
    click("record-0")
    k.press("Shift+Tab")
    assert action(page, "record-0").locator("kbd").all_inner_texts() == [
        "Ctrl",
        "Shift",
        "2",
    ]
    assert action(page, "help-0").evaluate("n=>n===document.activeElement")
    k.press("Tab")
    k.press("Tab")
    k.press("Space")
    assert action(page, "enable-0").get_attribute("aria-checked") == "false"
    click("page-overview")
    k.press("Control+Shift+2")
    assert loc(".tile").count() == 6
    click("page-settings")
    click("record-0")
    k.press("Control+Alt+z")
    assert "撤销上次排布" in loc(".conflict").inner_text()
    assert loc(".hints").is_visible()
    k.press("Control+f")
    assert "选窗搜索" in loc(".conflict").inner_text()
    for key, label in [
        ("o", "排序侧栏"),
        ("s", "交换或轮换"),
        ("ArrowUp", "上移"),
        ("ArrowDown", "下移"),
    ]:
        k.press("Alt+" + key)
        assert label in loc(".conflict").inner_text()
    k.press("Alt+2")
    assert "主辅布局" in loc(".conflict").inner_text()
    click("suggest")
    assert not loc(".conflict").count()
    k.press("Control+Shift+z")
    assert loc(".tile").count() == 4
    click("page-settings")
    click("enable-0")
    click("record-1")
    k.press("Control+Shift+z")
    click("enable-0")
    assert "打开窗口总览" in loc(".conflict").inner_text()
    assert action(page, "enable-0").get_attribute("aria-checked") == "false"
    click("resetkeys")
    click("mod-0")
    click("mod-1")
    click("mod-2")
    assert "拖动模板" in loc(".conflict").inner_text()
    click("suggest")
    assert "拖动模板" in loc(".conflict").inner_text()
    click("suggest")
    assert not loc(".conflict").count()
    click("resetkeys")
    click("occupied")
    assert "占用" in loc(".conflict").inner_text()
    click("dismiss")
    click("mod-0")
    click("mod-2")
    click("tryDrag")
    assert "Ctrl+Alt+Shift+Enter" in loc(".prefBottom").inner_text()
    action(page, "trialZone-1").focus()
    k.press("Control+Alt+Shift+Enter")
    assert "示例窗口已放在右侧" in loc(".hints").inner_text()
    k.press("Escape")
    click("page-drag")
    assert loc(".dTip kbd").all_inner_texts() == ["Ctrl", "Alt", "Shift", "Esc"]
    click("page-settings")
    click("dragOn")
    assert "开启投放分区后可试拖。" in loc(".prefBottom").inner_text()
    assert not action(page, "tryDrag").count()
    assert loc(".modKeys .on").all_inner_texts() == ["Ctrl", "Alt", "Shift"]
    click("page-drag")
    assert "已停用" in loc(".flag").inner_text()
    original = sheet(page)
    begin_drag(page, "Control")
    k.down("Alt")
    k.down("Shift")
    k.press("3")
    page.mouse.wheel(0, 100)
    assert not loc(".z,#dragToolkit").count()
    page.mouse.move(630, 400)
    k.up("Shift")
    k.up("Alt")
    release(page, "Control")
    assert sheet(page) != original and not loc(".z,#dragToolkit").count()
    assert "已停用" in loc(".flag").inner_text()
    loc("#guide [data-do=page-settings]").click()
    click("resetkeys")
    click("page-drag")
    assert loc(".dTip kbd").all_inner_texts() == ["Alt", "Esc"]
    for width, height in [(960, 540), (800, 600)]:
        page.set_viewport_size(dict(width=width, height=height))
        click("page-settings")
        click("keyguide")
        assert "排序侧栏" in loc(".hints").inner_text()
        click("dragOn")
        click("page-drag")
        assert "已停用" in loc(".flag").inner_text()
        assert not loc("#dragToolkit").count()
        click("page-settings")
        click("resetkeys")
        click("page-drag")
        assert loc(".dTip").is_visible()
    print("快捷键录制、停用、跨范围冲突、建议、拖动设置通过")


def sample_drag(page, entry):
    page.goto(entry + "#settings")
    k, m, loc = page.keyboard, page.mouse, page.locator

    def click(name):
        action(page, name).click()

    left = action(page, "trialZone-0")
    right = action(page, "trialZone-1")
    for index, message in [(1, ".hints"), (2, ".prefFoot")]:
        click(f"nav-{index}")
        click("tryDrag")
        assert left.inner_text() == "示例窗口"
        assert right.inner_text() == "右侧"
        assert "按住 Alt 拖动示例窗口" in loc(".prefBottom").inner_text()
        right.focus()
        k.press("Enter")
        assert "请只按住 Alt" in loc(message).inner_text()
        assert left.inner_text() == "示例窗口"
        k.press("Alt+Enter")
        assert right.inner_text() == "示例窗口"
        assert "示例窗口已放在右侧" in loc(message).inner_text()
        k.press("Alt+Shift+Enter")
        assert left.inner_text() == "示例窗口"
        assert "请只按住 Alt" in loc(message).inner_text()
        k.down("Alt")
        m.move(*center(left))
        m.down()
        m.move(*center(right), steps=5)
        assert loc(".trialZones .hot").inner_text() == "右侧"
        m.up()
        k.up("Alt")
        assert "示例窗口已放在右侧" in loc(message).inner_text()
        assert right.inner_text() == "示例窗口"
        m.move(*center(right))
        m.down()
        m.move(*center(left))
        k.press("Escape")
        m.up()
        assert "已取消试拖" in loc(message).inner_text()
        k.down("Alt")
        m.move(*center(left))
        m.down()
        m.move(*center(loc(".prefTop h1")))
        m.up()
        k.up("Alt")
        assert "已取消试拖" in loc(message).inner_text()
        k.press("Escape")
        assert action(page, "tryDrag").inner_text() == "试拖窗口"
        assert loc(".modKeys .on").inner_text() == "Alt"
        assert loc("[data-do=tryDrag]:focus").count() == 1
        click("tryDrag")
        click("dragOn")
        assert not loc(".trialZones, [data-do=tryDrag]").count()
        click("dragOn")
        assert loc(".modKeys .on").inner_text() == "Alt"
    click("style-1")
    loc(".prefBottom [data-do=page-drag]").click()
    assert loc("#dragToolkit").is_visible()
    print("快捷键页和窗口排布页试拖、组合键校验、投放反馈、取消与列表版入口通过")


def preference_pages(page, entry):
    page.goto(entry + "#settings")
    loc, k = page.locator, page.keyboard

    def click(name):
        action(page, name).click()

    def pressed(name):
        return action(page, name).get_attribute("aria-pressed") == "true"

    def enabled(name):
        return action(page, name).get_attribute("aria-checked") == "true"

    assert loc(".navigation .navBtn").all_inner_texts() == [
        "常规",
        "快捷键",
        "窗口排布",
        "活组",
        "外观",
        "关于与诊断",
    ]
    assert pressed("nav-1") and loc(".sidecut").is_visible()
    assert loc(".sidecut").evaluate(
        """e=>['::before','::after'].every(p=>getComputedStyle(e,p).backgroundImage.includes('radial-gradient'))"""
    )
    assert loc(".fields .act").all_inner_texts() == [
        "本屏选窗",
        "打开窗口总览",
        "排布当前屏幕",
        "最近两窗并排",
        "撤销上次排布",
    ]
    assert loc(".modKeys .on").inner_text() == "Alt" and enabled("dragOn")
    assert "Photoshop" in loc(".undoAdvice").inner_text()
    click("fixUndo")
    assert not loc(".undoAdvice").count()
    assert action(page, "record-4").locator("kbd").all_inner_texts() == [
        "Ctrl",
        "Shift",
        "Z",
    ]
    click("nav-0")
    assert loc(".prefSection h2").all_inner_texts() == ["启动方式", "通知区域"]
    assert loc(".prefSection h3").inner_text() == "手动启动"
    assert loc(".prefSection p").all_inner_texts() == [
        "预览版独立运行，不更改 Windows 登录启动项。",
        "单击托盘图标打开菜单，可选窗、排布或恢复窗口。",
        "关闭设置后继续运行。要结束运行，请在托盘菜单中选择「退出」。",
    ]
    assert not loc(".prefBody [role=switch], .prefFoot").count()
    click("nav-5")
    assert loc(".prefSection h2").all_inner_texts() == ["关于 PaneSet", "环境与配置"]
    assert "settings-v2.json" in loc(".prefBody").inner_text()
    assert not loc(".prefFoot").count()
    click("nav-3")
    assert loc(".prefBody [role=switch]").count() == 1 and not enabled("liveGroup")
    assert loc(".prefSection h2").all_inner_texts() == ["排布后联动", "同步滚动"]
    assert (
        "在活组工具条中开启同步滚动。当前支持符合条件的 Chrome 和 Edge 窗口。"
        in loc(".prefBody").inner_text()
    )
    click("liveGroup")
    click("nav-2")
    assert pressed("deflayout-0") and pressed("gap-2")
    assert loc("[data-do^=deflayout-]").all_inner_texts() == [
        "自动",
        "等宽",
        "主辅",
        "网格",
    ]
    assert loc("[data-do^=gap-]").all_inner_texts() == ["0", "6", "12", "16"]
    assert loc(".modKeys .on").inner_text() == "Alt"
    for i, gap in enumerate([0, 6, 12, 16]):
        click(f"gap-{i}")
        click(f"deflayout-{i}")
        assert f"{gap} px" in loc(".layoutOptions").inner_text()
        click("page-overview")
        assert pressed(f"layout-{i}") and enabled("link")
        click("apply")
        assert "已联动" in loc(".toast").inner_text()
        assert loc(".map").evaluate("n=>getComputedStyle(n).gap") == f"{gap}px"
        click("undo")
        click("page-settings")
        click("page-drag")
        k.press("3")
        assert loc(".z").count() == 4
        first, right, bottom = [loc(".z").nth(j).bounding_box() for j in range(3)]
        assert right["x"] - first["x"] - first["width"] == gap
        assert bottom["y"] - first["y"] - first["height"] == gap
        assert (
            f"{(1080 - gap) // 2} × {(596 - gap) // 2} px" in loc(".z.sel").inner_text()
        )
        begin_drag(page)
        page.mouse.move(*center(loc(".z").last))
        target = loc(".z").last.bounding_box()
        release(page)
        assert sheet(page) == target
        assert loc(".toast kbd").all_inner_texts() == ["Ctrl", "Shift", "Z"]
        k.press("Control+Shift+z")
        assert loc(".flag").is_visible()
        click("page-settings")
        assert pressed(f"gap-{i}") and pressed(f"deflayout-{i}")
    click("mod-3")
    assert "数字键由系统处理" in loc(".prefBottom").inner_text()
    click("nav-1")
    assert loc(".modKeys .on").all_inner_texts() == ["Alt", "Win"]
    click("page-drag")
    assert "滚轮切换" in loc(".dTip").inner_text()
    assert not loc(".dTools small").count()
    k.press("1")
    assert loc(".z").count() == 4
    page.mouse.move(*center(loc(".z").last))
    page.mouse.wheel(0, 120)
    loc('[data-do="zone-3"].on').wait_for()
    k.down("Meta")
    begin_drag(page)
    k.press("1")
    assert loc(".z").count() == 3
    page.mouse.move(*center(loc(".z").last))
    target = loc(".z").last.bounding_box()
    release(page)
    k.up("Meta")
    assert "右栏" in loc(".toast").inner_text() and sheet(page) == target
    click("undodrop")
    click("page-settings")
    click("dragOn")
    click("nav-2")
    assert not enabled("dragOn") and "已关闭" in loc(".layoutDrag").inner_text()
    click("resetpage")
    assert pressed("gap-2") and pressed("deflayout-0") and enabled("dragOn")
    assert loc(".modKeys .on").inner_text() == "Alt"
    click("nav-1")
    assert not loc(".undoAdvice").count()
    k.press("Control+Shift+2")
    assert enabled("link") and pressed("layout-0")
    k.press("w")
    k.press("Alt+g")
    assert not enabled("link")
    k.press("Control+,")
    click("nav-3")
    assert not enabled("liveGroup")
    click("liveGroup")
    click("resetpage")
    assert not enabled("liveGroup")
    click("nav-1")
    click("resetkeys")
    assert loc(".undoAdvice").is_visible()
    print(
        "六页内容、改键建议、四档间距、窗口排布与投放、Win 修饰键、活组及分页面恢复通过"
    )


def appearance(page, entry):
    page.emulate_media(color_scheme="light", reduced_motion="no-preference")
    page.goto(entry + "#settings")
    loc, k = page.locator, page.keyboard

    def click(name):
        action(page, name).click()

    def color(name):
        loc(f'html[data-color="{name}"]').wait_for()

    def percent(n):
        assert slider.input_value() == str(n)
        assert slider.get_attribute("aria-valuetext") == f"{n}%"
        assert loc("output").inner_text() == f"{n}%"

    click("nav-4")
    assert loc(".themeChoice").all_inner_texts() == ["跟随系统", "浅色", "深色"]
    assert loc('.themeChoice[aria-pressed="true"]').inner_text() == "跟随系统"
    color("snow")
    page.emulate_media(color_scheme="dark")
    color("night")
    click("paperWhite")
    color("night")
    page.emulate_media(color_scheme="light")
    color("paper")
    click("theme-2")
    color("night")
    click("theme-1")
    color("paper")
    page.emulate_media(color_scheme="dark")
    click("paperWhite")
    color("snow")
    click("theme-0")
    color("night")
    for i, name in enumerate(["snow", "paper", "night"]):
        click(f"color-{i}")
        color(name)
    click("theme-1")
    color("paper")
    slider = loc("#transparency")
    percent(0)
    click("decrease")
    percent(0)
    click("increase")
    percent(1)
    click("decrease")
    percent(0)
    frame = loc(".prefFrame")
    background = "e=>getComputedStyle(e,'::before').backgroundImage"
    original = frame.evaluate(background)
    entry_color = loc(".navigation").evaluate("e=>getComputedStyle(e).color")
    slider.focus()
    for i in range(1, 41):
        k.press("ArrowRight")
        percent(i)
    click("increase")
    percent(40)
    assert frame.evaluate(background) != original
    assert loc(".navigation").evaluate("e=>getComputedStyle(e).color") == entry_color
    assert frame.evaluate(
        """n=>[n,...n.querySelectorAll('h1,h2,h3,p,.icon,.themeChoice')].every(e=>getComputedStyle(e).opacity==='1')"""
    )
    box = slider.bounding_box()
    x, y = center(slider)
    page.mouse.move(box["x"] + box["width"] - 8, y)
    page.mouse.down()
    page.mouse.move(x, y, steps=10)
    page.mouse.up()
    percent(20)
    slider.press("ArrowLeft")
    percent(19)
    click("motion")
    assert loc("html").get_attribute("data-motion") == "reduce"
    preview = frame.evaluate(background)
    click("nav-1")
    assert loc(".sidecut").is_visible()
    assert frame.evaluate(background) == preview
    assert (
        loc("#tools").evaluate(
            "n=>getComputedStyle(n).getPropertyValue('--panel-opacity')"
        )
        == ""
    )
    click("nav-4")
    percent(19)
    click("style-1")
    percent(19)
    click("nav-1")
    assert loc(".fields .flip").count() == 5 and not loc(".sidecut").count()
    click("record-2")
    k.press("Escape")
    assert not loc(".activeEditor").count()
    click("nav-4")
    click("resetpage")
    percent(0)
    color("night")
    assert loc("html").get_attribute("data-motion") == "full"
    assert action(page, "paperWhite").get_attribute("aria-checked") == "false"
    assert loc('.themeChoice[aria-pressed="true"]').inner_text() == "跟随系统"
    click("style-0")
    click("nav-0")
    assert loc(".startup").is_visible()
    click("nav-4")
    click("color-1")
    loc("#reviewToggle").click()
    loc(".reviewPanel select").select_option("slider")
    page.reload()
    assert loc("#transparency[data-highlight]").is_visible()
    color("paper")
    k.press("Escape")
    click("reset")
    click("nav-4")
    assert loc('.themeChoice[aria-pressed="true"]').inner_text() == "跟随系统"
    color("night")
    print(
        "主题跟随、浅色纸白、配色对比、透明度 0–40 全档与滑动、减少动画及两种样式通过"
    )


def order_controls(page, entry):
    page.goto(entry + "#overview")
    loc, k = page.locator, page.keyboard
    assert "展开排序" in loc(".keytips").inner_text()
    action(page, "preview-1").click()
    assert (
        loc(".rail").is_visible()
        and loc(".winList .ell:focus").inner_text() == "年度预算.xlsx"
    )
    action(page, "rise-1").focus()
    k.press("Enter")
    assert loc(".winList .ell").all_inner_texts() == [
        "年度预算.xlsx",
        "The Alpine Journal",
    ]
    k.press("ArrowDown")
    assert loc(".winList .ell:focus").inner_text() == "The Alpine Journal"
    k.press("Alt+ArrowUp")
    assert loc(".winList .ell").all_inner_texts() == [
        "The Alpine Journal",
        "年度预算.xlsx",
    ]
    assert loc(".winList .ell:focus").inner_text() == "The Alpine Journal"
    k.press("Alt+o")
    assert loc(".traybar .miniToggle:focus").count() == 1
    k.press("Alt+o")
    assert loc(".rail .miniToggle:focus").count() == 1
    action(page, "row-1").focus()
    k.press("Delete")
    assert loc(".winList .ell").all_inner_texts() == ["The Alpine Journal"]
    k.press("Control+z")
    assert loc(".winList .ell").count() == 2
    action(page, "select-2").focus()
    k.press("Alt+ArrowUp")
    assert "先勾选当前窗口，再调整顺序" in loc(".keytips").inner_text()
    k.press("Space")
    k.press("Alt+ArrowUp")
    assert "posts.ts" in loc(".winList .ell").nth(1).inner_text()
    assert loc(".tile:focus").get_attribute("data-do") == "select-2"
    k.press("Alt+o")
    assert loc(".tile:focus").get_attribute("data-do") == "select-2"
    k.press("Control+f")
    k.type("post")
    k.press("Alt+o")
    assert loc("#query:focus").input_value() == "post"
    assert loc(".winList .ell").all_inner_texts() == [
        "The Alpine Journal",
        "posts.ts",
        "年度预算.xlsx",
    ]
    print("Alt+O、缩略图、侧栏焦点、方向键、删除撤销及未选窗口反馈通过")


def many_windows(page, entry):
    k, loc = page.keyboard, page.locator
    for width, height in [(1280, 720), (960, 540)]:
        page.set_viewport_size(dict(width=width, height=height))
        page.goto(entry)
        action(page, "count-1").click()
        assert loc(".tile").count() == 20 and loc(".tile .token").count() == 12
        k.press("Control+f")
        k.type("excel")
        assert loc(".tile").count() == 15
        k.press("ArrowDown")
        for _ in range(14):
            k.press("ArrowRight")
        assert "14 版" in loc(".tile:focus").inner_text()
        assert loc(".tiles").evaluate("e=>e.scrollTop>0")
        k.press("Space")
        action(page, "style-0").click()
        assert "第 14 版" in loc(".winList .ell").last.inner_text()
        loc(".winList .line").last.hover()
        action(page, "rise-2").click()
        assert "14 版" in loc(".winList .ell").nth(1).inner_text()
        action(page, "style-1").click()
        action(page, "swap").click()
        assert "14 版" in loc(".preview .pane").first.get_attribute("title")
        assert action(page, "apply").bounding_box()["y"] < height - 20
        action(page, "apply").click()
        assert "14 版" in loc(".map .pane").first.get_attribute("title")
        assert "The Alpine Journal" in loc(".map .pane").last.get_attribute("title")
        page.wait_for_load_state("networkidle")
    print("窄视口、20 窗滚动、同应用标题、侧栏排序和底栏轮换通过")


def scenes(page, entry):
    loc = page.locator
    page.goto(entry)
    for name in ("overview", "settings", "drag"):
        action(page, "page-" + name).click()
        for style in [0, 1, 2]:
            action(page, "style-" + str(style)).click()
            assert loc("#product > *").count()
            assert loc("#product img").evaluate_all(
                "imgs=>Promise.all(imgs.map(i=>i.decode())).then(()=>imgs.every(i=>i.naturalWidth>0))"
            )
    action(page, "page-linked").click()
    for theme in (1, 2, 0):
        action(page, "color-" + str(theme)).click()
        assert (
            loc("html").get_attribute("data-color") == ["snow", "paper", "night"][theme]
        )
    for name in ("linked", "phone"):
        action(page, "page-" + name).click()
        action(page, "replace").click()
        assert "丙方报价" in loc("#product").inner_text()
        action(page, "detach").click()
        assert action(page, "detach").inner_text() == "重新联动"
    action(page, "page-linked").click()
    action(page, "scene-1").click()
    loc(".floatingTools").hover()
    action(page, "replace").click()
    assert loc(".desktopPair .shot").count() == 2
    action(page, "page-system").click()
    assert loc(".viewer .shot").count() == 2
    action(page, "toggleDoc").click()
    assert loc(".viewer .shot").count() == 1
    action(page, "stage").click()
    assert "输出已关闭" in loc(".viewer").inner_text()
    print("主题、原生对照、联动、移动端和演示通过")


def touch(page, entry):
    loc = page.locator

    def tap(name):
        action(page, name).tap()

    def fits():
        assert page.evaluate(
            "document.documentElement.scrollWidth<=document.documentElement.clientWidth"
        )
        box = loc("#product").bounding_box()
        assert box["x"] >= 0 and box["x"] + box["width"] <= page.viewport_size["width"]

    for width, height in [(390, 844), (320, 568), (667, 375)]:
        page.set_viewport_size(dict(width=width, height=height))
        page.goto(entry + "#phone")
        page.reload()
        page.evaluate("document.fonts.ready")
        fits()
        assert action(page, "replace").bounding_box()["height"] >= 44
        tap("replace")
        assert "丙方报价" in loc(".refPair.second").inner_text()
        tap("detach")
        assert "单独调整" in loc(".refPair.second").inner_text()
        tap("detach")
        assert "并排对照" in loc(".refPair.second").inner_text()
        tap("page-linked")
        fits()
        assert "乙方报价" in loc(".rightDoc").inner_text()
        tap("scene-1")
        tap("replace")
        tap("detach")
        assert action(page, "detach").inner_text() == "重新联动"
        tap("page-system")
        fits()
        tap("stage")
        assert "输出已关闭" in loc(".viewer").inner_text()
        tap("page-overview")
        fits()
        tap("select-2")
        loc(".traybar .miniToggle").tap()
        fits()
        assert action(page, "rise-2").evaluate(
            "n=>getComputedStyle(n.parentNode).opacity==='1'"
        )
        tap("rise-2")
        assert loc(".winList .ell").nth(1).inner_text() == "posts.ts"
        loc(".rail .miniToggle").tap()
        tap("apply")
        tap("undo")
        tap("page-settings")
        fits()
        tap("nav-0")
        assert loc(".startup h3").inner_text() == "手动启动"
        fits()
        tap("nav-2")
        tap("gap-3")
        assert "16 px" in loc(".layoutOptions").inner_text()
        tap("deflayout-2")
        tap("mod-2")
        assert loc(".modKeys .on").all_inner_texts() == ["Alt", "Shift"]
        tap("resetpage")
        assert loc(".modKeys .on").inner_text() == "Alt"
        fits()
        tap("nav-3")
        tap("liveGroup")
        assert action(page, "liveGroup").get_attribute("aria-checked") == "true"
        tap("resetpage")
        fits()
        tap("nav-4")
        tap("theme-2")
        tap("paperWhite")
        assert loc("html").get_attribute("data-color") == "night"
        tap("theme-1")
        assert loc("html").get_attribute("data-color") == "paper"
        tap("increase")
        assert loc("output").inner_text() == "1%"
        tap("decrease")
        assert loc("output").inner_text() == "0%"
        tap("motion")
        assert loc("html").get_attribute("data-motion") == "reduce"
        tap("resetpage")
        fits()
        tap("nav-5")
        assert loc(".diagnostics").count() == 2
        fits()
        tap("nav-1")
        tap("enable-0")
        tap("dragOn")
        assert not loc(".modKeys").count()
        loc(".prefBottom [data-do=page-drag]").tap()
        fits()
        assert "已停用" in loc("#guide .flag").inner_text()
        assert not loc(".touchTemplates,#dragToolkit,.z").count()
        loc("#guide [data-do=page-settings]").tap()
        tap("dragOn")
        loc(".prefBottom [data-do=page-drag]").tap()
        for i in range(6):
            loc(".touchTemplates button").nth(i).tap()
            assert (
                loc(".touchTemplates .on").inner_text()
                == ["两列", "主辅", "网格", "三列", "上下", "辅主"][i]
            )
        tap("busy")
        assert "无响应" in loc("#guide .toast").inner_text()
        tap("retry")
        tap("undodrop")
        tap("again")
        tap("unhold")
        assert "普通移动" in loc("#guide .toast").inner_text()
        fits()
    print("触控横竖屏、手机控制、排序、拖动提示与停用、联动及演示通过")


def navigation(page, entry):
    loc = page.locator
    page.goto(entry)
    loc('a[href="Workbench.html"]').click()
    loc('.tab[href="#pick"]').click()
    loc(".inspect-select").wait_for()
    loc(".prototype-link").click()
    loc(".traybar").wait_for()
    page.goto(entry + "#keys/undo")
    loc(".inspect-active[data-action=undo]").wait_for()
    print("工作台往返及定位通过")


def isolated(page, entry):
    page.goto(entry + "#keys/undo")
    page.locator(".traybar").wait_for()
    assert not page.locator("a[href]").count()
    page.evaluate("document.fonts.ready")
    assert page.evaluate("Array.from(document.fonts).every(f=>f.status==='loaded')")
    assert page.locator("#licenses").count()
    print("单文件字体、旧链接回退和导航通过")


def verify():
    parser = argparse.ArgumentParser()
    parser.add_argument("--channel", choices=["msedge", "chrome", "chromium"])
    parser.add_argument("--standalone", type=Path)
    args = parser.parse_args()
    entry = (args.standalone or root / "PaneSet.html").resolve().as_uri()
    with sync_playwright() as pw:
        browser = pw.chromium.launch(
            headless=True,
            channel=args.channel,
            args=[
                "--disable-background-networking",
                "--disable-sync",
                "--disable-extensions",
                "--disable-component-update",
            ],
        )
        for run in (
            review,
            drag,
            selection,
            settings,
            sample_drag,
            preference_pages,
            appearance,
            order_controls,
            many_windows,
            scenes,
            touch,
            isolated if args.standalone else navigation,
        ):
            errors = []
            page = browser.new_page(
                offline=True,
                has_touch=run == touch,
                is_mobile=run == touch,
                device_scale_factor=2 if run == touch else 1,
                viewport=dict(width=1366, height=950),
                reduced_motion="no-preference" if run == selection else "reduce",
            )
            page.set_default_timeout(3000)
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.on(
                "request",
                lambda req: (
                    errors.append(req.url[:50])
                    if req.url.startswith("http")
                    or (
                        args.standalone
                        and req.url.split("#")[0] != entry
                        and not req.url.startswith(("blob:", "data:"))
                    )
                    else None
                ),
            )
            page.on(
                "requestfailed", lambda req: errors.append((req.url[:100], req.failure))
            )
            try:
                run(page, entry)
                assert not errors, errors
            except Exception:
                print(
                    run.__name__,
                    page.url,
                    errors,
                    page.locator("body").inner_text()[:300],
                )
                raise
            page.close()
        browser.close()


if __name__ == "__main__":
    verify()
