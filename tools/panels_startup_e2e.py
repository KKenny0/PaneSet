from contextlib import contextmanager, ExitStack
import ctypes
import os
from pathlib import Path
import subprocess
import sys
import threading

import psutil
import win32api
import win32con as wc
import win32event
import win32gui as gui
import win32job
import win32process

from keyboard_e2e import expect_focus
from paper_preview_e2e import KERNEL, USER, desktop_name, locate, main, wait, windows
from stage_e2e import close_window, create_windows, request

HOST = "PaneSetPanelsPreviewHost"
HUD = "PaneSetOverviewHudWindow"
APP = "paneset-app.exe"
DAEMON = "panesetd.exe"
WATCHDOG = "paneset-watchdog.exe"
EMBEDDED = {APP, DAEMON, WATCHDOG}
PRIMARY = wc.MOD_CONTROL | wc.MOD_SHIFT
ALTERNATE = PRIMARY | wc.MOD_ALT
SELECT_SCREEN = 5
UOI_IO = 6
MOD_NOREPEAT = 0x4000


def check_desktop():
    desktop = USER.GetThreadDesktop(KERNEL.GetCurrentThreadId())
    active = ctypes.c_int()
    length = ctypes.c_ulong()
    if not USER.GetUserObjectInformationW(
        ctypes.c_void_p(desktop),
        UOI_IO,
        ctypes.byref(active),
        ctypes.sizeof(active),
        ctypes.byref(length),
    ):
        raise ctypes.WinError(ctypes.get_last_error())
    if active.value or not desktop_name().startswith("PaneSetDesign"):
        raise RuntimeError("只允许在非活动测试桌面运行。")


@contextmanager
def launch(exe, env):
    check_desktop()
    with ExitStack() as cleanup:
        job = win32job.CreateJobObject(None, "")
        cleanup.callback(job.Close)
        kind = win32job.JobObjectExtendedLimitInformation
        limits = win32job.QueryInformationJobObject(job, kind)
        limits["BasicLimitInformation"]["LimitFlags"] |= (
            win32job.JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        )
        win32job.SetInformationJobObject(job, kind, limits)
        startup = win32process.STARTUPINFO()
        startup.lpDesktop = desktop_name()
        process, thread, pid, _ = win32process.CreateProcess(
            str(exe),
            subprocess.list2cmdline([str(exe), "--show"]),
            None,
            None,
            False,
            wc.CREATE_NO_WINDOW | wc.CREATE_SUSPENDED,
            env,
            str(exe.parent),
            startup,
        )
        cleanup.callback(process.Close)
        cleanup.callback(thread.Close)
        try:
            win32job.AssignProcessToJobObject(job, process)
            win32process.ResumeThread(thread)
        except Exception:
            win32process.TerminateProcess(process, 1)
            raise
        try:
            yield job, process, pid
        finally:
            if counts(job)[1]:
                win32job.TerminateJobObject(job, 1)
                wait(lambda: counts(job)[1] == 0)


def counts(job):
    info = win32job.QueryInformationJobObject(
        job, win32job.JobObjectBasicAccountingInformation
    )
    return info["TotalProcesses"], info["ActiveProcesses"]


def expect_exit(handle, code):
    if win32event.WaitForSingleObject(handle, 12000) != wc.WAIT_OBJECT_0:
        raise TimeoutError("等待自测进程退出超时")
    actual = win32process.GetExitCodeProcess(handle)
    assert actual == code, (actual, code)


@contextmanager
def reserve(modifiers):
    key_id = 0x5000 + modifiers
    held = USER.RegisterHotKey(None, key_id, modifiers | MOD_NOREPEAT, ord("2"))
    if not held:
        error = ctypes.get_last_error()
        if error not in (5, 1409):
            raise ctypes.WinError(error)
        print(f"系统拒绝注册修饰键 {modifiers} + 2，错误码 {error}，跳过备用键检查")
    try:
        yield bool(held)
    finally:
        if held and not USER.UnregisterHotKey(None, key_id):
            raise ctypes.WinError(ctypes.get_last_error())


def owner(hwnd):
    return win32process.GetWindowThreadProcessId(hwnd)[1]


def send(hwnd, pid, message, wparam=0, lparam=0):
    assert owner(hwnd) == pid
    gui.SendMessageTimeout(hwnd, message, wparam, lparam, wc.SMTO_ABORTIFHUNG, 5000)


def hide_hud(hud, pid):
    wait(lambda: gui.IsWindowVisible(hud))
    assert owner(hud) == pid
    expect_focus(hud)
    send(hud, pid, wc.WM_KEYDOWN, wc.VK_ESCAPE, 1)
    wait(lambda: not gui.IsWindowVisible(hud))


def check_keys(host, hud, pid):
    for modifiers in (PRIMARY, ALTERNATE):
        send(host, pid, wc.WM_HOTKEY, SELECT_SCREEN, modifiers | (ord("2") << 16))
        if modifiers == PRIMARY:
            assert not gui.IsWindowVisible(hud), "原组合键仍触发了本屏选窗"
        else:
            hide_hud(hud, pid)
    print("保留 Ctrl+Shift+2 占用，Ctrl+Alt+Shift+2 唤起本屏选窗并获焦")


def check_files(folder, version):
    assert {p.name for p in version.glob("*.exe")} == EMBEDDED
    for name in EMBEDDED:
        path = version / name
        assert (
            path.stat().st_size
            and path.read_bytes() == (folder / "bin" / name).read_bytes()
        ), name


def check_profile(temp):
    assert not (temp / "PaneSet").exists()
    assert not (temp / "PaneSet-Paper-Preview").exists()
    settings = list(temp.rglob("*settings*.json*"))
    assert not settings, settings


def check_runtime(app, version, pipe, samples):
    children = app.children(recursive=True)
    programs = {p.name().lower(): p for p in [app, *children]}
    assert len(children) == 2 and set(programs) == EMBEDDED, programs
    for name, proc in programs.items():
        assert Path(proc.exe()).samefile(version / name), proc
    assert "--show" in app.cmdline()
    args = programs[DAEMON].cmdline()
    assert args[args.index("--socket") + 1] == pipe and "--enable-stage" not in args
    state = version.parent.parent / "v2"
    assert Path(args[args.index("--state-dir") + 1]) == state
    watchdog = programs[WATCHDOG].cmdline()
    assert int(watchdog[watchdog.index("--pid") + 1]) == programs[DAEMON].pid
    assert Path(watchdog[watchdog.index("--state") + 1]) == state / "watchdog.json"
    overview = request(pipe, "overview")
    assert {item["identity"]["id"] for item in overview["windows"]} == set(samples)
    assert not overview["snapshots"]
    return programs


def start_and_reopen(exe, env, temp, samples, check_alternate):
    pipe = env["PANESET_IPC_SOCKET"]
    root = temp / "PaneSet-Panels-Preview" / "bin"
    assert not root.exists() and not gui.FindWindow(HOST, None)
    with launch(exe, env) as (job, launcher, _):
        expect_exit(launcher, 0)
        (version,) = root.iterdir()
        assert version.is_dir() and version.resolve().is_relative_to(temp.resolve())
        check_files(exe.parent, version)
        host = wait(lambda: gui.FindWindow(HOST, None))
        pid = owner(host)
        handle = win32api.OpenProcess(
            wc.PROCESS_QUERY_INFORMATION | wc.SYNCHRONIZE, False, pid
        )
        try:
            assert win32job.IsProcessInJob(handle, job)
            app = psutil.Process(pid)
            hud = locate(pid, HUD)
            hide_hud(hud, pid)
            assert counts(job) == (4, 3), counts(job)
            programs = check_runtime(app, version, pipe, samples)
            check_profile(temp)
            if check_alternate:
                check_keys(host, hud, pid)
            with launch(exe, env) as (again, second, _):
                expect_exit(second, 0)
                wait(lambda: counts(again)[1] == 0)
                assert counts(again) == (2, 0), counts(again)
            assert windows(pid, HOST) == [host] and windows(pid, HUD) == [hud]
            hide_hud(hud, pid)
            assert counts(job) == (4, 3) and all(
                p.is_running() for p in programs.values()
            )
            assert check_runtime(app, version, pipe, samples) == programs
            check_profile(temp)
            assert owner(host) == pid
            gui.PostMessage(host, wc.WM_APP + 0x52, 0, 0)
            expect_exit(handle, 0)
            wait(lambda: counts(job)[1] == 0)
            assert counts(job) == (4, 0), counts(job)
        finally:
            handle.Close()
    check_files(exe.parent, version)
    check_profile(temp)
    print("单文件解压字节、六窗总览获焦、重复唤醒原实例、三进程退出和配置隔离通过")
    return version


def dialog_text(dialog, pid):
    labels = []

    def read(child, _):
        if owner(child) == pid and gui.GetClassName(child) == "Static":
            text = ctypes.create_unicode_buffer(4096)
            result = ctypes.c_size_t()
            if USER.SendMessageTimeoutW(
                ctypes.c_void_p(child),
                wc.WM_GETTEXT,
                len(text),
                text,
                wc.SMTO_ABORTIFHUNG,
                2000,
                ctypes.byref(result),
            ):
                labels.append(text.value)
        return True

    gui.EnumChildWindows(dialog, read, None)
    return "\n".join(labels)


def check_tamper(exe, env, version, temp):
    daemon = version / DAEMON
    assert (
        daemon.resolve().is_relative_to(temp.resolve()) and daemon.stat().st_nlink == 1
    )
    original = daemon.read_bytes()
    assert original.startswith(b"MZ")
    damaged = b"\0" + original[1:]
    daemon.write_bytes(damaged)
    with launch(exe, env) as (job, launcher, pid):

        def error_dialog():
            if win32event.WaitForSingleObject(launcher, 0) == wc.WAIT_OBJECT_0:
                raise AssertionError(
                    ("未显示校验错误框", win32process.GetExitCodeProcess(launcher))
                )
            assert counts(job) == (1, 1), "校验失败时启动了子进程"
            return next(
                (
                    h
                    for h in windows(pid, "#32770")
                    if gui.IsWindowVisible(h)
                    and gui.GetWindowText(h) == "PaneSet · 预览版"
                ),
                None,
            )

        dialog = wait(error_dialog)
        text = dialog_text(dialog, pid)
        assert owner(dialog) == pid
        gui.PostMessage(dialog, wc.WM_CLOSE, 0, 0)
        expect_exit(launcher, 1)
        assert "文件校验失败" in text and version.name in text, text
        wait(lambda: counts(job)[1] == 0)
        assert counts(job) == (1, 0), counts(job)
    assert daemon.read_bytes() == damaged
    assert (exe.parent / "bin" / DAEMON).read_bytes() == original
    check_profile(temp)
    print("等长篡改后显示预览版错误框，启动器返回 1，未创建子进程")


def check_previous_settings(exe, env, temp):
    from panels_keyboard import click, reveal, saved, settings_tab

    root = temp / "migration"
    folder = root / "PaneSet-Panels-Preview"
    folder.mkdir(parents=True)
    old = folder / "settings.json"
    target = folder / "settings-v2.json"
    data = b'{"drag_modifier":"ctrl-shift","gap_px":16}'
    old.write_bytes(data)
    isolated = dict(env, LOCALAPPDATA=str(root), APPDATA=str(root))
    for paper in (True, False):
        with launch(exe, isolated) as (job, launcher, _):
            expect_exit(launcher, 0)
            host = wait(lambda: gui.FindWindow(HOST, None))
            pid = owner(host)
            hide_hud(locate(pid, HUD), pid)
            assert target.exists() != paper
            send(host, pid, wc.WM_APP + 0x54)
            panel = locate(pid, "PaneSetSettingsWindow")
            wait(lambda: gui.IsWindowVisible(panel))
            _, top, right, bottom = settings_tab(panel, 4)
            click(panel, right - 16, reveal(panel, top, bottom, 364))
            wait(target.exists)
            saved(target, paper_white=paper, gap_px=16, drag_modifier="ctrl-shift")
            assert old.read_bytes() == data
            gui.PostMessage(host, wc.WM_APP + 0x52, 0, 0)
            wait(lambda: counts(job)[1] == 0)
    assert old.read_bytes() == data
    print("继承上版设置，纸白开关重启后保持，旧配置字节不变")


def check(folder, temp):
    check_desktop()
    exe = folder / "PaneSet-Preview.exe"
    assert exe.is_file() and all(
        (folder / "bin" / name).is_file() for name in EMBEDDED | {"paneset.exe"}
    )
    name = desktop_name() + "Startup"
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith("PANESET_")}
    env.update(
        LOCALAPPDATA=str(temp),
        APPDATA=str(temp),
        TEMP=str(temp),
        TMP=str(temp),
        PANESET_SINGLE_INSTANCE_MUTEX="Local\\" + name,
        PANESET_IPC_SOCKET="\\\\.\\pipe\\" + name,
        PANESET_ENABLE_STAGE="0",
    )
    samples = []
    thread = threading.Thread(target=create_windows, args=(samples,), daemon=True)
    thread.start()
    try:
        wait(lambda: len(samples) == 6)
        assert all(owner(h) == os.getpid() and gui.IsWindowVisible(h) for h in samples)
        with reserve(PRIMARY) as held:
            with reserve(ALTERNATE) as available:
                check_alternate = held and available
            version = start_and_reopen(exe, env, temp, samples, check_alternate)
        check_tamper(exe, env, version, temp)
        check_previous_settings(exe, env, temp)
    finally:
        for hwnd in reversed(samples):
            if gui.IsWindow(hwnd) and owner(hwnd) == os.getpid():
                close_window(hwnd)
        if thread.is_alive():
            assert USER.PostThreadMessageW(thread.native_id, wc.WM_QUIT, 0, 0)
            thread.join(timeout=8)
            assert not thread.is_alive()


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("需要启用 Python 断言。")
    sys.exit(main(__file__, check))
