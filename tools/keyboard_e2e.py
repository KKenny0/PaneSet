import ctypes
from ctypes import wintypes
import json
import os
import subprocess
import sys
import threading
import time

import psutil
import win32api
import win32con as wc
import win32gui as gui
import win32process

from paper_preview_e2e import USER, close, desktop_name, locate, main, wait
from stage_e2e import close_window, create_windows, request, send

DWM = ctypes.WinDLL("dwmapi")
# 原生视觉测试同时使用 F13～F17，独立桌面之间也可能竞争全局热键。
KEYS = {
    "summon": wc.VK_F20,
    "mru2": wc.VK_F21,
    "screen_all": wc.VK_F22,
    "undo": wc.VK_F23,
    "screen_select": wc.VK_F24,
}


class GuiThreadInfo(ctypes.Structure):
    _fields_ = [
        ("size", wintypes.DWORD),
        ("flags", wintypes.DWORD),
        ("active", wintypes.HWND),
        ("focus", wintypes.HWND),
        ("capture", wintypes.HWND),
        ("menu_owner", wintypes.HWND),
        ("move_size", wintypes.HWND),
        ("caret", wintypes.HWND),
        ("caret_rect", wintypes.RECT),
    ]


def expect_focus(hwnd):
    gui.SendMessage(hwnd, wc.WM_NULL, 0, 0)
    tid, _ = win32process.GetWindowThreadProcessId(hwnd)
    info = GuiThreadInfo(ctypes.sizeof(GuiThreadInfo))
    if not USER.GetGUIThreadInfo(tid, ctypes.byref(info)):
        raise ctypes.WinError(ctypes.get_last_error())
    assert info.active == info.focus == hwnd, (
        "窗口未取得键盘焦点",
        hwnd,
        info.active,
        info.focus,
    )


def bounds(hwnd):
    rect = wintypes.RECT()
    if DWM.DwmGetWindowAttribute(
        ctypes.c_void_p(hwnd), 9, ctypes.byref(rect), ctypes.sizeof(rect)
    ):
        return gui.GetWindowRect(hwnd)
    return rect.left, rect.top, rect.right, rect.bottom


def check_zones(pipe, windows, before, gap):
    view = request(pipe, "overview")
    hwnd = windows[0]
    source = next(w for w in view["windows"] if w["identity"]["id"] == hwnd)
    start = {
        k: source[k] for k in ("bounds", "normal_bounds", "display_id", "maximized")
    }
    target = next(
        (d for d in view["displays"] if d["id"] != start["display_id"]),
        view["displays"][0],
    )
    area = target["work_area"]
    left, top = area["x"], area["y"]
    width, height = area["width"], area["height"]
    right, bottom = left + width, top + height
    half = (width - gap) // 2
    third = (width - 2 * gap) // 3
    second_end = left + (width - 2 * gap) * 2 // 3 + gap
    main = (width - gap) * 2 // 3
    half_row = (height - gap) // 2
    rows = [(top, top + half_row), (top + half_row + gap, bottom)]
    full = [(top, bottom)]
    duo = [(left, left + half), (left + half + gap, right)]
    placements = [
        ("two-columns", duo, full),
        ("main-and-side", [(left, left + main), (left + main + gap, right)], full),
        ("grid", duo, rows),
        (
            "three-columns",
            [
                (left, left + third),
                (left + third + gap, second_end),
                (second_end + gap, right),
            ],
            full,
        ),
        ("two-rows", [(left, right)], rows),
        ("side-and-main", [(left, right - main - gap), (right - main, right)], full),
    ]
    count = 0
    for template, columns, bands in placements:
        args = dict(
            window_id=hwnd,
            display_id=target["id"],
            template=template,
            gap=gap,
            pre_drag=start,
        )
        failure = send(
            pipe, "place-window", **args, zone_index=len(columns) * len(bands)
        )
        assert failure["Err"]["code"] == "place-failed", failure
        assert all(bounds(h) == before[h] for h in windows)
        assert request(pipe, "overview")["snapshots"] == view["snapshots"]
        for row, (y1, y2) in enumerate(bands):
            for col, (x1, x2) in enumerate(columns):
                gui.SetWindowPos(
                    hwnd,
                    0,
                    left + 135,
                    top + 95,
                    420,
                    310,
                    wc.SWP_NOACTIVATE | wc.SWP_NOZORDER,
                )
                assert bounds(hwnd) != before[hwnd]
                report = request(
                    pipe,
                    "place-window",
                    **args,
                    zone_index=row * len(columns) + col,
                )
                assert report["snapshot_id"] and len(report["outcomes"]) == 1
                assert report["outcomes"][0]["success"], report
                actual = bounds(hwnd)
                assert actual == (x1, y1, x2, y2), (template, actual, (x1, y1, x2, y2))
                assert all(bounds(h) == before[h] for h in windows[1:])
                request(pipe, "undo", steps=1)
                wait(lambda: all(bounds(h) == before[h] for h in windows))
                count += 1
    print(
        f"单窗投放 {len(placements)} 种模板、{count} 个位置，间距 {gap}，越界拒绝，逐次撤销恢复拖动前位置",
        flush=True,
    )


def check_window_changes(pipe, host, hud, windows, hotkey, key):
    owner = windows[0]
    samples = []

    def create(index):
        hwnd = gui.SendMessage(owner, wc.WM_APP, index, 0)
        assert hwnd and gui.IsWindow(hwnd)
        samples.append(hwnd)
        gui.SendMessage(hwnd, wc.WM_APP + 1, wc.SW_SHOWNOACTIVATE, 0)
        wait(lambda: gui.IsWindowVisible(hwnd))
        return hwnd

    def select_pair():
        view = request(pipe, "overview")
        assert {w["identity"]["id"] for w in view["windows"]} == {first, second}
        previous = gui.GetForegroundWindow()
        hotkey(1)
        wait(lambda: gui.IsWindowVisible(hud))
        expect_focus(hud)
        if previous not in (first, second):
            key(wc.VK_SPACE)
        key(wc.VK_RIGHT)
        key(wc.VK_SPACE)
        expect_focus(hud)
        return view["snapshots"]

    def commit():
        key(wc.VK_RETURN)
        wait(lambda: not gui.IsWindowVisible(hud))
        # 重开设置确认前一次排布消息已处理完毕。
        gui.PostMessage(host, wc.WM_APP + 0x54, 0, 0)
        panel = locate(
            win32process.GetWindowThreadProcessId(host)[1], "PaneSetSettingsWindow"
        )
        wait(lambda: gui.IsWindowVisible(panel))
        gui.SendMessage(panel, wc.WM_KEYDOWN, wc.VK_ESCAPE, 1)
        wait(lambda: not gui.IsWindowVisible(panel))

    try:
        for h in windows:
            gui.SendMessage(h, wc.WM_APP + 1, wc.SW_HIDE, 0)
        first, second = create(7), create(8)
        original = [bounds(first), bounds(second)]
        select_pair()
        other = create(9)
        other_bounds = bounds(other)
        commit()
        assert bounds(first) != original[0] and bounds(second) != original[1]
        assert bounds(other) == other_bounds
        request(pipe, "undo", steps=1)
        wait(lambda: [bounds(first), bounds(second)] == original)
        close_window(other)

        history = select_pair()
        close_window(second)
        replacement = create(8)
        replacement_bounds = bounds(replacement)
        commit()
        assert (
            bounds(first) == original[0] and bounds(replacement) == replacement_bounds
        )
        assert request(pipe, "overview")["snapshots"] == history
        print(
            "新增窗口保留原选择，已选窗关闭后同名新窗不参与排布，撤销历史未变",
            flush=True,
        )
    finally:
        for h in reversed(samples):
            close_window(h)
        for h in windows:
            gui.SendMessage(h, wc.WM_APP + 1, wc.SW_SHOWNOACTIVATE, 0)


def profile_bytes(profile, gap):
    if profile == "legacy":
        actions = {
            "summon": "OpenPanel",
            "screen_all": "ArrangeScreen",
            "undo": "Restore",
            "screen_select": "SelectScreen",
        }
        shortcuts = {
            name: {"modifiers": 6, "key": KEYS[slot]} for slot, name in actions.items()
        }
        data = {
            "version": 1,
            "theme": "System",
            "dragModifiers": 6,
            "shortcuts": shortcuts,
        }
        combos = [(6, vk) if k in actions else (3, ord("2")) for k, vk in KEYS.items()]
        return json.dumps(data).encode("utf-8-sig"), combos

    bindings = {
        name: {"enabled": True, "combo": {"modifiers": 7, "vk": vk}}
        for name, vk in KEYS.items()
    }
    if profile == "alt2":
        bindings["screen_all"]["combo"] = {"modifiers": 1, "vk": ord("2")}
    if profile == "selection":
        bindings["mru2"]["combo"] = {"modifiers": 1, "vk": wc.VK_UP}
        bindings["screen_all"]["combo"] = {"modifiers": 2, "vk": ord("Z")}
        bindings["screen_select"]["combo"]["modifiers"] = 15
    data = {
        "default_layout": "columns",
        "default_live_group": False,
        "gap_px": gap,
        "hotkeys": bindings,
    }
    combos = [
        (entry["combo"]["modifiers"], entry["combo"]["vk"])
        for entry in bindings.values()
    ]
    return json.dumps(data).encode(), combos


def launch(folder, temp, windows, gap, profile, panels):
    if panels:
        import panels_keyboard as preview

    exe = folder / "paneset-app.exe"
    name = desktop_name() + profile
    settings = temp / f"keys-{profile}.json"
    original, combos = profile_bytes(profile, gap)
    settings.write_bytes(original)
    legacy = profile == "legacy"
    shared_key = profile == "alt2"
    env = {k: v for k, v in os.environ.items() if not k.startswith("PANESET_")}
    env.update(
        LOCALAPPDATA=str(temp),
        PANESET_STATE_DIR=str(temp / name),
        PANESET_IPC_SOCKET="\\\\.\\pipe\\" + name,
        PANESET_SINGLE_INSTANCE_MUTEX="Local\\" + name,
        PANESET_SETTINGS_PATH=str(settings),
    )
    if panels:
        env["PANESET_ENABLE_STAGE"] = "0"
    before = {hwnd: bounds(hwnd) for hwnd in windows}

    def moved():
        return [hwnd for hwnd in windows if bounds(hwnd) != before[hwnd]]

    with subprocess.Popen([str(exe)], env=env) as app:
        host = None
        try:
            host_class = (
                "PaneSetPanelsPreviewHost" if panels else "PaneSetAppHostWindow"
            )
            host = wait(lambda: locate(app.pid, host_class))
            hud = wait(lambda: locate(app.pid, "PaneSetOverviewHudWindow"))
            proc = psutil.Process(app.pid)
            wait(lambda: len(proc.children(recursive=True)) >= 2)
            children = proc.children(recursive=True)
            if panels:
                preview.check_isolation(app.pid, children, env, windows, hud, host)

            def hotkey(slot, mods=None):
                bits, vk = combos[slot - 1]
                if mods is not None:
                    bits = mods
                gui.PostMessage(host, wc.WM_HOTKEY, slot, bits | (vk << 16))

            def key(vk):
                gui.PostMessage(hud, wc.WM_KEYDOWN, vk, 1)
                gui.PostMessage(hud, wc.WM_KEYUP, vk, 0xC0000001)

            def check_and_restore(
                counts, action, main_first=False, expected_order=None
            ):
                wait(lambda: len(moved()) in counts)
                time.sleep(0.18)
                changed = moved()
                assert len(changed) in counts, (action, changed, before)
                target = sorted(bounds(h) for h in changed)
                if expected_order is not None:
                    actual = sorted(changed, key=bounds)
                    assert actual == expected_order, (action, actual, expected_order)
                gaps = [right[0] - left[2] for left, right in zip(target, target[1:])]
                assert gaps and all(v == gap for v in gaps), (action, gap, gaps, target)
                assert all(r[1::2] == target[0][1::2] for r in target)
                widths = [r[2] - r[0] for r in target]
                if main_first:
                    assert abs(widths[0] - 2 * widths[1]) <= 2, (action, widths)
                else:
                    assert max(widths) - min(widths) <= 1, (action, widths)
                hotkey(4)
                wait(lambda: not moved())
                print(
                    f"{action} {len(target)} 窗，间距 {gaps}，撤销后六窗位置和尺寸恢复",
                    flush=True,
                )
                return changed

            if legacy:
                hotkey(2)
            hotkey(3, mods=7 if legacy else 6)
            hotkey(5, mods=7 if legacy else 6)
            if panels:
                for slot in (1, 3, 5):
                    bits, _ = combos[slot - 1]
                    for mask in (1, 2, 4, 8):
                        hotkey(slot, mods=bits ^ mask)
                        gui.SendMessageTimeout(
                            host, wc.WM_NULL, 0, 0, wc.SMTO_ABORTIFHUNG, 5000
                        )
                        assert not moved() and not gui.IsWindowVisible(hud), (
                            slot,
                            bits,
                            mask,
                        )
            time.sleep(0.18)
            assert not moved() and not gui.IsWindowVisible(hud)
            gui.PostMessage(host, wc.WM_APP + 0x54, 0, 0)
            panel = wait(lambda: locate(app.pid, "PaneSetSettingsWindow"))
            wait(lambda: gui.IsWindowVisible(panel))
            expect_focus(panel)
            scale = USER.GetDpiForWindow(ctypes.c_void_p(panel)) / 96

            def click(x, y):
                pos = round(x * scale) | round(y * scale) << 16
                gui.SendMessage(panel, wc.WM_LBUTTONDOWN, wc.MK_LBUTTON, pos)
                gui.SendMessage(panel, wc.WM_LBUTTONUP, 0, pos)

            if panels:
                preview.record_shortcut(panel)
            else:
                click(90, 143)
                click(704, 201)
            hotkey(3)
            time.sleep(0.18)
            assert not moved(), "录制已有组合键时触发了本屏全部排布"
            gui.SendMessage(panel, wc.WM_KEYDOWN, wc.VK_ESCAPE, 1)
            assert gui.IsWindowVisible(panel), "录制冲突后应允许重新绑定或取消"
            gui.SendMessage(panel, wc.WM_KEYDOWN, wc.VK_ESCAPE, 1)
            wait(lambda: not gui.IsWindowVisible(panel))
            print("录制冲突时保留原绑定，六窗未动", flush=True)

            hotkey(5)
            wait(lambda: gui.IsWindowVisible(hud))
            expect_focus(hud)
            key(wc.VK_ESCAPE)
            wait(lambda: not gui.IsWindowVisible(hud))
            assert not moved()
            hotkey(5)
            wait(lambda: gui.IsWindowVisible(hud))
            expect_focus(hud)
            gui.SendMessage(hud, wc.WM_IME_STARTCOMPOSITION, 0, 0)
            hotkey(3)
            time.sleep(0.15)
            assert gui.IsWindowVisible(hud) and not moved(), "输入法组字期间触发排布"
            gui.SendMessage(hud, wc.WM_IME_ENDCOMPOSITION, 0, 0)
            gui.SendMessage(hud, wc.WM_CLOSE, 0, 0)
            wait(lambda: not gui.IsWindowVisible(hud))
            previous = gui.GetForegroundWindow()
            hotkey(5)
            wait(lambda: gui.IsWindowVisible(hud))
            expect_focus(hud)
            if previous not in windows:
                key(wc.VK_SPACE)
            key(wc.VK_RIGHT)
            key(wc.VK_SPACE)
            hotkey(2)
            hotkey(3)
            time.sleep(0.15)
            assert gui.IsWindowVisible(hud) and not moved(), "全局排布覆盖了手选结果"
            hotkey(1)
            time.sleep(0.15)
            assert gui.IsWindowVisible(hud) and not moved()
            key(wc.VK_RETURN)
            wait(lambda: not gui.IsWindowVisible(hud))
            action = {
                "alt2": "Alt+2 在总览中应用主辅",
                "standard": "本屏选窗后切换全部屏幕",
                "legacy": "旧版 Ctrl+Shift 本屏选窗",
                "selection": "四修饰键选窗后切换全部屏幕",
            }[profile]
            check_and_restore({2}, action, main_first=shared_key)
            hotkey(3)
            multi = len(win32api.EnumDisplayMonitors()) > 1
            if legacy and not multi:
                wait(lambda: len(moved()) == 6)
                hotkey(4)
                wait(lambda: not moved())
            else:
                label = "旧版 Ctrl+Shift 本屏全部" if legacy else "本屏全部"
                changed = check_and_restore({3, 6}, label)
                if multi:
                    assert set(changed) in (set(windows[:3]), set(windows[3:]))
            if legacy:
                hotkey(2)
                time.sleep(0.18)
                assert not moved() and not gui.IsWindowVisible(hud)
                assert settings.read_bytes() == original
                print("旧版设置保持原字节，最近两窗未误触发", flush=True)
            else:
                hotkey(2)
                check_and_restore({2}, "最近两窗")
                check_zones(env["PANESET_IPC_SOCKET"], windows, before, gap)
            if profile == "standard":
                check_window_changes(
                    env["PANESET_IPC_SOCKET"], host, hud, windows, hotkey, key
                )
            if profile == "selection":
                preview.check_home(app.pid, host, hud, hotkey)
                preview.check_layout(host, panel, settings)
                preview.check_selection(
                    env["PANESET_IPC_SOCKET"],
                    hud,
                    windows,
                    hotkey,
                    key,
                    check_and_restore,
                    moved,
                    expect_focus,
                )
                preview.check_defaults(host, panel, settings)
                assert not moved() and not gui.IsWindowVisible(hud)
            gui.PostMessage(host, wc.WM_APP + 0x52, 0, 0)
            assert app.wait(6) == 0
            assert not psutil.wait_procs(children, timeout=5)[1]
            if profile == "selection":
                preview.check_drag_preview(env)
        except Exception:
            print(
                "当前窗口位置",
                [bounds(h) for h in windows],
                "初始位置",
                before,
                flush=True,
            )
            raise
        finally:
            if panels and host and app.poll() is None:
                try:
                    if win32process.GetWindowThreadProcessId(host)[1] == app.pid:
                        gui.PostMessage(host, wc.WM_APP + 0x52, 0, 0)
                        app.wait(5)
                except (gui.error, subprocess.TimeoutExpired):
                    pass
            close(app)


def check(folder, temp, *, panels=False):
    USER.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    windows = []
    thread = threading.Thread(target=create_windows, args=(windows,), daemon=True)
    thread.start()
    try:
        wait(lambda: len(windows) == 6)
        monitors = [
            win32api.GetMonitorInfo(m[0]) for m in win32api.EnumDisplayMonitors()
        ]
        monitors.sort(key=lambda d: not d["Flags"] & 1)
        for i, hwnd in enumerate(windows):
            left, top, *_ = monitors[(i // 3) % len(monitors)]["Work"]
            gui.SetWindowPos(
                hwnd,
                0,
                left + 80 + i * 38,
                top + 60 + i * 36,
                470,
                300,
                wc.SWP_NOACTIVATE | wc.SWP_NOZORDER,
            )
        DWM.DwmFlush()
        launch(folder, temp, windows, 27, "standard", panels)
        launch(folder, temp, windows, 0, "alt2", panels)
        launch(folder, temp, windows, 12, "legacy", panels)
        if panels:
            launch(folder, temp, windows, 12, "selection", panels)
    finally:
        for hwnd in reversed(windows):
            close_window(hwnd)
        if thread.is_alive():
            assert USER.PostThreadMessageW(thread.native_id, wc.WM_QUIT, 0, 0)
            thread.join(timeout=8)
            assert not thread.is_alive()


if __name__ == "__main__":
    if "--panels" in sys.argv[1:]:
        from panels_keyboard import run

        sys.argv.remove("--panels")
        sys.exit(run())
    sys.exit(main(__file__, check))
