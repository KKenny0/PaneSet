import argparse
import ctypes
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import traceback
import uuid
import winreg

import psutil
import win32con as wc
import win32event
import win32gui as gui
import win32job
import win32process

USER = ctypes.WinDLL("user32", use_last_error=True)
USER.CreateDesktopW.restype = ctypes.c_void_p
USER.CloseDesktop.argtypes = [ctypes.c_void_p]
USER.GetThreadDesktop.restype = ctypes.c_void_p
KERNEL = ctypes.WinDLL("kernel32", use_last_error=True)


def run_worker(args, startup_info):
    job = win32job.CreateJobObject(None, "")
    try:
        info = win32job.QueryInformationJobObject(
            job, win32job.JobObjectExtendedLimitInformation
        )
        info["BasicLimitInformation"]["LimitFlags"] |= (
            win32job.JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        )
        win32job.SetInformationJobObject(
            job, win32job.JobObjectExtendedLimitInformation, info
        )
        # 测试脚本启动客户端前就要纳入作业，防止异常退出留下守护进程。
        child, thread, _, _ = win32process.CreateProcess(
            None,
            subprocess.list2cmdline(args),
            None,
            None,
            False,
            wc.CREATE_NO_WINDOW | wc.CREATE_SUSPENDED,
            None,
            None,
            startup_info,
        )
        try:
            win32job.AssignProcessToJobObject(job, child)
            win32process.ResumeThread(thread)
        except Exception:
            win32process.TerminateProcess(child, 1)
            raise
        win32event.WaitForSingleObject(child, win32event.INFINITE)
        return win32process.GetExitCodeProcess(child)
    finally:
        job.Close()


def isolated(package, script):
    desktop = "PaneSetDesign" + uuid.uuid4().hex
    h = USER.CreateDesktopW(desktop, None, None, 0, 0x1FF, None)
    if not h:
        raise ctypes.WinError(ctypes.get_last_error())
    try:
        with tempfile.TemporaryDirectory(prefix="paneset-preview-") as temp:
            log = Path(temp) / "result.log"
            si = win32process.STARTUPINFO()
            si.lpDesktop = desktop
            args = [
                sys.executable,
                "-B",
                script,
                str(package),
                "--desktop",
                desktop,
                "--log",
                str(log),
            ]
            result = run_worker(args, si)
            if log.exists():
                print(log.read_text(encoding="utf8"))
            return result
    finally:
        USER.CloseDesktop(h)


def desktop_name():
    h = USER.GetThreadDesktop(KERNEL.GetCurrentThreadId())
    text = ctypes.create_unicode_buffer(256)
    length = ctypes.c_uint32()
    if not USER.GetUserObjectInformationW(
        ctypes.c_void_p(h), 2, text, ctypes.sizeof(text), ctypes.byref(length)
    ):
        raise ctypes.WinError(ctypes.get_last_error())
    return text.value


def wait(check):
    until = time.monotonic() + 8
    while time.monotonic() < until:
        result = check()
        if result:
            return result
        time.sleep(0.03)
    raise TimeoutError(check)


def windows(pid, cls):
    found = []

    def check(h, _):
        if (
            gui.GetClassName(h).lower() == cls.lower()
            and win32process.GetWindowThreadProcessId(h)[1] == pid
        ):
            found.append(h)
        return True

    try:
        gui.EnumWindows(check, None)
    except gui.error as ex:
        if ex.winerror not in (0, 122, 1400):
            raise
    return found


def locate(pid, cls):
    return wait(lambda: windows(pid, cls))[0]


def startup():
    try:
        with winreg.OpenKey(
            winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Run"
        ) as h:
            return winreg.QueryValueEx(h, "PaneSet")
    except FileNotFoundError:
        return None


def hit(h, x, y):
    scale = USER.GetDpiForWindow(h) / 96
    pos = round(x * scale) | (round(y * scale) << 16)
    gui.SendMessageTimeout(h, wc.WM_LBUTTONDOWN, 0, pos, 2, 2000)
    gui.SendMessageTimeout(h, wc.WM_LBUTTONUP, 0, pos, 2, 2000)
    time.sleep(0.24)


def close(p):
    if p.poll() is not None:
        return
    for host in windows(p.pid, "PaneSetAppHostWindow"):
        try:
            gui.PostMessage(host, wc.WM_APP + 0x52, 0, 0)
            p.wait(5)
            return
        except (gui.error, subprocess.TimeoutExpired):
            break
    if p.poll() is None:
        p.terminate()
        p.wait(5)


def demo(folder, temp, env):
    before = startup()
    exe = folder / "PaneSet-Paper-Demo.exe"
    with subprocess.Popen([str(exe)], env=env) as p:
        try:
            hud = locate(p.pid, "PaneSetOverviewHudWindow")
            wait(lambda: gui.IsWindowVisible(hud))
            samples = windows(p.pid, "Static")
            assert len(samples) == 6 and all(
                gui.SendMessage(x, 0x173, 0, 0) for x in samples
            )
            assert not psutil.Process(p.pid).children()
            gui.PostMessage(hud, wc.WM_KEYDOWN, wc.VK_RETURN, 0)
            time.sleep(0.4)
            assert gui.IsWindowVisible(hud)
            gui.PostMessage(hud, wc.WM_CLOSE, 0, 0)
            assert p.wait(5) == 0
        finally:
            close(p)
    with subprocess.Popen([str(exe), "--dark", "--settings"], env=env) as p:
        try:
            panel = locate(p.pid, "PaneSetSettingsWindow")
            wait(lambda: gui.IsWindowVisible(panel))
            hit(panel, 535, 197)
            gui.PostMessage(panel, wc.WM_CLOSE, 0, 0)
            hud = locate(p.pid, "PaneSetOverviewHudWindow")
            wait(lambda: gui.IsWindowVisible(hud))
            gui.PostMessage(hud, wc.WM_CLOSE, 0, 0)
            assert p.wait(5) == 0
        finally:
            close(p)
    assert not list(temp.glob("PaneSet*")) and before == startup()
    print("示例版的六张缩略图、排布预览、主题和退出通过，未启动服务或写入设置。")


def test(folder, temp):
    USER.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    pipe = r"\\.\pipe\paneset-paper-preview-v1"
    if KERNEL.WaitNamedPipeW(pipe, 10) or ctypes.get_last_error() != 2:
        raise RuntimeError("完整预览版的管道正被占用。")
    env = {k: v for k, v in os.environ.items() if not k.startswith("PANESET_")}
    env["LOCALAPPDATA"] = str(temp)
    env["PANESET_SINGLE_INSTANCE_MUTEX"] = "Local\\" + desktop_name()
    demo(folder, temp, env)
    profile = temp / "PaneSet-Paper-Preview"
    default = temp / "PaneSet"
    default.mkdir()
    sentinel = default / "settings.json"
    sentinel.write_text('{"theme":"dark","transparency":35}', encoding="utf8")
    before = sentinel.read_bytes()
    prev = startup()
    cmd = [str(folder / "bin" / "paneset-app.exe")]
    with subprocess.Popen(cmd, env=env) as app:
        try:
            host = wait(lambda: locate(app.pid, "PaneSetAppHostWindow"))
            parent = psutil.Process(app.pid)
            wait(lambda: len(parent.children(recursive=True)) >= 2)
            children = parent.children(recursive=True)
            assert {p.name().lower() for p in children} == {
                "panesetd.exe",
                "paneset-watchdog.exe",
            }
            daemon = next(p for p in children if p.name().lower() == "panesetd.exe")
            args = daemon.cmdline()
            assert args[args.index("--socket") + 1] == pipe
            assert Path(args[args.index("--state-dir") + 1]) == profile / "v2"
            assert "--enable-stage" not in args
            assert (profile / "v2").is_dir()
            print("预览版管道、恢复目录、看门狗和演示默认关闭检查通过。", flush=True)
            hud = wait(lambda: locate(app.pid, "PaneSetOverviewHudWindow"))
            assert not gui.IsWindowVisible(hud)
            with subprocess.Popen(cmd, env=env) as alt:
                try:
                    modal = wait(lambda: locate(alt.pid, "#32770"))
                    assert "预览" in gui.GetWindowText(modal)
                    gui.PostMessage(modal, wc.WM_CLOSE, 0, 0)
                    assert alt.wait(5) == 0
                    assert not gui.IsWindowVisible(hud)
                    assert app.poll() is None
                finally:
                    close(alt)
            print("重复启动保留原实例，窗口可见性未改变。", flush=True)
            gui.PostMessage(host, wc.WM_APP + 0x54, 0, 0)
            settings = wait(lambda: locate(app.pid, "PaneSetSettingsWindow"))
            wait(lambda: gui.IsWindowVisible(settings))
            time.sleep(0.30)
            hit(settings, 90, 98)
            hit(settings, 808, 175)
            assert prev == startup()
            hit(settings, 94, 280)
            cfg = profile / "settings.json"
            for x, mode in [(746, "dark"), (535, "light"), (326, "system")]:
                hit(settings, x, 197)
                wait(
                    lambda: (
                        cfg.exists()
                        and json.loads(cfg.read_text(encoding="utf8")).get("theme")
                        == mode
                    )
                )
            assert prev == startup()
            assert sentinel.read_bytes() == before and list(default.iterdir()) == [
                sentinel
            ]
            print(
                "仅预览目录保存三种主题，C.5 设置文件与登录启动项保持原值。", flush=True
            )
            gui.PostMessage(host, wc.WM_APP + 0x52, 0, 0)
            assert app.wait(6) == 0
            alive = psutil.wait_procs(children, timeout=5)[1]
            assert not alive
            print("客户端、守护进程和看门狗均已退出。", flush=True)
        finally:
            close(app)


def main(script, check):
    ap = argparse.ArgumentParser()
    ap.add_argument("folder", type=Path)
    ap.add_argument("--desktop")
    ap.add_argument("--log", type=Path)
    args = ap.parse_args()
    if not args.desktop:
        return isolated(args.folder.resolve(), script)
    if not args.desktop.startswith("PaneSetDesign") or args.desktop != desktop_name():
        raise RuntimeError("只允许在独立测试桌面运行。")
    with args.log.open("w", encoding="utf8") as log:
        sys.stdout = log
        try:
            with tempfile.TemporaryDirectory(prefix="paneset-config-") as temp:
                check(args.folder, Path(temp))
        except Exception:
            traceback.print_exc(file=log)
            return 1
        finally:
            sys.stdout = sys.__stdout__
    return 0


if __name__ == "__main__":
    sys.exit(main(__file__, test))
