import re


def review(page, entry):
    loc = page.locator
    page.goto(entry + "#overview")
    page.evaluate("document.fonts.ready")
    assert loc(".palette button").evaluate_all(
        "items=>items.map(el=>getComputedStyle(el).backgroundColor)"
    ) == ["rgb(254, 254, 254)", "rgb(250, 251, 248)", "rgb(37, 39, 45)"]
    for scene, example, width in [
        ("overview", "number.2", 1366),
        ("settings", "drag-keys", 1280),
        ("drag", "release", 1100),
        ("linked", "controls", 950),
        ("system", "output", 1024),
        ("phone", "replace", 390),
    ]:
        page.set_viewport_size({"width": width, "height": 900})
        loc(f'[data-do="page-{scene}"]').first.click()
        if scene == "settings":
            loc('[data-do="color-1"]').click()
        loc("#reviewToggle").click()
        menu = loc(".reviewPanel select")
        values = menu.locator("option").evaluate_all("els=>els.map(el=>el.value)")
        assert example in values, (scene, values)
        for value in values:
            menu.select_option(value)
            assert loc("[data-highlight]").count() == 1
            assert loc("[data-highlight]").is_visible(), (scene, value)
            assert re.search(
                r" · [1-9]\d* × [1-9]\d* px$", loc(".reviewMetrics").inner_text()
            ), (scene, value, loc(".reviewMetrics").inner_text())
        menu.select_option(example)
        address = loc(".reviewPanel input").input_value()
        assert address.startswith("PaneSet.html#" + scene + "~" + example + "~"), (
            address
        )
        assert re.fullmatch(r"PaneSet\.html#[\w.~-]+", address), address
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), (
            scene,
            width,
        )
        if loc(".reviewMetrics a").count():
            part = loc(".reviewMetrics a").inner_text()
            assert (
                loc(".reviewMetrics a").get_attribute("href")
                == "Workbench.html#components/" + part
            )
        page.reload()
        assert loc(".reviewPanel input").input_value() == address
        assert loc("[data-highlight]").is_visible()
        assert menu.input_value() == example
        if scene == "settings":
            assert page.evaluate("document.documentElement.dataset.color") == "paper"
        page.keyboard.press("Escape")
        assert not loc(".reviewPanel").count() and not loc("[data-highlight]").count()
        assert page.url.endswith("#" + scene)
    page.set_viewport_size({"width": 1440, "height": 920})
    loc('[data-do="page-overview"]').first.click()
    page.keyboard.press("Alt+o")
    loc("#reviewToggle").click()
    loc(".winList").click()
    assert loc(".reviewPanel select").input_value() == "order"
    page.reload()
    assert loc(".winList[data-highlight]").is_visible()
    loc("#reviewToggle").click()
    page.keyboard.press("Alt+o")
    assert loc(".traybar").is_visible()
    loc('[data-do="select-2"]').click()
    page.keyboard.press("Alt+2")
    page.keyboard.press("Alt+g")
    loc("#reviewToggle").click()
    loc(".reviewPanel select").select_option("number.3")
    selected = loc(".reviewPanel input").input_value()
    page.reload()
    assert loc(".reviewPanel input").input_value() == selected
    assert loc("[data-highlight]").inner_text() == "3"
    assert loc('[data-do="link"]').first.get_attribute("aria-checked") == "true"
    page.keyboard.press("Escape")
    loc('[data-do="page-settings"]').first.click()
    for action, key in (("occupied", "conflict"), ("tryDrag", "trial")):
        loc(f'[data-do="{action}"]').first.click()
        loc("#reviewToggle").click()
        loc(".reviewPanel select").select_option(key)
        page.reload()
        assert loc(".reviewPanel select").input_value() == key
        assert loc("[data-highlight]").is_visible()
        page.keyboard.press("Escape")
    print("六场景元素定位、主题、尺寸、复制内容、刷新、选窗顺序、冲突和试拖通过")
