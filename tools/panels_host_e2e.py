import ctypes
import json
import os
import subprocess
import sys
import threading

import psutil
import win32con as wc
import win32gui as gui
import win32process

from keyboard_e2e import expect_focus, profile_bytes
from panels_keyboard import click, size
from panels_replace_e2e import expect_windows, positions, rect
from paper_preview_e2e import USER, close, desktop_name, locate, main, wait
from stage_e2e import close_window, create_windows, request

HOST = "PaneSetPanelsPreviewHost"


def session(temp, name):
    isolated = {k: v for k, v in os.environ.items() if not k.startswith("PANESET_")}
    isolated.update(
        LOCALAPPDATA=str(temp),
        PANESET_STATE_DIR=str(temp / name),
        PANESET_IPC_SOCKET="\\\\.\\pipe\\" + name,
        PANESET_SINGLE_INSTANCE_MUTEX="Local\\" + name,
        PANESET_SETTINGS_PATH=str(temp / f"{name}.json"),
        PANESET_ENABLE_STAGE="0",
    )
    return isolated


def run_host(exe, env, check):
    with subprocess.Popen([str(exe), "--show"], env=env) as app:
        host = None
        try:
            host = locate(app.pid, HOST)
            hud = locate(app.pid, "PaneSetOverviewHudWindow")
            wait(lambda: gui.IsWindowVisible(hud))
            expect_focus(hud)
            proc = psutil.Process(app.pid)
            wait(lambda: len(proc.children(recursive=True)) >= 2)
            descendants = proc.children(recursive=True)
            assert sorted(p.name() for p in descendants) == [
                "paneset-watchdog.exe",
                "panesetd.exe",
            ]
            check(host, hud)
            gui.PostMessage(host, wc.WM_APP + 0x52, 0, 0)
            assert app.wait(8) == 0
            assert not psutil.wait_procs(descendants, timeout=6)[1]
        finally:
            if (
                host
                and app.poll() is None
                and gui.IsWindow(host)
                and win32process.GetWindowThreadProcessId(host)[1] == app.pid
            ):
                gui.PostMessage(host, wc.WM_APP + 0x52, 0, 0)
                try:
                    app.wait(6)
                except subprocess.TimeoutExpired:
                    close(app)
            elif app.poll() is None:
                close(app)


def keyboard_replace(exe, temp, windows):
    env = session(temp, desktop_name() + "Swap")
    pipe = env["PANESET_IPC_SOCKET"]
    raw, combos = profile_bytes("standard", 19)
    settings = json.loads(raw)
    settings["default_live_group"] = True
    (temp / (desktop_name() + "Swap.json")).write_text(
        json.dumps(settings), encoding="utf-8"
    )
    before = positions(windows)

    def check(host, hud):
        def hotkey(slot):
            mods, vk = combos[slot - 1]
            gui.SendMessage(host, wc.WM_HOTKEY, slot, mods | (vk << 16))

        def key(vk):
            gui.SendMessage(hud, wc.WM_KEYDOWN, vk, 1)
            gui.SendMessage(hud, wc.WM_KEYUP, vk, 0xC0000001)

        def group():
            return request(pipe, "live-group-get")

        def grid():
            view = request(pipe, "overview")
            rows = sorted(
                view["windows"],
                key=lambda w: (
                    w["identity"]["id"] != foreground,
                    w["bounds"]["y"],
                    w["bounds"]["x"],
                ),
            )
            ids = [w["identity"]["id"] for w in rows]
            assert set(ids) == set(windows)
            return ids

        def pick(ids, selection):
            keys = "QWEASD"
            if foreground in ids:
                key(ord("Q"))
            for window in selection:
                key(ord(keys[ids.index(window)]))

        key(wc.VK_ESCAPE)
        wait(lambda: not gui.IsWindowVisible(hud))
        with subprocess.Popen([str(exe)], env=env) as again:
            assert again.wait(5) == 0
        wait(lambda: gui.IsWindowVisible(hud))
        assert group() is None
        key(wc.VK_ESCAPE)
        wait(lambda: not gui.IsWindowVisible(hud))
        foreground = gui.GetForegroundWindow()
        ids = grid()
        hotkey(1)
        wait(lambda: gui.IsWindowVisible(hud))
        expect_focus(hud)
        fixed, old, source = ids[:3]
        pick(ids, [fixed, old])
        key(wc.VK_RETURN)
        wait(lambda: not gui.IsWindowVisible(hud))
        original = wait(group)
        assert original["member_ids"] == [fixed, old], original
        left, right = map(rect, original["member_bounds"])
        placed = before | {fixed: left, old: right}
        expect_windows("联动排布", placed)
        history = request(pipe, "list-snapshots")
        assert len(history) == 1
        print("自动显示、再次启动唤起已有预览、键盘创建联动组通过", flush=True)

        def begin_replacement():
            width, height = size(hud)
            compact = height < 480 or width < 760
            inset = 66 if compact else 84 if height < 600 else 108
            click(hud, width - 80, height - inset)

        for index in (1, 0):
            foreground = gui.GetForegroundWindow()
            ids = grid()
            hotkey(1)
            wait(lambda: gui.IsWindowVisible(hud))
            pick(ids, [source])
            begin_replacement()
            key(wc.VK_ESCAPE)
            assert gui.IsWindowVisible(hud), "换窗取消后应返回选窗"
            expect_windows("取消换窗", placed)
            assert request(pipe, "list-snapshots") == history
            key(wc.VK_RETURN)
            if index == 0:
                key(ord("1"))
                gui.SendMessage(hud, wc.WM_CHAR, ord("1"), 1)
                key(wc.VK_RIGHT)
                key(wc.VK_LEFT)
            key(wc.VK_RETURN)
            wait(lambda: not gui.IsWindowVisible(hud))
            members = [fixed, old]
            displaced = members[index]
            members[index] = source
            expected = placed | {
                displaced: before[displaced],
                source: placed[displaced],
            }
            expect_windows("换窗", expected)
            active = group()
            assert active["member_ids"] == members and active["id"] == original["id"]
            assert active["member_bounds"] == original["member_bounds"]
            assert len(request(pipe, "list-snapshots")) == 2
            hotkey(4)
            expect_windows("换窗撤销", placed)
            assert group() == original
            assert request(pipe, "list-snapshots") == history
            print(
                "替换第", index + 1, "窗、其他窗口不动、撤销恢复联动组通过", flush=True
            )

        foreground = gui.GetForegroundWindow()
        ids = grid()
        hotkey(1)
        wait(lambda: gui.IsWindowVisible(hud))
        pick(ids, [source])
        begin_replacement()
        user = ctypes.WinDLL("user32", use_last_error=True)
        user.GetPropW.restype = ctypes.c_void_p
        marker = "PaneSet.Review.81c720da"
        instance = user.GetPropW(source, marker)
        assert instance
        assert user.SetPropW(source, marker, ctypes.c_void_p(instance ^ 2 or 1))
        key(wc.VK_RETURN)
        wait(lambda: not gui.IsWindowVisible(hud))
        wait(
            lambda: gui.IsWindowVisible(
                locate(
                    win32process.GetWindowThreadProcessId(host)[1],
                    "PaneSetUndoToastWindow",
                )
            )
        )
        assert group() == original and request(pipe, "list-snapshots") == history
        expect_windows("拒绝失效源", placed)
        print("预览后换入窗口标记变化，拒绝提交并保留原位置和历史", flush=True)
        hotkey(4)
        expect_windows("撤销联动排布", before)
        assert group() is None

    run_host(exe, env, check)


def check(folder, temp):
    windows = []
    thread = threading.Thread(target=create_windows, args=(windows,), daemon=True)
    thread.start()
    try:
        wait(lambda: len(windows) == 6)
        keyboard_replace(folder / "paneset-app.exe", temp, windows)
    finally:
        for hwnd in reversed(windows):
            close_window(hwnd)
        if thread.is_alive():
            assert USER.PostThreadMessageW(thread.native_id, wc.WM_QUIT, 0, 0)
            thread.join(timeout=8)
            assert not thread.is_alive()


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("需要启用 Python 断言。")
    sys.exit(main(__file__, check))
