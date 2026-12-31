import ctypes
from contextlib import contextmanager, ExitStack
import tempfile
import json
import os
import subprocess
import sys
import time
from pathlib import Path

import psutil
import win32con as wc
import win32gui as gui
import win32process
import win32ui
import numpy as np


def image(panel):
    dc = gui.GetDC(panel)
    src = win32ui.CreateDCFromHandle(dc)
    buf = src.CreateCompatibleDC()
    bmp = win32ui.CreateBitmap()
    bmp.CreateCompatibleBitmap(src, 960, 540)
    prev = buf.SelectObject(bmp)
    try:
        buf.BitBlt((0, 0), (960, 540), src, (0, 0), wc.SRCCOPY)
        return np.frombuffer(bmp.GetBitmapBits(True), np.uint8).reshape(540, 960, 4)[
            :, :, :3
        ]
    finally:
        buf.SelectObject(prev)
        buf.DeleteDC()
        gui.ReleaseDC(panel, dc)
        gui.DeleteObject(bmp.GetHandle())


def sample_browser_output(panel, hwnd, cli):
    import win32api

    client = psutil.Process(win32process.GetWindowThreadProcessId(panel)[1])
    processes = [client, *client.children(recursive=True)]
    assert {"paneset-app.exe", "panesetd.exe", "paneset-watchdog.exe"} <= {
        p.name() for p in processes
    }
    handle = win32api.OpenProcess(wc.PROCESS_QUERY_INFORMATION, False, client.pid)
    start = time.monotonic()
    try:
        for minute in range(121):
            time.sleep(max(0, start + minute * 60 - time.monotonic()))
            assert gui.IsWindowVisible(panel)
            status = cli("stage-status")
            assert status["allowed"] == [hwnd] and not status["blocked"]
            colors = set()
            deadline = time.monotonic() + 4
            while time.monotonic() < deadline:
                b, g, r = image(panel)[270, 480]
                if g > 150 and b < 100 and r < 100:
                    colors.add("green")
                elif b > 150 and g < 100 and r < 100:
                    colors.add("blue")
                if len(colors) == 2:
                    break
                time.sleep(0.08)
            if len(colors) != 2:
                raise AssertionError((minute, colors, gui.GetWindowText(hwnd)))
            snapshots = [p.memory_full_info() for p in processes]
            print(
                "browser-sample",
                json.dumps(
                    {
                        "minute": minute,
                        "elapsed": round(time.monotonic() - start, 3),
                        "private": snapshots[0].private,
                        "total_private": sum(m.private for m in snapshots),
                        "uss": snapshots[0].uss,
                        "total_uss": sum(m.uss for m in snapshots),
                        "handles": client.num_handles(),
                        "gdi": ctypes.windll.user32.GetGuiResources(
                            ctypes.c_void_p(int(handle)), 0
                        ),
                        "user": ctypes.windll.user32.GetGuiResources(
                            ctypes.c_void_p(int(handle)), 1
                        ),
                    }
                ),
                flush=True,
            )
    finally:
        handle.Close()


APPLICATIONS = [
    ("notepad", Path(os.environ["SystemRoot"]) / "System32/notepad.exe"),
    (
        "chrome",
        Path(os.environ["ProgramFiles"]) / "Google/Chrome/Application/chrome.exe",
    ),
    (
        "edge",
        Path(os.environ["ProgramFiles(x86)"]) / "Microsoft/Edge/Application/msedge.exe",
    ),
]


@contextmanager
def opened_app(app, exe, root, wait, sharing):
    text = app == "notepad"
    if text:
        page = root / "sample.txt"
        page.write_text("PaneSet sample")
        args = [exe, page]
    else:
        page = root / (app + ".html")
        page.write_text("""<title>Dynamic sample</title><style>body{background:#20e020}</style>
<script>let n=0; setInterval(()=>{document.body.style.background=++n%2?'#2040e0':'#20e020';document.title='Dynamic sample '+n},250)</script>""")
        args = [
            exe,
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-background-networking",
            "--disable-sync",
            "--disable-extensions",
            "--disable-component-update",
            "--user-data-dir=" + str(root / app),
            "--app=" + page.as_uri(),
        ]
    if sharing:
        args[1:1] = [
            "--allow-loopback-in-peer-connection",
            "--remote-debugging-port=0",
            "--remote-debugging-address=127.0.0.1",
            "--auto-select-window-capture-source-by-title=PaneSet",
        ]
    proc = subprocess.Popen(args)
    hwnd = None

    def locate():
        windows = []

        def collect(h, _):
            if (
                win32process.GetWindowThreadProcessId(h)[1] == proc.pid
                and gui.IsWindowVisible(h)
                and gui.GetClassName(h) == ("Notepad" if text else "Chrome_WidgetWin_1")
            ):
                windows.append(h)

        gui.EnumWindows(collect, None)
        return windows and max(windows, key=lambda h: gui.GetClientRect(h)[2])

    try:
        wait(locate, 10)
        hwnd = locate()
        gui.SetWindowPos(hwnd, 0, 250, 150, 920, 630, wc.SWP_SHOWWINDOW)
        time.sleep(0.6)
        yield proc, hwnd, page
    finally:
        if (
            hwnd
            and gui.IsWindow(hwnd)
            and win32process.GetWindowThreadProcessId(hwnd)[1] == proc.pid
        ):
            gui.PostMessage(hwnd, wc.WM_CLOSE, 0, 0)
        try:
            proc.wait(timeout=3)
        except subprocess.TimeoutExpired:
            for child in psutil.Process(proc.pid).children(recursive=True):
                try:
                    child.terminate()
                except psutil.NoSuchProcess:
                    pass
            proc.kill()
            proc.wait(timeout=3)


def exercise_apps(bin_dir, env, root, find, summon, controls, click, wait):
    def cli(*args):
        reply = subprocess.check_output(
            [
                bin_dir / "paneset.exe",
                "--socket",
                env["PANESET_IPC_SOCKET"],
                "--json",
                *args,
            ],
            timeout=5,
        )
        return json.loads(reply)["payload"]["Ok"]["data"]

    failures = []
    for app, exe in APPLICATIONS:
        if "--browser-soak" in sys.argv and app != "chrome":
            continue
        if not exe.exists() and "--browser-soak" in sys.argv:
            raise FileNotFoundError(exe)
        if not exe.exists():
            print("unavailable", app, flush=True)
            continue
        text = app == "notepad"
        separate = not text and "--separate-share" in sys.argv
        sharing = not text and ("--browser-share" in sys.argv or separate)
        with ExitStack() as cleanup:
            try:
                proc, hwnd, page = cleanup.enter_context(
                    opened_app(app, exe, root, wait, sharing and not separate)
                )
                sender = root
                if separate:
                    sender = root / "peer"
                    sender.mkdir(exist_ok=True)
                    sender_proc, sender_hwnd, page = cleanup.enter_context(
                        opened_app(app, exe, sender, wait, True)
                    )
                    assert sender_proc.pid != proc.pid
                assert cli("stage-enter", "--allow", str(hwnd))["allowed"] == [hwnd]
                summon()
                wait(controls)
                click(330, 30)
                wait(lambda: find("PaneSetStageOutput"))
                panel = find("PaneSetStageOutput")
                time.sleep(0.35)
                if text:
                    edit = gui.FindWindowEx(hwnd, 0, "Edit", None)
                    assert edit
                    before = image(panel)
                    gui.SendMessage(
                        edit, wc.WM_SETTEXT, 0, "PaneSet test text   " * 300
                    )
                    time.sleep(0.4)
                    changed = int(np.any(before != image(panel), axis=2).sum())
                    print(app, "changed pixels", changed, flush=True)
                    assert changed > 1000
                    gui.SendMessage(edit, 0x00B9, 0, 0)
                    menu = gui.GetMenu(hwnd)
                    help_menu = gui.GetSubMenu(menu, gui.GetMenuItemCount(menu) - 1)
                    command = gui.GetMenuItemID(
                        help_menu, gui.GetMenuItemCount(help_menu) - 1
                    )
                    assert command > 0
                    gui.PostMessage(hwnd, wc.WM_COMMAND, command, 0)

                    def owned_dialog():
                        found = []

                        def collect(h, _):
                            if (
                                gui.GetClassName(h) == "#32770"
                                and gui.GetWindow(h, wc.GW_OWNER) == hwnd
                                and win32process.GetWindowThreadProcessId(h)[1]
                                == proc.pid
                            ):
                                found.append(h)

                        gui.EnumWindows(collect, None)
                        return found and found[0]

                    wait(owned_dialog, 4)
                    dialog = owned_dialog()
                    try:
                        wait(lambda: dialog in cli("stage-status")["hidden"])
                        assert not gui.IsWindowVisible(dialog)
                        assert cli("stage-release", "--window", str(dialog))[
                            "allowed"
                        ] == [
                            hwnd,
                            dialog,
                        ]
                        wait(lambda: gui.IsWindowVisible(dialog))
                    finally:
                        gui.PostMessage(dialog, wc.WM_CLOSE, 0, 0)
                    wait(
                        lambda: (
                            not gui.IsWindow(dialog)
                            and cli("stage-status")["allowed"] == [hwnd]
                        )
                    )
                    print(app, "modal hidden, released, removed", flush=True)
                else:
                    counts = set()
                    for _ in range(24):
                        b, g, r = image(panel)[270, 480]
                        counts.add(
                            "green"
                            if g > 150 and b < 100
                            else "blue"
                            if b > 150 and g < 100
                            else "other"
                        )
                        time.sleep(0.07)
                    print(
                        app,
                        "colors",
                        sorted(counts),
                        "exstyle",
                        hex(gui.GetWindowLong(hwnd, wc.GWL_EXSTYLE)),
                        flush=True,
                    )
                    if "--browser-soak" in sys.argv:
                        sample_browser_output(panel, hwnd, cli)
                    if "--rtc" in sys.argv:
                        from stage_loopback import verify_loopback

                        verify_loopback(image, panel)
                    if sharing:
                        from stage_browser import verify_window

                        fixture = gui.FindWindow("PaneSetStageWindow", None)
                        assert fixture
                        popup = gui.SendMessage(fixture, wc.WM_APP, 7, hwnd)
                        assert popup and gui.GetWindow(popup, wc.GW_OWNER) == hwnd
                        try:
                            left, top, right, bottom = gui.GetWindowRect(hwnd)
                            gui.SetWindowPos(
                                popup,
                                wc.HWND_TOPMOST,
                                (left + right) // 2 - 160,
                                (top + bottom) // 2 - 100,
                                320,
                                200,
                                wc.SWP_NOACTIVATE,
                            )
                            gui.SendMessage(popup, wc.WM_APP + 2, 0x2020F0, 0)
                            with (root / "watchdog.json").open("rb"):
                                gui.SendMessage(
                                    popup, wc.WM_APP + 1, wc.SW_SHOWNOACTIVATE, 0
                                )
                                wait(lambda: popup in cli("stage-status")["blocked"])
                                assert gui.IsWindowVisible(popup)
                                if separate:
                                    assert not gui.IsWindowVisible(sender_hwnd)
                                verify_window(sender, app, page, wait, panel)
                                if separate:
                                    status = cli("stage-status")
                                    assert (
                                        status["allowed"] == [hwnd]
                                        and sender_hwnd in status["hidden"]
                                    )
                                    assert not gui.IsWindowVisible(sender_hwnd)
                                    print(
                                        app,
                                        "separate sharing process excluded",
                                        flush=True,
                                    )
                                assert gui.IsWindowVisible(popup)
                            wait(lambda: not gui.IsWindowVisible(popup))
                            print(
                                app,
                                "visible popup excluded from central regions",
                                flush=True,
                            )
                        finally:
                            if gui.IsWindow(popup):
                                gui.SendMessage(popup, wc.WM_CLOSE, 0, 0)
                    process = psutil.Process(proc.pid)
                    wait(lambda: image(panel).any())
                    process.suspend()
                    try:
                        time.sleep(0.17)
                        assert image(panel).any(), "短暂暂停期间丢弃了仍然有效的授权帧"
                        wait(lambda: not image(panel).any(), 2)
                    finally:
                        process.resume()
                    wait(lambda: image(panel).any())
                    print(app, "stale frame removed", flush=True)
                    assert counts == {"green", "blue"}
                gui.ShowWindow(hwnd, wc.SW_MINIMIZE)
                wait(lambda: not image(panel).any())
                gui.ShowWindow(hwnd, wc.SW_RESTORE)
                wait(lambda: image(panel).any())
                print(app, "minimize restore passed", flush=True)
                import win32api

                for monitor, _, _ in win32api.EnumDisplayMonitors():
                    x, y, _, _ = win32api.GetMonitorInfo(monitor)["Work"]
                    gui.SetWindowPos(
                        hwnd, 0, x + 100, y + 100, 820, 560, wc.SWP_NOACTIVATE
                    )
                    time.sleep(0.35)
                    wait(lambda: image(panel).any())
                    assert cli("stage-status")["allowed"] == [hwnd]
                    print(
                        app,
                        "display",
                        x,
                        y,
                        "dpi",
                        ctypes.windll.user32.GetDpiForWindow(hwnd),
                        flush=True,
                    )
            except Exception as exc:
                import traceback

                traceback.print_exc()
                failures.append((app, str(exc)))
            finally:
                if controls():
                    click(-115, 30)
                    wait(lambda: not controls())
                if cli("stage-status")["phase"] != "idle":
                    cli("stage-exit")
    assert not failures, failures


def check_reopen(app, proc, root, keeper, cli, pipe, request, wait):
    page = root / f"{app}-window.html"
    page.write_text("<title>PaneSet Reopen</title><body>Sample</body>", encoding="utf8")
    assert proc.args[-1].startswith("--app=")

    def open_window():
        subprocess.run(
            [*proc.args[:-1], "--app=" + page.as_uri()],
            check=True,
            timeout=10,
            stdout=subprocess.DEVNULL,
        )
        matches = []

        def collect(hwnd, _):
            if (
                win32process.GetWindowThreadProcessId(hwnd)[1] == proc.pid
                and gui.GetClassName(hwnd) == "Chrome_WidgetWin_1"
                and "PaneSet Reopen" in gui.GetWindowText(hwnd)
            ):
                matches.append(hwnd)

        def ready():
            gui.EnumWindows(collect, None)
            return bool(matches)

        wait(ready)
        (hwnd,) = matches
        return hwnd

    def close_window(hwnd):
        gui.PostMessage(hwnd, wc.WM_CLOSE, 0, 0)
        wait(lambda: not gui.IsWindow(hwnd))

    first = open_window()
    wait(lambda: gui.IsWindowVisible(first))
    identity = win32process.GetWindowThreadProcessId(first)
    title = gui.GetWindowText(first)
    bundle = root / f"{app}-review.json"
    cli(
        "review-save", str(bundle), "--windows", f"{first},{keeper}", "--layout", "grid"
    )
    active = cli("stage-enter", "--allow", f"{keeper},{first}")
    assert active["allowed"] == [keeper, first]
    close_window(first)
    second = open_window()
    assert identity == win32process.GetWindowThreadProcessId(second)
    assert title == gui.GetWindowText(second)
    wait(lambda: second in request(pipe, "stage-status")["hidden"])
    assert not gui.IsWindowVisible(second)
    assert request(pipe, "stage-status")["allowed"] == [keeper]
    assert request(pipe, "stage-exit")["phase"] == "idle"
    wait(lambda: gui.IsWindowVisible(second))
    gui.SetWindowPos(second, 0, 420, 220, 900, 540, wc.SWP_NOACTIVATE)
    before = gui.GetWindowRect(keeper), gui.GetWindowRect(second)
    cli("review-restore", str(bundle), error="review-stale")
    assert before == (gui.GetWindowRect(keeper), gui.GetWindowRect(second))
    close_window(second)
    print(
        app,
        "replacement isolated, review rejected, identical handle",
        first == second,
        flush=True,
    )


def check_recovery(bin_dir, pipe, windows, cli, request, wait):
    with (
        tempfile.TemporaryDirectory(prefix="paneset-apps-") as directory,
        ExitStack() as cleanup,
    ):
        root = Path(directory)
        apps = {}
        browsers = {}
        for app, exe in APPLICATIONS:
            if not exe.exists():
                print("unavailable", app, flush=True)
                continue
            proc, hwnd, _ = cleanup.enter_context(
                opened_app(app, exe, root, wait, False)
            )
            apps[app] = hwnd
            if app != "notepad":
                browsers[app] = proc
        assert apps
        print("recovery windows", sorted(apps), flush=True)
        journal = root / "watchdog.json"
        daemon = subprocess.Popen(
            [
                bin_dir / "panesetd.exe",
                "--socket",
                pipe,
                "--state-dir",
                directory,
                "--enable-stage",
            ],
            creationflags=8,
        )
        watcher = None
        try:
            wait(lambda: journal.exists() and cli("status")["watchdog_ready"])
            watcher = next(
                p
                for p in psutil.Process(daemon.pid).children()
                if p.name() == "paneset-watchdog.exe"
            )
            assert Path(watcher.exe()).resolve() == bin_dir / "paneset-watchdog.exe"
            if "--reopen" in sys.argv:
                assert browsers
                for app, proc in browsers.items():
                    check_reopen(app, proc, root, windows[0], cli, pipe, request, wait)
                wait(lambda: all(map(gui.IsWindowVisible, apps.values())))
            tracked = [*apps.values(), windows[0]]

            def placement():
                return [
                    (gui.GetWindowRect(h), gui.GetWindowPlacement(h)[1:])
                    for h in tracked
                ]

            before = placement()
            bundle = root / "live.json"
            cli(
                "review-save",
                str(bundle),
                "--windows",
                ",".join(map(str, tracked)),
                "--layout",
                "grid",
            )
            cli("review-restore", str(bundle))
            wait(
                lambda: all(
                    a[0] != b[0] for a, b in zip(placement(), before, strict=True)
                )
            )
            cli("undo")
            wait(lambda: placement() == before)
            print("real review undo restored", flush=True)
            for crash in (False, True):
                result = cli("stage-enter", "--allow", str(windows[0]))
                assert set(apps.values()).issubset(result["hidden"]), result
                assert not any(map(gui.IsWindowVisible, apps.values()))
                assert gui.IsWindowVisible(windows[0])
                started = time.perf_counter()
                if crash:
                    daemon.kill()
                else:
                    assert request(pipe, "stage-exit")["phase"] == "idle"
                wait(lambda: all(map(gui.IsWindowVisible, apps.values())))
                elapsed = (time.perf_counter() - started) * 1000
                wait(lambda: placement() == before)
                print(
                    "crash" if crash else "exit_ipc",
                    "all visible_ms",
                    round(elapsed, 2),
                    "original bounds and show state restored",
                    flush=True,
                )
            wait(lambda: not journal.exists())
        finally:
            if daemon.poll() is None:
                daemon.kill()
            daemon.wait(timeout=8)
            if watcher:
                watcher.wait(timeout=8)
