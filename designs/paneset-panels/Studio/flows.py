from playwright.sync_api import sync_playwright
from pathlib import Path
import sys

out = Path(__file__).resolve().parent.parent


def play(p):
    return p.chromium.launch(
        channel="msedge" if sys.platform == "win32" else None,
        headless=True,
        args=[
            "--disable-background-networking",
            "--disable-sync",
            "--disable-default-apps",
            "--no-first-run",
            "--disable-extensions",
            "--disable-component-update",
            "--no-pings",
            "--disable-lcd-text",
            "--font-render-hinting=none",
        ],
    )


def htmlp(page, f):
    page.goto(Path(f).absolute().as_uri(), wait_until="load")
    page.evaluate("document.fonts.ready")


def test(p, theme, motion, results):
    p.set_default_timeout(2800)
    htmlp(p, out / "Workbench.html")
    if theme == "dark":
        p.locator(".theme-tools button").first.click()

    def refresh():
        p.reload()
        assert p.locator("html").get_attribute("data-theme") == theme
        assert p.locator("body").get_attribute("data-motion") == (
            "reduce" if motion == "reduce" else "full"
        )

    k = p.keyboard
    m = p.mouse
    ev = p.evaluate
    loc = p.locator

    def go(name):
        p.locator('.tab[href="#' + name + '"]').click()
        p.wait_for_selector('main[data-screen="' + name + '"]')
        ev("new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))")
        p.mouse.move(0, 0)

    def hit(label):
        p.get_by_role("button", name=label, exact=True).first.click()

    def clear(name):
        p.wait_for_function(
            "n=>document.querySelector('.ps-presentation').dataset.state===n", arg=name
        )
        if name != "live":
            assert not loc(".ps-output .ps-content").count()

    def pull(sel, dx, dy):
        grip = loc(sel).first
        box = grip.bounding_box()
        x = box["x"] + box["width"] * 0.5
        y = box["y"] + box["height"] * 0.5
        m.move(x, y)
        m.down()
        m.move(x + dx, y + dy, steps=10)
        m.up()

    def settled(mode):
        p.wait_for_function(
            """v=>document.querySelector('.sample-hold .ps-relation').dataset.mode===v &&
   document.querySelector('.sample-hold .ps-joint').dataset.separated===(v==='linked'?'no':'yes') &&
   document.querySelector('.ps-reference .ps-joint').dataset.separated===(v==='linked'?'no':'yes')""",
            arg=mode,
        )

    settled("linked")
    hit("关闭照片背景")
    assert not loc(".live-panel.ps-fog").count()
    hit("显示照片背景")
    assert loc(".live-panel.ps-fog").count() == 1
    hit("慢放")
    hit("独立")
    settled("apart")
    assert not loc(".sample-hold .ps-number:visible").count()
    hit("已选")
    settled("selected")
    assert loc(".sample-hold .ps-number:visible").count() == 2
    hit("联动")
    p.wait_for_timeout(85)
    hit("已选")
    p.wait_for_timeout(82)
    hit("联动")
    settled("linked")
    p.wait_for_timeout(680 if motion == "no-preference" else 40)
    pull(".sample-hold .ps-pull", 54, 0)
    settled("selected")
    pull(".sample-hold .ps-pull", -54, 0)
    settled("linked")
    hit("竖排")
    p.wait_for_timeout(260)
    pull(".sample-hold .ps-pull", 0, 54)
    settled("selected")
    hit("重新连接")
    settled("linked")
    hit("横排")
    hit("换一份报价")
    assert "丙方" in loc(".sample-hold .ps-clip").last.text_content()
    k.press("Control+z")
    assert "乙方" in loc(".ps-pane-aux").text_content()
    k.press("Alt+g")
    settled("selected")
    k.press("Alt+g")
    settled("linked")
    slide = loc(".geo-controls input").last
    for v, mode in [(0, "no"), (77, "no"), (78, "yes"), (100, "yes")]:
        slide.evaluate("(s,i)=>{s.value=i;s.dispatchEvent(new Event('input'))}", v)
        assert loc(".geometry .ps-joint").get_attribute("data-separated") == mode
    hit("重置")
    assert slide.input_value() == "0"
    go("research")
    hit("显示对齐线")
    assert loc(".method-columns.guides").count()
    hit("紧凑")
    assert loc(".method-columns.dense").count()
    hit("编辑器与终端联动")
    assert "各自移动" in loc(".method-unit h3").nth(1).text_content()
    hit("编辑器与终端联动")
    hit("舒展")
    go("pick")
    for key in ["w", "e", "Alt+2"]:
        k.press(key)
    assert loc(".ps-tile .ps-number:visible").count() == 3
    assert loc(".ps-mini-cell").all_text_contents() == ["1", "2", "3"]
    order = loc(".ps-order-row .ps-clip")
    original = order.all_text_contents()
    k.press("Alt+s")
    assert order.all_text_contents() == original[1:] + original[:1]
    assert loc(".ps-miniature").get_attribute("aria-label") == "独立排布 · 3 窗"
    k.press("Control+z")
    assert order.all_text_contents() == original
    k.press("Control+z")
    assert order.all_text_contents() == original[:2]
    k.press("e")
    k.press("Alt+g")
    assert loc(".ps-miniature").get_attribute("aria-label") == "预览联动 · 3 窗"
    k.press("Enter")
    assert loc(".ps-frame").count() == 3
    k.press("Control+z")
    assert loc(".ps-tile").count() == 6
    k.press("Escape")
    k.press("Control+Shift+2")
    assert loc(".ps-tile").count() == 4
    k.press("Control+Shift+1")
    assert loc(".ps-frame").count() == 4
    k.press("Escape")
    k.press("Escape")
    k.press("Control+f")
    k.insert_text("报价")
    assert loc(".ps-tile").count() == 2
    k.press("Shift+Enter")
    assert ev("document.activeElement.type==='search'")
    k.press("Escape")
    k.press("Escape")
    go("drop")
    left = loc(".ps-drop-pair .ps-frame").first
    right = loc(".ps-drop-pair .ps-frame").last

    def readright():
        return right.locator(".ps-clip").text_content()

    def drag(pressed=True):
        a = loc(".ps-draggable").bounding_box()
        b = right.bounding_box()
        if pressed:
            k.down("Control")
            k.down("Shift")
        m.move(a["x"] + 26, a["y"] + 20)
        m.down()
        m.move(b["x"] + b["width"] * 0.6, b["y"] + b["height"] * 0.44, steps=5)

    def end():
        m.up()
        k.up("Shift")
        k.up("Control")

    size = left.bounding_box()
    drag(False)
    m.up()
    assert "乙方" in readright()
    drag()
    p.wait_for_selector(".ps-drop-indicator:visible")
    dif = []
    for _ in range(12):
        pos = left.bounding_box()
        dif.extend(abs(pos[q] - size[q]) for q in pos)
        p.wait_for_timeout(20)
    assert max(dif) < 0.05
    k.press("Escape")
    end()
    assert "乙方" in readright()
    drag()
    k.down("Alt")
    m.up()
    k.up("Alt")
    k.up("Shift")
    k.up("Control")
    assert "乙方" in readright()
    drag()
    end()
    assert "丙方" in readright()
    k.press("Control+z")
    assert "乙方" in readright()
    k.press("Enter")
    assert "丙方" in readright()
    go("keys")
    assert loc(".ps-key-list .ps-key-button").count() == 5
    toggle = p.get_by_role("switch", name="启用本屏选窗", exact=True)
    toggle.click()
    assert toggle.get_attribute("aria-checked") == "false"
    go("pick")
    k.press("Control+Shift+2")
    assert loc(".ps-tile").count() == 6
    go("keys")
    toggle.click()
    hit("更改本屏选窗")
    k.press("Control+Alt+Space")
    assert "已占用" in loc(".ps-edit-note").first.text_content()
    k.press("Control+Shift+1")
    assert "已占用" in loc(".ps-edit-note").first.text_content()
    k.press("Escape")
    hit("更改本屏选窗")
    k.press("Alt+2")
    assert "已占用" in loc(".ps-edit-note").first.text_content()
    k.press("Control+Shift+8")
    assert "8" in loc(".ps-key-button").first.text_content()
    hit("Ctrl")
    go("pick")
    k.press("Control+Shift+2")
    assert loc(".ps-tile").count() == 6
    k.press("Control+Shift+8")
    assert loc(".ps-tile").count() == 4
    k.press("Control+Alt+2")
    assert loc(".ps-frame").count() == 2
    go("drop")
    assert "Ctrl" not in loc(".ps-notice").text_content()
    drag()
    end()
    assert "乙方" in readright()
    k.down("Shift")
    drag(False)
    m.up()
    k.up("Shift")
    assert "丙方" in readright()
    go("keys")
    assert "8" in loc(".ps-key-button").first.text_content()
    hit("恢复示例键位")
    go("pick")
    k.press("Control+Shift+2")
    assert loc(".ps-tile").count() == 4
    k.press("Control+Alt+Space")
    assert loc(".ps-tile").count() == 6
    k.press("Control+Alt+2")
    assert loc(".ps-frame").count() == 2
    k.press("Control+Alt+z")
    assert loc(".ps-tile").count() == 6
    go("stage")
    clear("live")
    assert loc(".ps-output .ps-content").count() == 2
    hit("暂停输出")
    clear("paused")
    hit("继续输出")
    clear("live")
    loc(".ps-source").nth(1).evaluate(
        """b=>{b.click();if(document.querySelector('.ps-output .ps-content'))throw Error('old content visible')}"""
    )
    clear("live")
    assert loc(".ps-output .ps-content").count() == 1
    hit("乙方报价.pdf")
    hit("停止")
    clear("off")
    p.wait_for_timeout(260)
    clear("off")
    hit("打开输出")
    clear("live")
    go("phone")
    grants = loc(".ps-host-source")
    current = loc('.ps-host-source[data-current="true"]')
    assert grants.count() == 3 and "乙方报价" in current.text_content()
    assert all(
        grants.nth(i).get_attribute("data-id") == str(x)
        for i, x in enumerate([0, 1, 3])
    )
    assert "14:32" in loc(".ps-reference-strip").text_content()
    hit("请求输入")
    hit("允许本次输入")
    loc("input.ps-note-field").fill("核对单价")
    hit("保存")
    assert "核对单价" in loc(".ps-host").text_content()
    hit("请求输入")
    hit("允许本次输入")
    hit("丙方报价")
    assert not loc("input.ps-note-field").count()
    assert (
        "丙方报价" in current.text_content()
        and "核对单价" not in loc(".ps-host-program").text_content()
    )
    assert "14:32" in loc(".ps-reference-strip").text_content()
    hit("取消固定")
    assert not loc(".ps-reference-strip").count()
    hit("固定预算金额")
    assert "参考值已固定" in grants.first.text_content()
    hit("请求输入")
    hit("拒绝")
    assert "拒绝" in loc(".ps-device").text_content()
    hit("断开连接")
    assert not loc(".ps-device .ps-content").count()
    assert current.count() == 0 and not loc(".ps-reference-strip").count()
    hit("重新连接")
    assert "仅查看" in loc(".ps-device").text_content()
    assert not loc(".ps-reference-strip").count()
    go("values")
    loc(".ps-search input").fill("joint-break")
    assert loc(".token-row").count() == 1
    loc('.token-tabs button[data-id="color"]').click()
    assert p.url.endswith("#values/color")
    refresh()
    loc(".token-row").first.wait_for()
    assert loc(".token-row").count() > 1
    go("components")
    loc(".lib-side input").fill("KeyEditor")
    assert loc(".lib-menu button:visible").count() == 1
    loc(".lib-menu button:visible").click()
    assert p.url.endswith("#components/KeyEditor")
    refresh()
    loc(".component-info").wait_for()
    assert loc(".lib-select").input_value() == "KeyEditor"
    go("keys")
    loc('a[href="#keys/compare"]').click()
    loc(".compare-tone code").first.wait_for()
    refresh()
    loc(".compare-tone code").first.wait_for()
    samples = loc(".compare-tone code").all_text_contents()
    assert samples == (
        ["#F1F2EE", "#FEFEFE", "#FEFEFE"]
        if theme == "light"
        else ["#202629", "#25272D", "#25272D"]
    )
    slider = loc(".compare-image input")
    slider.focus()
    k.press("Home")
    assert slider.input_value() == "0" and not loc(".compare-seam").is_visible()
    k.press("End")
    assert slider.input_value() == "100" and not loc(".compare-seam").is_visible()
    k.press("ArrowLeft")
    assert slider.input_value() == "99" and loc(".compare-seam").is_visible()
    loc(".native-compare .ps-option").nth(1).click()
    assert 0 < int(slider.input_value()) < 100
    assert loc(".compare-image img").evaluate_all(
        "imgs => imgs.length===2 && imgs.every(i=>i.naturalWidth===880 && i.naturalHeight===660)"
    )
    loc(".compare-intro .ps-jump").click()
    loc(".inspect-select").wait_for()
    assert p.url.endswith("#keys")
    for scene, count in [
        ("keys", 6),
        ("pick", 6),
        ("drop", 4),
        ("stage", 3),
        ("phone", 3),
    ]:
        go(scene)
        picker = loc(".inspect-select")
        items = picker.locator("option").evaluate_all("opts=>opts.map(o=>o.value)")
        assert len(items) == count + 1
        for item in items[1:]:
            picker.select_option(item)
            assert loc(".inspect-active").count() == 1, (scene, item)
            assert p.url.endswith(f"#{scene}/{item}")
            assert loc(".inspect-ref code").text_content() == f"#{scene}/{item}"
        picker.select_option("")
        assert not loc(".inspect-active").count()
    go("keys")
    loc(".inspect-select").select_option("undo")
    refresh()
    loc(".inspect-active[data-action=undo]").wait_for()
    assert loc(".inspect-ref a").get_attribute("href") == "#components/KeyEditor"
    loc(".inspect-ref a").click()
    assert loc(".lib-select").input_value() == "KeyEditor"
    results.append(
        dict(
            theme=theme,
            motion=motion,
            width=p.viewport_size["width"],
            max_drift=max(dif),
        )
    )


with sync_playwright() as pl:
    b = play(pl)
    errors = []
    net = []
    results = []
    for theme in ["light", "dark"]:
        for mot in ["no-preference", "reduce"]:
            p = b.new_page(
                viewport=dict(width=1366, height=960), reduced_motion=mot, offline=True
            )
            p.on("pageerror", lambda e: errors.append(str(e)[:160]))
            p.on(
                "request",
                lambda r: net.append(r.url[:32]) if r.url.startswith("http") else None,
            )
            try:
                test(p, theme, mot, results)
            except Exception:
                print(
                    "failed",
                    theme,
                    mot,
                    p.url,
                    p.evaluate("document.activeElement.outerHTML.slice(0,110)"),
                    errors,
                )
                raise
            p.close()
            print(results[-1])
    b.close()
    assert not (errors or net), (errors, net)
