"""Windows 原生分区投放验收。默认仅准备，--active 在专用桌面执行拖动。"""

import argparse
import ctypes as ct
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
import traceback
import uuid
from ctypes import wintypes as wt
from pathlib import Path

import psutil
import win32api as api
import win32con as wc
import win32event
import win32gui as gui
import win32job as job
import win32pipe
import win32process as wp
import win32service as desktops

USER = ct.WinDLL("user32", use_last_error=True)
DWM = ct.WinDLL("dwmapi")
HOST_TEST = "drag_monitor::preview_tests::windows_drag::windows_drag_host"
BINARIES = ("input-tests.exe", "panesetd.exe", "paneset-watchdog.exe")
GAP = 12
MOVE = wc.SWP_NOACTIVATE | wc.SWP_NOZORDER


def require(ok, why):
    if not ok:
        raise RuntimeError(why)


def wait(check, why, seconds=5):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if result := check():
            return result
        time.sleep(0.02)
    raise TimeoutError(why)


def desktop_name(handle):
    return desktops.GetUserObjectInformation(handle, wc.UOI_NAME)


def current_desktop():
    return desktop_name(desktops.GetThreadDesktop(api.GetCurrentThreadId()))


def input_desktop():
    handle = desktops.OpenInputDesktop(0, False, wc.DESKTOP_READOBJECTS)
    try:
        return desktop_name(handle)
    finally:
        handle.CloseDesktop()


def environment(folder, name):
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith("PANESET_")}
    env.update(
        PANESET_QA_DESKTOP=name,
        PANESET_QA_MOUSE_TAG=str(1 + int.from_bytes(os.urandom(3), "little")),
        PANESET_STATE_DIR=str(folder / "state"),
        PANESET_SETTINGS_PATH=str(folder / "settings.json"),
        PANESET_IPC_SOCKET="\\\\.\\pipe\\" + name,
        PANESET_SINGLE_INSTANCE_MUTEX="Local\\" + name,
        PANESET_ENABLE_STAGE="0",
        TEMP=str(folder),
        TMP=str(folder),
        LOCALAPPDATA=str(folder / "local"),
        APPDATA=str(folder / "roaming"),
        PYTHONUTF8="1",
    )
    for key in ("LOCALAPPDATA", "APPDATA"):
        Path(env[key]).mkdir()
    slots = ("summon", "mru2", "screen_select", "screen_all", "undo")
    settings = {
        "theme": "light",
        "default_layout": "columns",
        "default_live_group": False,
        "drag_enabled": True,
        "drag_modifier": "alt",
        "gap_px": GAP,
        "hotkeys": {
            key: {"enabled": False, "combo": {"modifiers": 7, "vk": wc.VK_F18 + i}}
            for i, key in enumerate(slots)
        },
    }
    Path(env["PANESET_SETTINGS_PATH"]).write_text(
        json.dumps(settings), encoding="utf-8"
    )
    return env


def require_idle():
    keys = (
        wc.VK_LBUTTON,
        wc.VK_RBUTTON,
        wc.VK_CONTROL,
        wc.VK_MENU,
        wc.VK_SHIFT,
        wc.VK_LWIN,
        wc.VK_RWIN,
    )
    require(all(api.GetAsyncKeyState(k) >= 0 for k in keys), "按键或鼠标按钮未松开")


def supervise(package, active, folder, desk, name):
    token = job.CreateJobObject(None, "")
    source = process = None
    switched = False
    cursor = None

    def check_job():
        counts = job.QueryInformationJobObject(
            token, job.JobObjectBasicAccountingInformation
        )
        require(
            counts["ActiveProcesses"] == 4 or (folder / "done").exists(),
            "测试进程集合改变",
        )

    try:
        info = job.QueryInformationJobObject(
            token, job.JobObjectExtendedLimitInformation
        )
        info["BasicLimitInformation"]["LimitFlags"] |= (
            job.JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        )
        job.SetInformationJobObject(token, job.JobObjectExtendedLimitInformation, info)
        if active:
            source = desktops.OpenInputDesktop(
                0, False, wc.DESKTOP_READOBJECTS | wc.DESKTOP_SWITCHDESKTOP
            )
            require(
                desktop_name(source).lower() == current_desktop().lower() == "default",
                "只能从 Default 启动",
            )
        startup = wp.STARTUPINFO()
        startup.lpDesktop = name
        mode = "--active" if active else "--prepare"
        script = str(Path(__file__).resolve())
        command = [sys.executable, "-B", script, str(package), mode, "--worker", name]
        process, thread, _, _ = wp.CreateProcess(
            sys.executable,
            subprocess.list2cmdline(command),
            None,
            None,
            False,
            wc.DETACHED_PROCESS | wc.CREATE_SUSPENDED,
            environment(folder, name),
            str(folder),
            startup,
        )
        try:
            job.AssignProcessToJobObject(token, process)
            wp.ResumeThread(thread)
        except BaseException:
            wp.TerminateProcess(process, 1)
            raise
        finally:
            thread.Close()
        deadline = time.monotonic() + (65 if active else 25)
        while win32event.WaitForSingleObject(process, 50) == win32event.WAIT_TIMEOUT:
            if time.monotonic() > deadline:
                raise TimeoutError("投放验收超时")
            if switched:
                require(input_desktop() == name, "已离开测试桌面")
                check_job()
            elif (folder / "ready").exists() and not (folder / "start").exists():
                check_job()
                if active:
                    require(input_desktop().lower() == "default", "输入桌面已改变")
                    require_idle()
                    cursor = api.GetCursorPos()
                    desk.SwitchDesktop()
                    switched = True
                    require(input_desktop() == name, "测试桌面未激活")
                (folder / "start").touch()
        require(
            wp.GetExitCodeProcess(process) == 0 and (folder / "done").exists(),
            "验收进程失败",
        )
        require(switched == active, "运行模式不符")
    finally:
        try:
            token.Close()
            if process:
                win32event.WaitForSingleObject(process, 1500)
                process.Close()
        finally:
            if source:
                try:
                    if input_desktop() == name:
                        source.SwitchDesktop()
                        require(input_desktop().lower() == "default", "未恢复 Default")
                        if cursor is not None:
                            api.SetCursorPos(cursor)
                        print("Restored Default", flush=True)
                finally:
                    source.CloseDesktop()


def run(package, active):
    for exe in BINARIES:
        require((package / exe).is_file(), f"缺少 {exe}")
    name = "PaneSetVerify" + uuid.uuid4().hex
    access = 0x1FF if active else 0x1FF & ~wc.DESKTOP_SWITCHDESKTOP
    desk = desktops.CreateDesktop(name, 0, access, None)
    try:
        require(desktop_name(desk) == name, "测试桌面创建失败")
        with tempfile.TemporaryDirectory(prefix="paneset-drag-") as tmp:
            folder = Path(tmp)
            try:
                supervise(package, active, folder, desk, name)
            finally:
                log = folder / "worker.log"
                if log.exists():
                    print(log.read_text(encoding="utf-8"), end="")
    finally:
        desk.CloseDesktop()
    print(
        "PASS",
        "8 次投放和撤销，4 次取消" if active else "--prepare 后台准备，未运行输入测试",
    )


def request(command, **fields):
    pipe = os.environ["PANESET_IPC_SOCKET"]
    win32pipe.WaitNamedPipe(pipe, 5000)
    with open(pipe, "r+b", buffering=0) as conn:
        conn.write(
            json.dumps({"id": 1, "command": {"type": command, **fields}}).encode()
            + b"\n"
        )
        data = bytearray()
        while not data.endswith(b"\n"):
            chunk = conn.read(65536)
            require(chunk, "命名管道意外关闭")
            data.extend(chunk)
    payload = json.loads(data)["payload"]
    require("Ok" in payload, payload.get("Err"))
    return payload["Ok"]["data"]


def bounds(hwnd):
    rect = wt.RECT()
    if DWM.DwmGetWindowAttribute(wt.HWND(hwnd), 9, ct.byref(rect), ct.sizeof(rect)):
        return gui.GetWindowRect(hwnd)
    return rect.left, rect.top, rect.right, rect.bottom


def pid(hwnd):
    return wp.GetWindowThreadProcessId(hwnd)[1]


def top_windows():
    found = []
    gui.EnumWindows(lambda h, _: found.append(h) or True, None)
    return found


def canvas(handles):
    cls = gui.WNDCLASS()
    cls.lpszClassName = "PaneSetDragSample"
    cls.lpfnWndProc = gui.DefWindowProc
    gui.RegisterClass(cls)
    x, y, r, b = api.GetMonitorInfo(api.MonitorFromPoint((0, 0)))["Work"]
    dx, dy = (r - x) // 3, (b - y) // 2
    for i in range(6):
        h = gui.CreateWindowEx(
            wc.WS_EX_APPWINDOW,
            cls.lpszClassName,
            f"PaneSet {i + 1}",
            wc.WS_OVERLAPPEDWINDOW,
            x + 24 + i % 3 * dx,
            y + 35 + i // 3 * dy,
            min(666, dx - 40),
            min(427, dy - 55),
            0,
            0,
            0,
            None,
        )
        gui.ShowWindow(h, wc.SW_SHOWNOACTIVATE)
        handles.append(h)
    gui.PumpMessages()
    for h in handles:
        gui.DestroyWindow(h)


def verify_processes(app, package):
    children = psutil.Process().children(recursive=True)
    require(
        app.poll() is None
        and len(children) == len(BINARIES)
        and {Path(p.exe()) for p in children} == {package / exe for exe in BINARIES},
        f"测试进程集合不符 {[p.name() for p in children]}",
    )
    require(
        all(
            pid(h) in (os.getpid(), app.pid)
            for h in top_windows()
            if gui.IsWindowVisible(h)
        ),
        "专用桌面存在其他可见窗口",
    )
    return children


def exercise(package, name, handles, active):
    before = {h: bounds(h) for h in handles}
    exe = str(package / BINARIES[0])
    command = [exe, "--ignored", "--exact", HOST_TEST, "--test-threads=1"]
    app = subprocess.Popen(
        command,
        cwd=package,
        creationflags=wc.DETACHED_PROCESS,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.STDOUT,
    )
    host = None
    try:

        def find_host_windows():
            require(app.poll() is None, "原生测试宿主提前退出")
            owned = {gui.GetClassName(h): h for h in top_windows() if pid(h) == app.pid}
            classes = (
                "PaneSetPanelsPreviewHost",
                "PaneSetOverviewHudWindow",
                "PaneSetDragOverlayWindow",
                "PaneSetUndoToastWindow",
            )
            if all(cls in owned for cls in classes):
                return tuple(owned[cls] for cls in classes)

        host, hud, overlay, toast = wait(find_host_windows, "原生宿主窗口不全", 9)
        children = verify_processes(app, package)
        require(
            not any(map(gui.IsWindowVisible, (hud, overlay, toast))), "初始浮层可见"
        )
        view = request("overview")
        require(
            {(w["identity"]["id"], w["identity"]["pid"]) for w in view["windows"]}
            == {(h, os.getpid()) for h in handles},
            "候选窗口集合不符",
        )
        require(
            not request("list-snapshots") and request("live-group-get") is None,
            "初始状态不为空",
        )
        display = next(d for d in view["displays"] if d["is_primary"])
        require(
            current_desktop() == name and input_desktop() != name,
            "准备阶段必须使用非活动桌面",
        )
        print("已核验 6 个合成窗口、原生宿主、守护进程、看门狗及初始状态", flush=True)
        Path("ready").touch()
        wait(lambda: Path("start").exists(), "等待专用桌面")
        if active:
            drag_cases(name, app, package, handles, before, display, overlay, toast)
        if not active:
            require(input_desktop() != name, "后台测试桌面意外激活")
        require({h: bounds(h) for h in handles} == before, "最终几何未恢复")
        require(not request("list-snapshots"), "残留快照")
        verify_processes(app, package)
        Path("done").touch()
    finally:
        if host and app.poll() is None and gui.IsWindow(host) and pid(host) == app.pid:
            gui.PostMessage(host, wc.WM_APP + 0x52, 0, 0)
            require(app.wait(6) == 0, "原生测试宿主失败")
    require(not psutil.wait_procs(children, timeout=4)[1], "测试子进程残留")


def worker(args):
    name = args.worker
    require(USER.SetProcessDpiAwarenessContext(ct.c_void_p(-4)), "无法启用物理坐标")
    handles = []
    thread = threading.Thread(target=canvas, args=(handles,), daemon=True)
    thread.start()
    try:
        wait(lambda: len(handles) == 6, "创建合成窗口")
        exercise(args.package, name, handles, args.active)
    finally:
        if thread.is_alive():
            gui.PostThreadMessage(thread.native_id, wc.WM_QUIT, 0, 0)
            thread.join(3)
        require(not thread.is_alive(), "合成窗口线程未退出")


class GuiInfo(ct.Structure):
    _fields_ = [
        ("size", wt.DWORD),
        ("flags", wt.DWORD),
        ("active", wt.HWND),
        ("focus", wt.HWND),
        ("capture", wt.HWND),
        ("menu", wt.HWND),
        ("moving", wt.HWND),
        ("caret", wt.HWND),
        ("rect", wt.RECT),
    ]


def drag_cases(name, app, package, handles, before, display, overlay, toast):
    source = handles[0]
    initial = gui.GetWindowRect(source)
    visible = gui.IsWindowVisible
    area = display["work_area"]
    x, y, width, height = (area[k] for k in ("x", "y", "width", "height"))
    half = (width - GAP) // 2
    scale = display["scale_factor"]
    middle = y + height // 2
    tag = int(os.environ["PANESET_QA_MOUSE_TAG"])
    down, up = (
        (wc.MOUSEEVENTF_RIGHTDOWN, wc.MOUSEEVENTF_RIGHTUP)
        if api.GetSystemMetrics(wc.SM_SWAPBUTTON)
        else (wc.MOUSEEVENTF_LEFTDOWN, wc.MOUSEEVENTF_LEFTUP)
    )
    left, top, vw, vh = (
        api.GetSystemMetrics(k)
        for k in (
            wc.SM_XVIRTUALSCREEN,
            wc.SM_YVIRTUALSCREEN,
            wc.SM_CXVIRTUALSCREEN,
            wc.SM_CYVIRTUALSCREEN,
        )
    )
    held = alt = False

    def guard():
        require(current_desktop() == name == input_desktop(), "测试桌面已失活")
        require(
            app.poll() is None
            and gui.GetForegroundWindow() == source
            and pid(source) == os.getpid(),
            "源窗口失焦",
        )
        info = GuiInfo(ct.sizeof(GuiInfo))
        require(USER.GetGUIThreadInfo(0, ct.byref(info)), "读取前台线程失败")
        require(
            info.active == source
            and info.focus in (None, source)
            and info.capture in (None, source)
            and info.moving in (None, source)
            and not info.menu,
            "输入目标改变",
        )
        return info

    def modifier(pressed):
        nonlocal alt
        guard()
        api.keybd_event(
            wc.VK_MENU,
            api.MapVirtualKey(wc.VK_MENU, 0),
            0 if pressed else wc.KEYEVENTF_KEYUP,
            0,
        )
        alt = pressed
        time.sleep(0.034)

    def button(pressed, marker=0):
        nonlocal held
        info = guard()
        require(
            source in (info.capture, info.moving)
            or gui.WindowFromPoint(api.GetCursorPos()) == source,
            "鼠标离开源窗口",
        )
        api.mouse_event(down if pressed else up, 0, 0, 0, marker)
        held = pressed

    def move(px, py):
        require(left <= px < left + vw and top <= py < top + vh, "移动坐标越界")
        info = guard()
        require(
            source in (info.capture, info.moving)
            or gui.WindowFromPoint((px, py)) in handles,
            "移动目标不属于合成窗口",
        )
        api.mouse_event(
            wc.MOUSEEVENTF_MOVE | wc.MOUSEEVENTF_ABSOLUTE | wc.MOUSEEVENTF_VIRTUALDESK,
            round((px - left + 0.5) * 65536 / vw),
            round((py - top + 0.5) * 65536 / vh),
            0,
            0,
        )
        time.sleep(0.088)

    def drag(target, delay, cancel=False, tagged=True):
        verify_processes(app, package)
        require(
            input_desktop() == name and pid(source) == os.getpid(), "桌面或源窗口已改变"
        )
        require(gui.GetForegroundWindow() in (None, 0, *handles), "前台不属于合成窗口")
        require_idle()
        if gui.GetForegroundWindow() != source:
            try:
                gui.SetForegroundWindow(source)
            except gui.error:
                if gui.GetForegroundWindow() != source:
                    raise
            wait(lambda: gui.GetForegroundWindow() == source, "合成窗口未获得焦点")
        sx, sy, _, _ = gui.GetWindowRect(source)
        ox, oy = sx + round(122 * scale), sy + round(18 * scale)
        guard()
        require(gui.WindowFromPoint((ox, oy)) == source, "标题栏被遮挡")
        require(
            gui.SendMessage(source, wc.WM_NCHITTEST, 0, (oy << 16) | (ox & 0xFFFF))
            == wc.HTCAPTION,
            "未命中标题栏",
        )
        guard()
        api.SetCursorPos((ox, oy))
        time.sleep(0.08)
        modifier(True)
        button(True)
        time.sleep(0.09)
        for dx, dy in ((10, 3), (24, 8), (88, 48), (120, 91)):
            move(ox + dx, oy + dy)
        wait(lambda: visible(overlay), "未显示分区")
        move(*target)
        time.sleep(0.145)
        require(visible(overlay) and not visible(toast), "投放预览异常")
        if cancel:
            modifier(False)
            wait(lambda: not visible(overlay), "松开辅助键未取消")
            button(False)
        else:
            button(False, tag if tagged else 0)
            if delay:
                time.sleep(delay)
            modifier(False)
        wait(lambda: not visible(overlay), "投放浮层未关闭")
        time.sleep(0.24)
        require(
            all(bounds(h) == before[h] for h in handles[1:]), "其他合成窗口发生移动"
        )

    def finish():
        if visible(toast):
            require(
                pid(toast) == app.pid and input_desktop() == name, "提示窗口归属异常"
            )
            gui.PostMessage(toast, wc.WM_CLOSE, 0, 0)
            wait(lambda: not visible(toast), "提示未关闭")
        wait(
            lambda: all(bounds(h) == before[h] for h in handles), "窗口未恢复拖动前位置"
        )
        require(not request("list-snapshots"), "撤销记录未清空")

    try:
        for n, delay in enumerate((115, 0, 9, 23, 23, 9, 0, 115)):
            right = n % 2
            want = (
                x + half + GAP if right else x,
                y,
                x + width if right else x + half,
                y + height,
            )
            drag((x + width * (3 if right else 1) // 4, middle), delay / 1000)
            got = bounds(source)
            require(got == want, f"第 {n + 1} 次投放预期 {want}，实际 {got}")
            history = request("list-snapshots")
            require(
                visible(toast)
                and len(history) == 1
                and history[0]["window_count"] == 1
                and history[0]["kind"] == "single-drop",
                "投放提示或快照异常",
            )
            guard()
            result = request("undo", steps=1)["outcomes"]
            require(
                len(result) == 1
                and result[0]["window_id"] == source
                and result[0]["success"],
                "撤销失败",
            )
            finish()

        for case, point in (
            ("提示条", (x + width // 2, y + round(92 * scale))),
            ("间隙", (x + half + GAP // 2, middle)),
            ("松开辅助键", (x + width // 3, middle)),
            ("无标记释放", (x + width // 3, middle)),
        ):
            drag(point, 0.205, cancel=case == "松开辅助键", tagged=case != "无标记释放")
            require(
                not request("list-snapshots")
                and bool(visible(toast)) == (case != "松开辅助键"),
                f"{case} 的取消结果异常",
            )
            guard()
            sx, sy, r, b = initial
            gui.SetWindowPos(source, 0, sx, sy, r - sx, b - sy, MOVE)
            finish()
    finally:
        try:
            if held:
                button(False)
        finally:
            if alt:
                modifier(False)


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument(
        "package", type=Path, help="包含 " + "、".join(BINARIES) + " 的目录"
    )
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument(
        "--prepare", action="store_true", help="仅核验后台准备条件（默认）"
    )
    mode.add_argument(
        "--active", action="store_true", help="临时切换到专用桌面并执行输入测试"
    )
    parser.add_argument("--worker", help=argparse.SUPPRESS)
    args = parser.parse_args()
    args.package = args.package.resolve(strict=True)
    if not args.worker:
        run(args.package, args.active)
        return
    require(
        args.worker == os.environ.get("PANESET_QA_DESKTOP") == current_desktop()
        and args.worker.startswith("PaneSetVerify")
        and input_desktop() != args.worker,
        "拒绝在非隔离环境运行",
    )
    with open("worker.log", "x", encoding="utf-8") as log:
        sys.stdout = sys.stderr = log
        try:
            worker(args)
        except Exception:
            traceback.print_exc()
            raise SystemExit(1) from None


if __name__ == "__main__":
    main()
