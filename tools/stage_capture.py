"""Window recording and loopback sharing for stage_e2e.py --record."""

from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import ctypes as c
import hashlib
import socket
import subprocess
import time

import av
import win32con as wc
import win32gui as gui


def samples(source, digests=None):
    with av.open(
        source,
        format="mpegts",
        buffer_size=188 * 4,
        options={"analyzeduration": "100000", "probesize": "32768"},
    ) as stream:
        for frame in stream.decode(video=0):
            rgb = frame.to_ndarray(format="rgb24")
            if digests is not None:
                digests.append(hashlib.sha256(rgb.tobytes()).digest())
            colors = rgb[::8, ::8].astype("int16")
            r, g, b = colors.transpose(2, 0, 1)
            if ((g < 120) & (b < 120))[:15].mean() > 0.15 or ((g > 150) & (b > 150))[
                :15
            ].mean() > 0.15:
                yield "occlusion"
                continue
            yield (
                "red"
                if ((r > 180) & (g < 70) & (b < 70)).mean() > 0.01
                else "green"
                if (g - b).mean() > 80
                else "blue"
                if (b - g).mean() > 80
                else "other"
            )


def inspect_capture(path, region):
    counts = dict(frames=0, control=0, caption=0, red=0, unexpected=0)
    with av.open(str(path)) as stream:
        for frame in stream.decode(video=0):
            r, g, b = frame.to_ndarray(format="rgb24").transpose(2, 0, 1)
            green = (g > 155) & (b < 105) & (r < 95)
            blue = (b > 155) & (g < 105) & (r < 95)
            unexpected = ~(green | blue)
            counts["frames"] += 1
            counts["red"] += int(((r > 180) & (g < 70) & (b < 70)).sum() > 100)
            counts["unexpected"] += int(unexpected.sum() > 100)
            if region:
                assert (frame.width, frame.height) == (612, 360)
                counts["control"] += int(unexpected[:130, 32:580].sum() > 100)
                counts["caption"] += int(unexpected[148:179, 138:420].sum() > 100)
    return counts


def receive(listener, seen, digests):
    with listener.accept()[0] as conn:
        conn.settimeout(7)
        with conn.makefile("rb", buffering=0) as wire:
            seen.extend(samples(wire, digests))


def ensure_active(name):
    u = c.windll.user32
    u.OpenInputDesktop.restype = c.c_void_p
    h = u.OpenInputDesktop(0, False, 1)
    assert h
    try:
        buf = c.create_unicode_buffer(256)
        assert u.GetUserObjectInformationW(c.c_void_p(h), 2, buf, c.sizeof(buf), None)
        assert buf.value == name and name.startswith("PaneSetStageTest")
    finally:
        u.CloseDesktop(c.c_void_p(h))


def position_region(name, hwnd, hud, other):
    ensure_active(name)
    x, y, right, bottom = gui.GetWindowRect(hud)
    assert right - x == 548 and bottom - y == 130
    gui.SetWindowPos(
        hwnd, 0, x - 100, y - 80, 800, 620, wc.SWP_NOACTIVATE | wc.SWP_NOZORDER
    )
    assert gui.IsWindowVisible(hud)
    left, top = gui.ClientToScreen(hwnd, (0, 0))
    assert left < x and top < y

    gui.SetWindowPos(
        other, 0, x - 100, y - 80, 800, 620, wc.SWP_NOACTIVATE | wc.SWP_NOZORDER
    )
    gui.SendMessage(other, wc.WM_APP + 2, 0xE04020, 0)
    time.sleep(0.25)
    assert gui.WindowFromPoint((x + 50, y + 52)) == hud
    return x, y


def switch_tasks(name, hwnd, other, hud, *, panel=None, verify=None):
    import win32api

    targets = {hwnd, other}
    if panel:
        assert gui.GetClassName(panel) == "PaneSetStageOutput"
        targets.add(panel)
    print("task targets", hwnd, other, panel, "controls", hud, flush=True)
    for _ in range(4):
        ensure_active(name)
        before = gui.GetForegroundWindow()
        assert before in targets or before == hud
        try:
            win32api.keybd_event(wc.VK_MENU, 0, 0, 0)
            win32api.keybd_event(wc.VK_TAB, 0, 0, 0)
            time.sleep(0.06)
        finally:
            win32api.keybd_event(wc.VK_TAB, 0, wc.KEYEVENTF_KEYUP, 0)
            win32api.keybd_event(wc.VK_MENU, 0, wc.KEYEVENTF_KEYUP, 0)
        time.sleep(0.28)
        after = gui.GetForegroundWindow()
        print("switch", before, after, flush=True)
        assert after in targets and after != before
        if verify:
            verify()
    print("AltTab 4", flush=True)


def record_window(
    name,
    hwnd,
    status,
    wait,
    close_window,
    hud=None,
    other=None,
    *,
    output=None,
    journal=None,
    switch_from=None,
):
    region = hud is not None
    if region:
        x, y = position_region(name, hwnd, hud, other)
    assert gui.GetClassName(hwnd) == "PaneSetStageWindow"
    title = name + "Allowed"
    gui.SetWindowText(hwnd, title)
    assert gui.FindWindow(None, title) == hwnd
    if output:
        assert not region and gui.GetClassName(output) == "PaneSetStageOutput"
        title = gui.GetWindowText(output)
        assert title == "PaneSet 演示输出" and gui.FindWindow(None, title) == output
    out = Path(__file__).resolve().parents[1] / "target" / name
    out.mkdir()
    print("recording", out, flush=True)
    seen = []

    def paint(color):
        assert gui.SendMessage(hwnd, wc.WM_APP + 2, color, 0)

    paint(0x20E020)
    with socket.socket() as listener, ThreadPoolExecutor(max_workers=1) as pool:
        listener.bind(("127.0.0.1", 0))
        listener.listen(1)
        listener.settimeout(8)
        port = listener.getsockname()[1]
        received_hashes = []
        receiver = pool.submit(receive, listener, seen, received_hashes)
        args = [
            "ffmpeg",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "gdigrab",
            "-draw_mouse",
            "0",
            "-framerate",
            "60" if region else "30",
            *(
                [
                    "-offset_x",
                    str(x - 32),
                    "-offset_y",
                    str(y),
                    "-video_size",
                    "612x360",
                ]
                if region
                else []
            ),
            "-i",
            "desktop" if region else "title=" + title,
            "-map",
            "0:v",
            "-an",
            "-vf",
            "crop=trunc(iw/2)*2:trunc(ih/2)*2",
            "-c:v",
            "libx264",
            "-threads",
            "2",
            "-preset",
            "ultrafast",
            "-tune",
            "zerolatency",
            "-g",
            "12",
            "-pix_fmt",
            "yuv420p",
            "-t",
            "20" if output else "8",
            "-f",
            "tee",
            f"[f=mpegts]record.ts|[f=mpegts:flush_packets=1]tcp://127.0.0.1:{port}",
        ]
        if region:
            ensure_active(name)
        with subprocess.Popen(
            args,
            stdin=subprocess.PIPE,
            cwd=out,
            creationflags=subprocess.CREATE_NO_WINDOW,
        ) as encoder:
            try:
                wait(lambda: len(seen) > 3 or encoder.poll() is not None, 6)
                assert encoder.poll() is None and {"green", "blue"}.intersection(
                    seen
                ), seen[:8]
                if region:
                    switch_tasks(name, hwnd, other, hud)
                elif switch_from:
                    assert output
                    switch_tasks(name, hwnd, output, switch_from)
                    assert status()["allowed"] == [hwnd]
                popup = gui.SendMessage(hwnd, wc.WM_APP, 7, hwnd)
                try:
                    x, y = (
                        (x + 98, y + 148)
                        if region
                        else gui.ClientToScreen(hwnd, (28, 28))
                    )
                    gui.SetWindowPos(
                        popup, 0, x, y, 300, 190, wc.SWP_NOACTIVATE | wc.SWP_NOZORDER
                    )
                    assert gui.GetWindowRect(popup) == (x, y, x + 300, y + 190)
                    assert gui.SendMessage(popup, wc.WM_APP + 2, 0x2020F0, 0)
                    latencies = []
                    if output:
                        with journal.open("rb"):
                            gui.SendMessage(popup, wc.WM_APP + 1, wc.SW_SHOW, 0)
                            wait(lambda: popup in status()["blocked"])
                            assert gui.IsWindowVisible(popup)
                            visible_at = time.perf_counter()
                            start = len(seen)
                            paint(0xE04020)
                            wait(lambda: seen[start:].count("blue") >= 4, 3)
                            print(
                                "blue received",
                                len(seen),
                                round(time.perf_counter() - visible_at, 3),
                                flush=True,
                            )
                            paint(0x20E020)
                            wait(
                                lambda: "green" in seen[seen.index("blue", start) :], 3
                            )
                            time.sleep(max(0, 0.4 - (time.perf_counter() - visible_at)))
                            assert gui.IsWindowVisible(popup)
                            print(
                                "live frames during popup",
                                len(seen) - start,
                                flush=True,
                            )
                        wait(lambda: not gui.IsWindowVisible(popup))
                        print("visible overlapping popup ok", flush=True)
                    for _ in range(12 if region or output else 1):
                        started = time.perf_counter()
                        gui.SendMessage(popup, wc.WM_APP + 1, wc.SW_SHOW, 0)
                        wait(lambda: not gui.IsWindowVisible(popup), 1)
                        latencies.append(
                            round((time.perf_counter() - started) * 1000, 2)
                        )
                        time.sleep(0.05)
                    print("hide_ms", latencies, flush=True)
                    wait(lambda: popup in status()["hidden"])
                    assert gui.IsWindowVisible(hwnd)
                    for color, label in [(0xE04020, "blue"), (0x20E020, "green")]:
                        start = len(seen)
                        paint(color)
                        if region:
                            gui.SendMessage(other, wc.WM_APP + 2, color, 0)
                        wait(lambda: seen[start:].count(label) >= 4, 3)
                    time.sleep(0.2)
                finally:
                    close_window(popup)
            finally:
                if encoder.poll() is None:
                    try:
                        encoder.communicate(b"q", timeout=4)
                    except subprocess.TimeoutExpired:
                        encoder.kill()
                        raise
        assert encoder.returncode == 0
        receiver.result(timeout=8)
    recorded_hashes = []
    recorded = list(samples(str(out / "record.ts"), recorded_hashes))
    counts = inspect_capture(out / "record.ts", region)
    print("pixel audit", counts, flush=True)
    assert recorded_hashes == received_hashes and counts["frames"] == len(seen)
    print(
        "recorded",
        len(recorded),
        "received",
        len(seen),
        "green",
        seen.count("green"),
        "blue",
        seen.count("blue"),
        "red",
        seen.count("red"),
        "occlusion",
        seen.count("occlusion"),
        flush=True,
    )
    assert recorded == seen and not {"occlusion", "other"}.intersection(seen)
    assert not counts["unexpected"], counts
    assert "red" not in seen
