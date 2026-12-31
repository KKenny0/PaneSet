"""Run after a Windows release build with Python, pywin32 and psutil."""

from contextlib import ExitStack
import ctypes
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import time
import uuid

import psutil
import win32con as wc
import win32event
import win32gui as gui
import win32pipe
import win32process

BIN = Path(
    os.environ.get(
        "PANESET_TEST_BIN", Path(__file__).resolve().parents[1] / "target" / "release"
    )
).resolve()
USER = ctypes.WinDLL("user32", use_last_error=True)
USER.CreateDesktopW.restype = ctypes.c_void_p
USER.GetThreadDesktop.restype = ctypes.c_void_p
USER.CloseDesktop.argtypes = [ctypes.c_void_p]


def isolated():
    name = "PaneSetStageTest" + uuid.uuid4().hex
    desktop = USER.CreateDesktopW(name, None, None, 0, 0x1FF, None)
    if not desktop:
        raise ctypes.WinError(ctypes.get_last_error())
    try:
        info = win32process.STARTUPINFO()
        info.lpDesktop = name
        command = subprocess.list2cmdline(
            [sys.executable, __file__, name, *sys.argv[1:]]
        )
        process, _, _, _ = win32process.CreateProcess(
            None, command, None, None, False, 0, None, None, info
        )
        win32event.WaitForSingleObject(process, win32event.INFINITE)
        return win32process.GetExitCodeProcess(process)
    finally:
        USER.CloseDesktop(desktop)


def wait(check, seconds=8):
    deadline = time.monotonic() + seconds
    while not check():
        if time.monotonic() > deadline:
            raise TimeoutError(check)
        time.sleep(0.002)


def send(pipe, command, **fields):
    message = (
        json.dumps({"id": 1, "command": {"type": command, **fields}}).encode() + b"\n"
    )
    win32pipe.WaitNamedPipe(pipe, 5000)
    with open(pipe, "r+b", buffering=0) as connection:
        connection.write(message)
        data = bytearray()
        while not data.endswith(b"\n"):
            chunk = connection.read(65536)
            assert chunk
            data.extend(chunk)
        return json.loads(data)["payload"]


def request(pipe, command, **fields):
    payload = send(pipe, command, **fields)
    assert "Ok" in payload, payload.get("Err")
    return payload["Ok"]["data"]


def create_windows(windows):
    cls = gui.WNDCLASS()
    cls.lpszClassName = "PaneSetStageWindow"

    def create(index, owner, visible):
        style = wc.WS_POPUP | wc.WS_CAPTION if owner else wc.WS_OVERLAPPEDWINDOW
        return gui.CreateWindowEx(
            0 if owner else wc.WS_EX_APPWINDOW,
            cls.lpszClassName,
            f"Stage test {index}",
            style | (wc.WS_VISIBLE if visible else 0),
            50 + 40 * index,
            70 + 35 * index,
            520,
            330,
            owner,
            0,
            0,
            None,
        )

    colors = {}

    def dispatch(hwnd, message, wparam, lparam):
        if message == wc.WM_APP + 3:
            USER.SetActiveWindow(ctypes.c_void_p(hwnd))
            return gui.GetActiveWindow()
        if message == wc.WM_APP + 2:
            colors[hwnd] = wparam
            gui.InvalidateRect(hwnd, None, False)
            gui.UpdateWindow(hwnd)
            return 1
        if message == wc.WM_PAINT and hwnd in colors:
            dc, paint = gui.BeginPaint(hwnd)
            brush = gui.CreateSolidBrush(colors[hwnd])
            try:
                gui.FillRect(dc, gui.GetClientRect(hwnd), brush)
            finally:
                gui.DeleteObject(brush)
                gui.EndPaint(hwnd, paint)
            return 0
        if message == wc.WM_APP:
            return create(wparam, lparam, False)
        if message == wc.WM_APP + 1:
            gui.ShowWindow(hwnd, wparam)
            return int(gui.IsWindowVisible(hwnd) and not gui.IsIconic(hwnd))
        return gui.DefWindowProc(hwnd, message, wparam, lparam)

    cls.lpfnWndProc = dispatch
    gui.RegisterClass(cls)
    for i in range(6):
        windows.append(create(i, 0, True))
    gui.PumpMessages()


def close_window(hwnd):
    if gui.IsWindow(hwnd):
        gui.SendMessage(hwnd, wc.WM_CLOSE, 0, 0)
        assert not gui.IsWindow(hwnd)


def observe(label, hwnd, visible, started):
    wait(lambda: gui.IsWindow(hwnd) and bool(gui.IsWindowVisible(hwnd)) == visible)
    elapsed = (time.perf_counter() - started) * 1000
    print(f"{label} hwnd={hwnd} {elapsed:.2f} ms", flush=True)


def exercise(name):
    actual = ctypes.create_unicode_buffer(256)
    handle = USER.GetThreadDesktop(ctypes.windll.kernel32.GetCurrentThreadId())
    if (
        not name.startswith("PaneSetStageTest")
        or not USER.GetUserObjectInformationW(
            ctypes.c_void_p(handle), 2, actual, ctypes.sizeof(actual), None
        )
        or actual.value != name
    ):
        raise RuntimeError("Requires a dedicated test desktop")

    windows = []
    thread = threading.Thread(target=create_windows, args=(windows,), daemon=True)
    thread.start()
    try:
        wait(lambda: len(windows) == 6)
        if {
            "--ui",
            "--record",
            "--active-region",
            "--output",
            "--real",
            "--cycles",
            "--soak",
        }.intersection(sys.argv):
            native_session(name, windows)
        else:
            scenarios(name, windows)
    finally:
        for hwnd in reversed(windows):
            close_window(hwnd)
        if thread.is_alive():
            assert USER.PostThreadMessageW(thread.native_id, wc.WM_QUIT, 0, 0)
            thread.join(timeout=8)
            assert not thread.is_alive()


def native_session(name, windows):
    with tempfile.TemporaryDirectory(prefix="paneset-stage-ui-") as directory:
        env = dict(
            os.environ,
            PANESET_ENABLE_STAGE="1",
            PANESET_STATE_DIR=directory,
            PANESET_IPC_SOCKET="\\\\.\\pipe\\" + name + "UI",
            PANESET_SINGLE_INSTANCE_MUTEX="Local\\" + name,
            PANESET_SETTINGS_PATH=str(Path(directory) / "settings.json"),
        )
        slots = ("summon", "screen_select", "mru2", "screen_all", "undo")
        hotkeys = {
            name: {"enabled": False, "combo": {"modifiers": 7, "vk": wc.VK_F13 + index}}
            for index, name in enumerate(slots)
        }
        Path(env["PANESET_SETTINGS_PATH"]).write_text(
            json.dumps({"hotkeys": hotkeys}), encoding="utf-8"
        )
        app = subprocess.Popen([BIN / "paneset-app.exe"], env=env)
        host = None

        def find(cls):
            h = gui.FindWindow(cls, None)
            return (
                h
                if h and win32process.GetWindowThreadProcessId(h)[1] == app.pid
                else None
            )

        def status():
            output = subprocess.check_output(
                [
                    BIN / "paneset.exe",
                    "--socket",
                    env["PANESET_IPC_SOCKET"],
                    "--json",
                    "stage-status",
                ],
                timeout=6,
            )
            return json.loads(output)["payload"]["Ok"]["data"]

        try:

            def app_host():
                return find("PaneSetPanelsPreviewHost") or find("PaneSetAppHostWindow")

            wait(lambda: app_host() and find("PaneSetOverviewHudWindow"))
            host = app_host()
            panels = gui.GetClassName(host) == "PaneSetPanelsPreviewHost"
            hud = find("PaneSetOverviewHudWindow")
            scale = USER.GetDpiForWindow(hud) / 96

            def size():
                return tuple(round(dim / scale) for dim in gui.GetClientRect(hud)[2:])

            def click(x, y):
                width, height = size()
                point = round((width + x if x < 0 else x) * scale) | (
                    round((height + y if y < 0 else y) * scale) << 16
                )
                for msg in (wc.WM_LBUTTONDOWN, wc.WM_LBUTTONUP):
                    gui.SendMessage(hud, msg, 0, point)

            def controls():
                return gui.IsWindowVisible(hud) and size()[1] == 130

            def visible():
                return [h for h in windows if gui.IsWindowVisible(h)]

            def summon():
                gui.PostMessage(host, wc.WM_APP + 0x51, 0, 0)
                wait(lambda: gui.IsWindowVisible(hud))

            if "--real" in sys.argv:
                from stage_real import exercise_apps

                summon()
                wait(lambda: size()[1] > 300)
                gui.SendMessage(hud, wc.WM_KEYDOWN, wc.VK_ESCAPE, 0)
                wait(lambda: not gui.IsWindowVisible(hud))
                exercise_apps(
                    BIN, env, Path(directory), find, summon, controls, click, wait
                )
                return
            initial = gui.GetForegroundWindow()
            summon()
            wait(lambda: size()[1] > 300)
            print("HUD", size(), flush=True)
            if initial not in windows:
                gui.SendMessage(hud, wc.WM_KEYDOWN, wc.VK_SPACE, 0)
            click(-80, -24)
            wait(controls)
            current = status()
            assert current["phase"] == "active" and len(current["allowed"]) == 1, (
                current
            )
            assert current["allowed"] == visible() and not current["blocked"], current
            affinity = ctypes.c_uint()
            assert USER.GetWindowDisplayAffinity(hud, ctypes.byref(affinity))
            print(
                "controls", size(), "display affinity", hex(affinity.value), flush=True
            )
            if "--soak" in sys.argv or "--cycles" in sys.argv:
                client = psutil.Process(app.pid)
                processes = [client, *client.children(recursive=True)]

                def sample(i):
                    assert all(p.is_running() for p in processes)
                    with client.oneshot():
                        info = client.memory_info()
                        print(
                            "sample",
                            i,
                            "private",
                            info.private,
                            "handles",
                            client.num_handles(),
                            "GDI",
                            USER.GetGuiResources(ctypes.c_void_p(process_handle), 0),
                            "USER",
                            USER.GetGuiResources(ctypes.c_void_p(process_handle), 1),
                            "total_private",
                            sum(p.memory_info().private for p in processes),
                            flush=True,
                        )

                import win32api

                handle = win32api.OpenProcess(
                    wc.PROCESS_QUERY_INFORMATION, False, app.pid
                )
                process_handle = int(handle)
                if "--soak" in sys.argv:
                    click(330, 30)
                    wait(lambda: find("PaneSetStageOutput"))
                    start = time.monotonic()
                    for i in range(121):
                        time.sleep(max(0, start + i * 60 - time.monotonic()))
                        assert find("PaneSetStageOutput") and status() == current
                        sample(i)
                    click(-115, 30)
                    wait(
                        lambda: visible() == windows and not find("PaneSetStageOutput")
                    )
                    return
                for i in range(500):
                    if i:
                        summon()
                        wait(lambda: size()[1] > 300)
                        if gui.GetForegroundWindow() not in windows:
                            gui.SendMessage(hud, wc.WM_KEYDOWN, wc.VK_SPACE, 0)
                        click(-80, -24)
                        wait(controls)
                    click(330, 30)
                    wait(
                        lambda: (
                            (panel := find("PaneSetStageOutput"))
                            and gui.IsWindowVisible(panel)
                        )
                    )
                    assert len(visible()) == 1
                    click(-115, 30)
                    try:
                        wait(
                            lambda: (
                                not gui.IsWindowVisible(hud)
                                and visible() == windows
                                and not find("PaneSetStageOutput")
                            )
                        )
                    except TimeoutError:
                        current = status()
                        print(
                            "exit timeout",
                            i,
                            current["phase"],
                            len(current["hidden"]),
                            len(visible()),
                            controls(),
                            bool(find("PaneSetStageOutput")),
                            flush=True,
                        )
                        raise
                    if i == 0 or (i + 1) % 25 == 0:
                        assert status()["phase"] == "idle"
                        sample(i + 1)
                return
            if "--output" in sys.argv:

                def client_pixel(hwnd, x, y):
                    if not hwnd:
                        return None
                    dc = gui.GetDC(hwnd)
                    try:
                        return ctypes.windll.gdi32.GetPixel(ctypes.c_void_p(dc), x, y)
                    finally:
                        gui.ReleaseDC(hwnd, dc)

                def pixel(x=480, y=270):
                    return client_pixel(find("PaneSetStageOutput"), x, y)

                from stage_capture import record_window

                source = visible()[0]
                left, top, right, bottom = gui.GetWindowRect(source)
                _, _, cw, ch = gui.GetClientRect(source)
                gui.SetWindowPos(
                    source,
                    0,
                    80,
                    160,
                    right - left - cw + 960,
                    bottom - top - ch + 540,
                    wc.SWP_NOACTIVATE,
                )
                assert gui.GetClientRect(source)[2:] == (960, 540)
                gui.SendMessage(source, wc.WM_APP + 2, 0x20E020, 0)
                click(330, 30)
                wait(lambda: pixel() == 0x20E020)
                panel = find("PaneSetStageOutput")
                assert panel not in status()["allowed"] + status()["hidden"]
                if panels:
                    click(256, 30)
                    wait(lambda: pixel() == 0)
                    gui.SendMessage(source, wc.WM_APP + 2, 0xE04020, 0)
                    wait(lambda: client_pixel(source, 480, 270) == 0xE04020)
                    start = time.monotonic()
                    while time.monotonic() - start < 0.55:
                        assert find("PaneSetStageOutput") == panel
                        assert pixel() == pixel(10, 10) == pixel(948, 528) == 0
                        time.sleep(0.02)
                    assert status()["allowed"] == [source]
                    click(256, 30)
                    wait(lambda: pixel() == 0xE04020)
                    gui.SendMessage(source, wc.WM_APP + 2, 0x20E020, 0)
                    wait(lambda: pixel() == 0x20E020)
                    print("paused output black, fresh content on resume", flush=True)
                record_window(
                    name,
                    source,
                    status,
                    wait,
                    close_window,
                    output=panel,
                    switch_from=hud if "--active-output" in sys.argv else None,
                    journal=Path(directory) / "watchdog.json",
                )
                gui.ShowWindow(source, wc.SW_MINIMIZE)
                wait(lambda: pixel() == 0)
                gui.ShowWindow(source, wc.SW_RESTORE)
                wait(lambda: pixel() == 0x20E020)
                print("minimize and restore ok", flush=True)
            if "--record" in sys.argv:
                from stage_capture import record_window

                record_window(name, visible()[0], status, wait, close_window)
            click(-41, 30)
            wait(lambda: not gui.IsWindowVisible(hud))
            assert status()["phase"] == "active"
            for request, cls in (
                (0x53, "PaneSetTrayPopoverWindow"),
                (0x54, "PaneSetSettingsWindow"),
            ):
                gui.SendMessage(host, wc.WM_APP + request, 0, 0)
                other = find(cls)
                assert other and not gui.IsWindowVisible(other) and controls(), (
                    cls,
                    controls(),
                    gui.IsWindowVisible(other),
                )
                assert USER.GetWindowDisplayAffinity(hud, ctypes.byref(affinity))
                gui.SendMessage(hud, wc.WM_KEYDOWN, wc.VK_ESCAPE, 0)
                wait(lambda: not gui.IsWindowVisible(hud))
            gui.PostMessage(host, wc.WM_APP + 0x50, 0, wc.WM_RBUTTONUP)
            wait(controls)
            assert status()["phase"] == "active"
            click(34, 73)
            click(-55, 73)
            wait(lambda: len(visible()) == 2)
            active = status()
            assert set(active["allowed"]) == set(visible())
            if "--output" in sys.argv:
                first, second = active["allowed"]
                assert first == source
                _, _, sw, sh = gui.GetClientRect(second)

                def pair():
                    return (
                        client_pixel(first, 480, 270),
                        client_pixel(second, sw // 2, sh // 2),
                        pixel(240, 270),
                        pixel(720, 270),
                    )

                # 第一个来源从铺满变为上下留黑，确认两格布局已生效再改第二窗内容。
                wait(lambda: pixel(240, 30) == 0 and pixel(240, 270) == 0x20E020)
                for color in (0xE0D020, 0xE04020):
                    assert gui.SendMessage(second, wc.WM_APP + 2, color, 0)
                    expected = (0x20E020, color) * 2
                    try:
                        wait(lambda: pair() == expected)
                    except TimeoutError as error:
                        raise AssertionError(
                            f"来源与输出像素不符，预期 {expected}，实际 {pair()}"
                        ) from error
                print("two source and output colors ok", flush=True)
                if "--active-output" in sys.argv:
                    from stage_capture import switch_tasks

                    gui.SendMessage(source, wc.WM_APP + 3, 0, 0)
                    wait(lambda: gui.GetForegroundWindow() == source)
                    gui.SendMessage(second, wc.WM_APP + 3, 0, 0)
                    wait(lambda: gui.GetForegroundWindow() == second)

                    def verify_tiles():
                        assert status() == active
                        assert (
                            pixel(240, 270) == 0x20E020 and pixel(720, 270) == 0xE04020
                        )

                    switch_tasks(
                        name, source, second, hud, panel=panel, verify=verify_tiles
                    )
                click(330, 30)
                wait(lambda: not find("PaneSetStageOutput"))
                if "--active-output" in sys.argv:
                    wait(lambda: gui.GetForegroundWindow() in (source, second, hud))
                    switch_tasks(name, source, second, hud)
                    assert status() == active
                click(330, 30)
                wait(lambda: pair() == (0x20E020, 0xE04020) * 2)

            for hwnd in active["allowed"] * 3:
                assert gui.SendMessage(hwnd, wc.WM_APP + 3, 0, 0) == hwnd
                assert visible() == [w for w in windows if w in active["allowed"]]
            assert status() == active and controls()
            print("6 local activation changes ok", flush=True)
            if "--output" in sys.argv:
                marker = "PaneSet.Stage.Source.7b82e1ec"
                USER.GetPropW.restype = ctypes.c_void_p
                assert USER.GetPropW(source, marker)
                token = USER.GetPropW(second, marker)
                assert token and USER.SetPropW(
                    second, marker, ctypes.c_void_p(token ^ 2 or 1)
                )
                gui.SendMessage(second, wc.WM_APP + 2, 0x2020E0, 0)

                def repacked():
                    color = pixel(720, 270)
                    assert color in (0xE04020, 0, 0x20E020), color
                    return color == 0x20E020

                wait(repacked)
                wait(lambda: second in status()["hidden"])
                assert status()["allowed"] == [source]
                assert USER.GetPropW(second, marker)
                USER.RemovePropW(second, marker)
                print("revoked source removed and layout updated", flush=True)
            if "--active-region" in sys.argv:
                from stage_capture import record_window

                record_window(
                    name,
                    active["allowed"][0],
                    status,
                    wait,
                    close_window,
                    hud,
                    active["allowed"][1],
                )
                assert status()["allowed"] == active["allowed"] and controls()
            with (Path(directory) / "watchdog.json").open("rb"):
                click(-115, 30)
                wait(lambda: visible() == windows)
                assert not find("PaneSetStageOutput")
                assert status()["phase"] == "recovery-pending" and controls()
            click(-115, 30)
            wait(lambda: not gui.IsWindowVisible(hud) and visible() == windows)
            assert status()["phase"] == "idle"
            if "--output" in sys.argv:
                assert not USER.GetPropW(source, marker)
                print("output and source marker released", flush=True)
            summon()
            wait(lambda: size()[1] > 300)
            assert (
                USER.GetWindowDisplayAffinity(hud, ctypes.byref(affinity))
                and not affinity.value
            )
            gui.SendMessage(host, wc.WM_APP + 0x54, 0, 0)
            wait(lambda: gui.IsWindowVisible(find("PaneSetSettingsWindow")))
            print("native stage ok", flush=True)
        finally:
            if app.poll() is None:
                if host:
                    gui.PostMessage(host, wc.WM_APP + 0x52, 0, 0)
                try:
                    app.wait(timeout=8)
                except subprocess.TimeoutExpired:
                    app.kill()
                    app.wait(timeout=5)
                    raise


def scenarios(name, windows):
    initial_rect = gui.GetWindowRect(windows[-1])
    gui.ShowWindow(windows[-1], wc.SW_MINIMIZE)
    gui.ShowWindow(windows[-2], wc.SW_MAXIMIZE)
    pipe = "\\\\.\\pipe\\" + name
    allow = ",".join(map(str, windows[:2]))

    def cli(*args, error=None):
        response = subprocess.run(
            [BIN / "paneset.exe", "--socket", pipe, "--json", *args],
            capture_output=True,
            timeout=12,
        )
        result = json.loads(response.stdout)["payload"]
        if error:
            assert response.returncode and result["Err"]["code"] == error, result
            return
        assert response.returncode == 0, result
        return result["Ok"].get("data")

    if "--real-recovery" in sys.argv:
        from stage_real import check_recovery

        check_recovery(BIN, pipe, windows, cli, request, wait)
        return

    if "--batch" in sys.argv:
        gui.ShowWindow(windows[-1], wc.SW_RESTORE)
        gui.ShowWindow(windows[-2], wc.SW_RESTORE)
        for i in range(6, 31):
            hwnd = gui.SendMessage(windows[0], wc.WM_APP, i, 0)
            assert hwnd
            windows.append(hwnd)
            gui.ShowWindow(hwnd, wc.SW_SHOWNOACTIVATE)
        for count in (1, 4, 10, 30):
            with tempfile.TemporaryDirectory(prefix="paneset-batch-") as directory:
                journal = Path(directory) / "watchdog.json"
                daemon = subprocess.Popen(
                    [
                        BIN / "panesetd.exe",
                        "--socket",
                        pipe,
                        "--state-dir",
                        directory,
                        "--enable-stage",
                    ],
                    creationflags=8,
                )
                try:
                    wait(lambda: journal.exists())
                    wait(lambda: cli("status")["watchdog_ready"])
                    watcher = next(
                        p
                        for p in psutil.Process(daemon.pid).children()
                        if p.name() == "paneset-watchdog.exe"
                    )
                    current = cli(
                        "stage-enter", "--allow", ",".join(map(str, windows[:-count]))
                    )
                    assert set(current["hidden"]) == set(windows[-count:])
                    assert not any(map(gui.IsWindowVisible, windows[-count:]))
                    start = time.perf_counter()
                    daemon.kill()
                    wait(lambda: all(map(gui.IsWindowVisible, windows)))
                    visible = (time.perf_counter() - start) * 1000
                    wait(lambda: not journal.exists())
                    print(
                        "batch",
                        count,
                        "visible_ms",
                        round(visible, 2),
                        "cleanup_ms",
                        round((time.perf_counter() - start) * 1000, 2),
                        flush=True,
                    )
                    watcher.wait(5)
                finally:
                    if daemon.poll() is None:
                        daemon.kill()
                    daemon.wait(timeout=5)
        return

    def placement():
        return [(gui.GetWindowRect(h), gui.GetWindowPlacement(h)) for h in windows]

    def new_window(cleanup, index, owner):
        hwnd = gui.SendMessage(windows[0], wc.WM_APP, index, owner)
        assert hwnd and gui.IsWindow(hwnd)
        cleanup.callback(close_window, hwnd)
        assert not gui.IsWindowVisible(hwnd)
        if owner:
            assert gui.GetWindow(hwnd, wc.GW_OWNER) == owner
        else:
            assert gui.GetWindowLong(hwnd, wc.GWL_STYLE) & wc.WS_THICKFRAME
        return hwnd

    def recorded():
        return [
            r["window_id"] for r in json.loads(journal.read_bytes())["hidden_windows"]
        ]

    def check_hidden(label, hwnd, started):
        observe(label, hwnd, False, started)
        current = cli("stage-status")
        assert current["phase"] == "active", current
        assert current["blocked"] == [], current
        assert hwnd not in current["allowed"], current
        assert current["hidden"].count(hwnd) == 1, current
        assert recorded().count(hwnd) == 1

    def intercept(label, hwnd, command):
        started = time.perf_counter()
        assert gui.SendMessage(hwnd, wc.WM_APP + 1, command, 0)
        check_hidden(label, hwnd, started)

    def dynamic_windows(cleanup, popup):
        with journal.open("rb"):
            retry = new_window(cleanup, 9, 0)
            assert gui.SendMessage(retry, wc.WM_APP + 1, wc.SW_SHOW, 0)

            def blocked():
                current = cli("stage-status")
                assert current["phase"] == "active", current
                assert gui.IsWindowVisible(retry)
                assert retry not in current["hidden"] + current["allowed"], current
                return current["blocked"] == [retry]

            wait(blocked)
            assert retry not in recorded()
        check_hidden("解除恢复文件占用后自动隐藏", retry, time.perf_counter())
        normal = new_window(cleanup, 7, 0)
        intercept("普通窗口隐藏", normal, wc.SW_SHOW)
        for _ in range(5):
            intercept("主动重显后再次隐藏", normal, wc.SW_SHOW)
        owned = new_window(cleanup, 8, normal)
        intercept("隐藏窗口的弹窗隐藏", owned, wc.SW_SHOW)
        close_window(owned)

        def removed():
            current = cli("stage-status")
            return (
                owned not in current["hidden"]
                and owned not in current["blocked"]
                and owned not in recorded()
            )

        wait(removed)
        released = cli("stage-release", "--window", str(normal))
        assert normal in released["allowed"] and gui.IsWindowVisible(normal)
        for hwnd in (windows[1], normal):
            gui.ShowWindow(hwnd, wc.SW_HIDE)
            assert not gui.IsWindowVisible(hwnd)
            assert gui.SendMessage(hwnd, wc.WM_APP + 1, wc.SW_SHOW, 0)
        assert gui.IsIconic(windows[-1])
        intercept("最小化窗口还原后隐藏", windows[-1], wc.SW_RESTORE)
        current = cli("stage-status")
        for hwnd in (windows[1], normal):
            assert gui.IsWindowVisible(hwnd)
            assert hwnd in current["allowed"], current
            assert hwnd not in current["hidden"] + current["blocked"], current
        assert cli("stage-exit")["phase"] == "idle"
        assert all(map(gui.IsWindowVisible, (popup, normal, retry)))
        assert gui.GetWindowRect(windows[-1]) == initial_rect
        assert gui.IsWindowVisible(windows[-1]) and not gui.IsIconic(windows[-1])

    wait(
        lambda: (
            gui.IsIconic(windows[-1])
            and gui.GetWindowPlacement(windows[-2])[1] == wc.SW_MAXIMIZE
        )
    )
    before = placement()
    with tempfile.TemporaryDirectory(prefix="paneset-stage-") as directory:
        journal = Path(directory) / "watchdog.json"
        current = Path(directory) / "current.json"
        for mode in (
            "disabled",
            "review-restart",
            "exit",
            "identity",
            "shutdown",
            "loss",
            "crash",
            "both",
            "restart",
            "dynamic",
        ):
            args = [BIN / "panesetd.exe", "--socket", pipe, "--state-dir", directory]
            if mode != "disabled":
                args.append("--enable-stage")
            if mode == "review-restart":
                extra = gui.SendMessage(windows[0], wc.WM_APP, 9, 0)
                assert extra
                gui.ShowWindow(extra, wc.SW_SHOWNOACTIVATE)
                extra_rect = gui.GetWindowRect(extra)
            daemon = subprocess.Popen(args, creationflags=8)
            watcher = None
            cleanup = ExitStack()
            try:
                wait(
                    lambda: (
                        journal.exists()
                        and json.loads(journal.read_bytes())["daemon_pid"] == daemon.pid
                    )
                )
                wait(lambda: cli("status")["watchdog_ready"])
                watcher = next(
                    p
                    for p in psutil.Process(daemon.pid).children()
                    if p.name() == "paneset-watchdog.exe"
                )
                assert Path(watcher.exe()).resolve() == BIN / "paneset-watchdog.exe"
                if mode == "review-restart":
                    cleanup.callback(close_window, extra)
                    cli("review-restore", str(current))
                    wait(lambda: placement()[:2] != before[:2])
                    assert placement()[2:] == before[2:]
                    assert gui.GetWindowRect(extra) == extra_rect
                    cli("undo")
                    wait(lambda: placement() == before)
                    marker = "PaneSet.Review.81c720da"
                    USER.RemovePropW.restype = ctypes.c_void_p
                    previous = USER.RemovePropW(ctypes.c_void_p(windows[0]), marker)
                    assert (
                        previous
                        == json.loads(current.read_bytes())["windows"][0]["instance"]
                    )
                    cli("review-restore", str(current), error="review-stale")
                    assert placement() == before
                    assert gui.GetWindowRect(extra) == extra_rect
                    print(
                        "review restart, unrelated window, undo and lost marker ok",
                        flush=True,
                    )
                    continue
                if mode == "restart":
                    assert all(map(gui.IsWindowVisible, windows))
                    assert placement() == before
                    assert not json.loads(journal.read_bytes())["hidden_windows"]
                    continue
                check = cli("stage-check", "--allow", allow)
                if set(check["hide_candidates"]) != set(windows[2:-1]):
                    raise RuntimeError(check)
                if mode == "disabled":
                    review = Path(directory) / "review.json"
                    cli(
                        "review-save",
                        str(review),
                        "--windows",
                        allow,
                        "--layout",
                        "columns",
                    )
                    current.write_bytes(review.read_bytes())
                    saved = json.loads(review.read_bytes())
                    assert saved["version"] == 2
                    assert [w["id"] for w in saved["windows"]] == windows[:2]
                    assert all(w["instance"] for w in saved["windows"])
                    assert "title" not in review.read_text(encoding="utf8")
                    for display in cli("displays"):
                        if display["is_primary"]:
                            continue
                        saved["display_id"] = display["id"]
                        saved["display_name"] = display["name"]
                        review.write_text(json.dumps(saved), encoding="utf8")
                        cli("review-restore", str(review))
                        area = display["work_area"]
                        for hwnd in windows[:2]:
                            left, top, right, bottom = gui.GetWindowRect(hwnd)
                            assert (
                                area["x"]
                                <= (left + right) // 2
                                < area["x"] + area["width"]
                            )
                            assert (
                                area["y"]
                                <= (top + bottom) // 2
                                < area["y"] + area["height"]
                            )
                        cli("undo")
                        wait(lambda: placement() == before)
                        print("review on secondary and undo ok", flush=True)
                    saved["display_id"] = 0
                    saved["display_name"] = "Disconnected"
                    review.write_text(json.dumps(saved), encoding="utf8")
                    cli("review-restore", str(review))
                    assert placement()[:2] != before[:2]
                    cli("undo")
                    wait(lambda: placement() == before)
                    saved["windows"][0]["pid"] += 1
                    review.write_text(json.dumps(saved), encoding="utf8")
                    cli("review-restore", str(review), error="review-stale")
                    assert placement() == before
                    legacy = json.loads(current.read_bytes())
                    legacy["version"] = 1
                    for window in legacy["windows"]:
                        window.pop("instance")
                    review.write_text(json.dumps(legacy), encoding="utf8")
                    cli("review-restore", str(review), error="review-invalid")
                    assert placement() == before
                    print(
                        "review fallback, undo, stale identity and legacy bundle ok",
                        flush=True,
                    )
                    cli("stage-enter", "--allow", allow, error="stage-disabled")
                    continue
                cli(
                    "stage-enter",
                    "--allow",
                    str(windows[-1]),
                    error="stage-unavailable",
                )
                assert all(map(gui.IsWindowVisible, windows))
                if mode == "exit":
                    with journal.open("rb"):
                        cli("stage-enter", "--allow", allow, error="stage-journal")
                    assert all(map(gui.IsWindowVisible, windows))
                    assert cli("stage-status")["phase"] == "idle"
                status = cli("stage-enter", "--allow", allow)
                assert status["phase"] == "active"
                assert set(status["hidden"]) == set(windows[2:-1])
                assert status["blocked"] == [], status
                assert [bool(gui.IsWindowVisible(h)) for h in windows] == [
                    True,
                    True,
                    False,
                    False,
                    False,
                    True,
                ]
                assert len(json.loads(journal.read_bytes())["hidden_windows"]) == 3
                cli("stage-enter", "--allow", allow, error="stage-busy")
                if mode in ("dynamic", "crash"):
                    popup = new_window(cleanup, 6, windows[0])
                    intercept("允许窗口的弹窗隐藏", popup, wc.SW_SHOW)
                    assert gui.IsWindowVisible(windows[0])
                if mode == "dynamic":
                    dynamic_windows(cleanup, popup)
                elif mode == "exit":
                    for _ in range(2):
                        assert (
                            len(
                                cli("stage-release", "--window", str(windows[2]))[
                                    "hidden"
                                ]
                            )
                            == 2
                        )
                    assert gui.IsWindowVisible(windows[2])
                    with journal.open("rb"):
                        cli("stage-exit", error="stage-journal")
                    assert cli("stage-status")["phase"] == "recovery-pending"
                    assert all(map(gui.IsWindowVisible, windows))
                    for _ in range(2):
                        assert cli("stage-exit")["phase"] == "idle"
                elif mode == "identity":
                    marker = "PaneSet.Stage.8cf8798d-91e3-47a9-9096-9de9cf230121"
                    hwnd = ctypes.c_void_p(windows[2])
                    USER.GetPropW.restype = ctypes.c_void_p
                    token = USER.GetPropW(hwnd, marker)
                    assert token
                    assert USER.SetPropW(
                        hwnd, marker, ctypes.c_void_p(1 if token != 1 else 2)
                    )
                    cli(
                        "stage-release",
                        "--window",
                        str(windows[2]),
                        error="stage-restore",
                    )
                    cli("stage-exit", error="stage-restore")
                    pending = cli("stage-status")
                    assert pending["phase"] == "recovery-pending"
                    assert pending["hidden"] == [windows[2]]
                    assert not gui.IsWindowVisible(windows[2])
                    assert USER.SetPropW(hwnd, marker, ctypes.c_void_p(token))
                    assert cli("stage-exit")["phase"] == "idle"
                elif mode == "shutdown":
                    cli("shutdown")
                    daemon.wait(timeout=8)
                elif mode == "loss":
                    watcher.kill()
                    wait(lambda: cli("stage-status")["phase"] == "idle")
                    cli("stage-enter", "--allow", allow, error="stage-unprotected")
                elif mode == "both":
                    psutil.Process(daemon.pid).suspend()
                    watcher.kill()
                    daemon.kill()
                    daemon.wait(timeout=8)
                    assert journal.exists()
                    continue
                elif mode == "crash":
                    started = time.perf_counter()
                    daemon.kill()
                    observe("守护进程崩溃后弹窗恢复", popup, True, started)
                    daemon.wait(timeout=8)
                wait(lambda: all(map(gui.IsWindowVisible, windows)))
                if mode == "dynamic":
                    assert placement()[:-1] == before[:-1], (mode, placement(), before)
                else:
                    assert placement() == before, (mode, placement(), before)
            finally:
                with cleanup:
                    if daemon.poll() is None:
                        try:
                            cli("shutdown")
                            daemon.wait(timeout=8)
                        finally:
                            if daemon.poll() is None:
                                daemon.kill()
                                daemon.wait(timeout=8)
                    if watcher:
                        watcher.wait(timeout=8)
            print(mode, "ok", flush=True)
        print("All stage scenarios passed", flush=True)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Assertions must be enabled")
    if sys.argv[1:] in (
        [],
        ["--ui"],
        ["--record"],
        ["--output"],
        ["--real"],
        ["--real", "--rtc"],
        ["--real", "--browser-share"],
        ["--real", "--separate-share"],
        ["--real", "--browser-soak"],
        ["--real-recovery"],
        ["--real-recovery", "--reopen"],
        ["--batch"],
        ["--cycles"],
        ["--soak"],
    ):
        sys.exit(isolated())
    if "--active-output" in sys.argv:
        assert sys.argv[2:] == ["--active-output"]
        sys.argv.append("--output")
    if {"--active-region", "--active-output"}.intersection(sys.argv):
        from stage_capture import ensure_active

        ensure_active(sys.argv[1])
    exercise(sys.argv[1])
