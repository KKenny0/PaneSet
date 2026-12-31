import ctypes
from functools import partial
import json
import os
from pathlib import Path
import subprocess
import sys

import win32con as wc
import win32gui as gui
import win32process

from paper_preview_e2e import USER, locate, main, wait
from stage_e2e import request


def size(hwnd):
    _, _, w, h = gui.GetClientRect(hwnd)
    dpi = USER.GetDpiForWindow(ctypes.c_void_p(hwnd))
    assert dpi and w > 0 and h > 0, (hwnd, w, h, dpi)
    return w * 96 / dpi, h * 96 / dpi


def click(hwnd, x, y, *, send=gui.SendMessage):
    w, h = size(hwnd)
    assert 0 <= x < w and 0 <= y < h, (hwnd, w, h, x, y)
    scale = USER.GetDpiForWindow(ctypes.c_void_p(hwnd)) / 96
    pos = round(x * scale) | round(y * scale) << 16
    send(hwnd, wc.WM_LBUTTONDOWN, wc.MK_LBUTTON, pos)
    send(hwnd, wc.WM_LBUTTONUP, 0, pos)


def press(hwnd, vk):
    gui.SendMessage(hwnd, wc.WM_KEYDOWN, vk, 1)
    gui.SendMessage(hwnd, wc.WM_KEYUP, vk, 0xC0000001)


def check_isolation(pid, children, env, windows, hud, host):
    gui.SendMessageTimeout(host, wc.WM_NULL, 0, 0, wc.SMTO_ABORTIFHUNG, 5000)
    processes = {p.name().lower(): p for p in children}
    assert len(children) == 2 and set(processes) == {
        "panesetd.exe",
        "paneset-watchdog.exe",
    }
    daemon = processes["panesetd.exe"]
    watchdog = processes["paneset-watchdog.exe"].cmdline()
    state = Path(env["PANESET_STATE_DIR"])
    assert int(watchdog[watchdog.index("--pid") + 1]) == daemon.pid
    assert Path(watchdog[watchdog.index("--state") + 1]) == state / "watchdog.json"
    args = daemon.cmdline()
    assert args[args.index("--socket") + 1] == env["PANESET_IPC_SOCKET"]
    assert Path(args[args.index("--state-dir") + 1]) == state
    assert "--enable-stage" not in args
    view = request(env["PANESET_IPC_SOCKET"], "overview")
    assert {w["identity"]["id"] for w in view["windows"]} == set(windows)
    assert all(
        win32process.GetWindowThreadProcessId(w)[1] == os.getpid() for w in windows
    )
    assert not view["snapshots"] and not gui.IsWindowVisible(hud)
    overlay = locate(pid, "PaneSetDragOverlayWindow")
    style = gui.GetWindowLong(overlay, wc.GWL_EXSTYLE)
    assert style & wc.WS_EX_TRANSPARENT and style & wc.WS_EX_NOACTIVATE
    assert gui.GetWindow(overlay, wc.GW_OWNER) == host
    assert not gui.IsWindowVisible(overlay)
    gui.SendMessage(host, wc.WM_APP + 0x56, windows[0], 0)
    gui.SendMessage(host, wc.WM_TIMER, 72, 0)
    assert not gui.IsWindowVisible(overlay), "未拖动时显示了投放预览"
    gui.SendMessage(host, wc.WM_APP + 0x57, windows[0], 0)
    assert not request(env["PANESET_IPC_SOCKET"], "overview")["snapshots"]


def settings_tab(panel, index):
    w, h = size(panel)
    if w >= 724 and h >= 400:
        click(panel, 90, 97 + index * 46)
        left, top, right = 214, 66, w - 20
    else:
        cols = 3 if w < 506 else 6
        click(panel, 10 + (index + 0.5) * (w - 20) / cols, 68)
        left, top, right = 12, 130 if cols == 3 else 94, w - 12
    inset = 24 if right - left >= 500 else 14
    return left + inset, top, right - inset, h - 70


def reveal(panel, top, bottom, offset):
    press(panel, wc.VK_HOME)
    y = top + offset
    while y >= bottom - 5:
        gui.SendMessage(panel, wc.WM_MOUSEWHEEL, (-120 & 0xFFFF) << 16, 0)
        y -= 54
    assert top <= y < bottom
    return y


def record_shortcut(panel):
    left, top, right, bottom = settings_tab(panel, 1)
    stacked = right - left < 550
    x = (left + right) / 2 if stacked else right - 96
    y = reveal(panel, top, bottom, 115 if stacked else 74)
    click(panel, x, y)


def check_home(pid, host, hud, hotkey):
    home = locate(pid, "PaneSetTrayPopoverWindow")
    for slot in (5, 1):
        gui.PostMessage(host, wc.WM_APP + 0x53, 0, 0)
        wait(lambda: gui.IsWindowVisible(home))
        press(home, wc.VK_HOME)
        if slot == 1:
            press(home, wc.VK_DOWN)
        press(home, wc.VK_RETURN)
        wait(lambda: not gui.IsWindowVisible(home) and gui.IsWindowVisible(hud))
        hotkey(slot)
        wait(lambda: not gui.IsWindowVisible(hud))
    print("托盘首页前两项分别打开本屏和全部屏幕，原快捷键关闭同一范围", flush=True)


def saved(settings, **fields):
    def read():
        data = json.loads(settings.read_bytes())
        if all(data.get(k) == v for k, v in fields.items()):
            return data

    try:
        return wait(read)
    except TimeoutError:
        raise AssertionError((fields, json.loads(settings.read_bytes()))) from None


def check_layout(host, panel, settings):
    gui.PostMessage(host, wc.WM_APP + 0x54, 0, 0)
    wait(lambda: gui.IsWindowVisible(panel))
    left, top, right, bottom = settings_tab(panel, 2)
    width = right - left
    narrow = width < 458
    layout_y = reveal(panel, top, bottom, 104 if narrow else 80)
    click(panel, right - (width if narrow else 328) * 3 / 8, layout_y)
    saved(
        settings,
        default_layout="main-and-others",
        drag_enabled=True,
        drag_modifier="ctrl-shift",
    )
    key_y = reveal(panel, top, bottom, (240 if narrow else 202) + 114)
    x, span = (right - 244, 244) if width >= 500 else (left, min(280, width))
    for index, expected in [
        (1, "ctrl-alt-shift"),
        (3, "ctrl-alt-shift-win"),
        (1, "ctrl-shift-win"),
        (3, "ctrl-shift"),
    ]:
        click(panel, x + (index + 0.5) * (span + 8) / 4 - 4, key_y)
        saved(settings, drag_modifier=expected, default_layout="main-and-others")
    press(panel, wc.VK_ESCAPE)
    wait(lambda: not gui.IsWindowVisible(panel))
    print("主辅布局与拖动修饰键已保存，覆盖 Ctrl、Alt、Shift、Win 组合", flush=True)


def check_defaults(host, panel, settings):
    gui.PostMessage(host, wc.WM_APP + 0x54, 0, 0)
    wait(lambda: gui.IsWindowVisible(panel))
    _, _, right, bottom = settings_tab(panel, 1)
    click(panel, right - 25, bottom + 31)
    data = saved(
        settings,
        drag_modifier="ctrl-shift",
        default_layout="main-and-others",
        hotkeys=default_hotkeys(),
    )
    assert data["drag_enabled"]
    settings_tab(panel, 2)
    click(panel, right - 25, bottom + 31)
    saved(settings, default_layout="automatic", gap_px=12, hotkeys=data["hotkeys"])
    press(panel, wc.VK_ESCAPE)
    wait(lambda: not gui.IsWindowVisible(panel))


def default_hotkeys():
    return {
        name: {"enabled": True, "combo": {"modifiers": bits, "vk": vk}}
        for name, bits, vk in [
            ("screen_select", 6, ord("2")),
            ("screen_all", 6, ord("1")),
            ("summon", 3, wc.VK_SPACE),
            ("mru2", 3, ord("2")),
            ("undo", 3, ord("Z")),
        ]
    }


def select_columns(hud, w, h, pad):
    gap = max(8, pad - 4)
    top = pad + 40 + gap
    height = h - 2 * (pad + gap) - 76
    body = w - 2 * pad
    if body < 760:
        rail = min(266, max(212, body * 0.4), body * 0.55)
    elif body < 980:
        rail = 282
    else:
        rail = max(308, min(362, round(body * 0.27)))
    compact = height < 398 or rail < 278
    inset = 8 if compact else 14
    inside = height - 2 * inset
    preview = min(int(inside * 0.59), 198 if compact else 230, max(64, inside - 72))
    x = w - pad - 2 * inset - (rail - 4 * inset) * 5 / 8
    y = top + inset + preview - (18 if preview < 140 else inset + 17)
    click(hud, x, y)


def check_selection(pipe, hud, windows, hotkey, key, restore, moved, expect_focus):
    history = request(pipe, "overview")["snapshots"]
    hotkey(1)
    wait(lambda: gui.IsWindowVisible(hud))
    expect_focus(hud)
    key(wc.VK_RIGHT)
    key(wc.VK_SPACE)
    key(wc.VK_RIGHT)
    key(wc.VK_SPACE)
    key(wc.VK_ESCAPE)
    wait(lambda: not gui.IsWindowVisible(hud))
    assert not moved() and request(pipe, "overview")["snapshots"] == history
    for undo in (False, True):
        view = request(pipe, "overview")
        previous = gui.GetForegroundWindow()
        ordered = sorted(
            view["windows"],
            key=lambda w: (
                w["identity"]["id"] != previous,
                w["bounds"]["y"],
                w["bounds"]["x"],
            ),
        )
        ids = [w["identity"]["id"] for w in ordered]
        assert set(ids) == set(windows)
        hotkey(1)
        wait(lambda: gui.IsWindowVisible(hud))
        expect_focus(hud)
        w, h = size(hud)
        assert w <= 1295 and h <= 801, (w, h)
        if w >= 1100:
            assert h <= 591, (w, h)
        gui.SendMessage(hud, wc.WM_CHAR, ord("空"), 1)
        press(hud, wc.VK_ESCAPE)
        assert gui.IsWindowVisible(hud) and not moved()
        pad = 10 if h < 480 or w < 760 else 16 if w < 1100 else 24
        if not undo:
            select_columns(hud, w, h, pad)
        if previous not in windows:
            key(ord("Q"))
        if w >= 1100:
            key(ord("W"))
        else:
            key(wc.VK_RIGHT)
            key(wc.VK_SPACE)
        if undo:
            key(wc.VK_RIGHT)
            key(wc.VK_SPACE)
            hotkey(3)
            key(wc.VK_LEFT)
        hotkey(2)
        if undo:
            hotkey(3)
            key(wc.VK_LEFT)
            key(wc.VK_SPACE)
            hotkey(3)
        gui.PostMessage(hud, wc.WM_IME_STARTCOMPOSITION, 0, 0)
        hotkey(3)
        gui.PostMessage(hud, wc.WM_IME_ENDCOMPOSITION, 0, 0)
        key(wc.VK_ESCAPE)
        if undo:
            click(hud, w - pad - 66, h - pad - 18, send=gui.PostMessage)
        else:
            key(wc.VK_RETURN)
        wait(lambda: not gui.IsWindowVisible(hud))
        restore(
            {2},
            "Ctrl+Z 撤销误选、移除与排序" if undo else "Alt+↑ 调整排布顺序",
            main_first=undo,
            expected_order=ids[:2] if undo else ids[:2][::-1],
        )
        assert request(pipe, "overview")["snapshots"] == view["snapshots"]


def check_drag_preview(env):
    result = subprocess.run(
        [
            "cargo",
            "test",
            "--offline",
            "--locked",
            "-p",
            "paneset-win-ui",
            "--features",
            "panels-preview",
            "--lib",
            "--",
            "--test-threads=1",
            "--format=pretty",
            "drag_overlay::",
            "settings::tests::drag_modifier_exact_matching_rejects_extra_keys",
        ],
        cwd=Path(__file__).resolve().parents[1],
        env=env,
        creationflags=subprocess.CREATE_NO_WINDOW,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf8",
        errors="replace",
        timeout=300,
    )
    if result.returncode:
        raise AssertionError(result.stdout)
    for test in [
        "drag_overlay_is_click_through_non_activating_and_renders_cleanly",
        "drop_labels_and_cancel_hint_fit_the_visible_work_area",
        "drag_modifier_exact_matching_rejects_extra_keys",
    ]:
        assert f"::{test} ... ok" in result.stdout, result.stdout
    print("独立桌面原生拖动预览、点击穿透、高 DPI 提示与额外修饰键检查通过", flush=True)


def run():
    from keyboard_e2e import check

    if not __debug__:
        raise RuntimeError(
            "隔离检查需要启用 Python 断言，请移除 -O 和 PYTHONOPTIMIZE。"
        )
    return main(__file__, partial(check, panels=True))


if __name__ == "__main__":
    sys.exit(run())
