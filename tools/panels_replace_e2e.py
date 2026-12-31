import ctypes
import json
import os
import subprocess
import sys
import threading
from contextlib import contextmanager

import win32api
import win32con as wc
import win32gui as gui

from keyboard_e2e import DWM, bounds
from paper_preview_e2e import USER, desktop_name, main, wait
from stage_e2e import close_window, request, send

GAP = 19
MOVE = wc.SWP_NOACTIVATE | wc.SWP_NOZORDER
REJECTED = "live-group-replace-failed"
MARKER = "PaneSet.Review.81c720da"
USER.GetPropW.restype = USER.RemovePropW.restype = ctypes.c_void_p


class WindowPos(ctypes.Structure):
    _fields_ = [
        ("hwnd", ctypes.c_void_p),
        ("after", ctypes.c_void_p),
        ("x", ctypes.c_int),
        ("y", ctypes.c_int),
        ("cx", ctypes.c_int),
        ("cy", ctypes.c_int),
        ("flags", ctypes.c_uint),
    ]


def create_windows(windows):
    cls = gui.WNDCLASS()
    cls.lpszClassName = "PaneSetReplacementWindow"
    fixed_size = set()

    def create(index):
        return gui.CreateWindowEx(
            wc.WS_EX_APPWINDOW,
            cls.lpszClassName,
            f"Replacement test {index}",
            wc.WS_OVERLAPPEDWINDOW | wc.WS_VISIBLE,
            50,
            70,
            460,
            310,
            0,
            0,
            0,
            None,
        )

    def dispatch(hwnd, message, wparam, lparam):
        if message == wc.WM_APP:
            return create(wparam)
        if message == wc.WM_APP + 1:
            if wparam:
                fixed_size.add(hwnd)
            else:
                fixed_size.discard(hwnd)
            return 1
        if message == wc.WM_WINDOWPOSCHANGING and hwnd in fixed_size:
            WindowPos.from_address(lparam).flags |= wc.SWP_NOSIZE
            return 0
        return gui.DefWindowProc(hwnd, message, wparam, lparam)

    cls.lpfnWndProc = dispatch
    gui.RegisterClass(cls)
    for i in range(6):
        windows.append(create(i))
    gui.PumpMessages()


@contextmanager
def lock_size(hwnd):
    assert gui.SendMessage(hwnd, wc.WM_APP + 1, 1, 0)
    try:
        yield
    finally:
        assert gui.SendMessage(hwnd, wc.WM_APP + 1, 0, 0)


def instance(hwnd):
    token = USER.GetPropW(ctypes.c_void_p(hwnd), MARKER)
    assert token, ("缺少窗口实例标记", hwnd)
    return token


@contextmanager
def without_marker(hwnd):
    handle = ctypes.c_void_p(hwnd)
    token = instance(hwnd)
    assert USER.RemovePropW(handle, MARKER) == token
    try:
        yield
        assert not USER.GetPropW(handle, MARKER), ("标记被重新创建", hwnd)
    finally:
        assert USER.SetPropW(handle, MARKER, ctypes.c_void_p(token))


def reject(pipe, command, code, **fields):
    response = send(pipe, command, **fields)
    assert response.get("Err", {}).get("code") == code, (command, fields, response)


def rect(r):
    return r["x"], r["y"], r["x"] + r["width"], r["y"] + r["height"]


def positions(windows):
    return {h: bounds(h) for h in windows}


def expect_windows(label, expected):
    def matches():
        return positions(expected) == expected and all(
            gui.IsWindowVisible(h) and not gui.IsIconic(h) for h in expected
        )

    try:
        wait(matches)
    except TimeoutError as error:
        raise AssertionError(
            (label, "预期", expected, "实际", positions(expected))
        ) from error


def expect_report(report, *handles):
    outcomes = report["outcomes"]
    assert sorted(o["window_id"] for o in outcomes) == sorted(handles), report
    assert all(o["success"] for o in outcomes), report


def exercise(pipe, cli, windows):
    fixed, old, new, other, *_ = windows
    original = positions(windows)
    view = request(pipe, "overview")
    indexed = {w["identity"]["id"]: w for w in view["windows"]}
    assert set(windows) <= indexed.keys(), (windows, indexed)
    assert not view["snapshots"], view["snapshots"]
    display = indexed[fixed]["display_id"]
    area = next(d["work_area"] for d in view["displays"] if d["id"] == display)
    left, top, right, bottom = rect(area)
    print("初始窗口", original, "工作区", area, "间距", GAP, flush=True)

    def verify(label, group, expected, history):
        expect_windows(label, expected)
        actual = request(pipe, "live-group-get")
        assert actual == group, (label, "预期活组", group, "实际活组", actual)
        snapshots = request(pipe, "list-snapshots")
        assert snapshots == history, (label, history, snapshots)
        print(label, "通过", flush=True)

    def create():
        result = cli(
            "live-group",
            "create",
            "--windows",
            f"{fixed},{old}",
            "--display",
            display,
            "--layout",
            "columns",
            "--gap",
            GAP,
        )
        expect_report(result["report"], fixed, old)
        group = result["group"]
        assert group["member_ids"] == [fixed, old] and group["gap"] == GAP, group
        assert group["origin_snapshot_id"] == result["report"]["snapshot_id"], result
        adjusted = cli("live-group", "resize", "--ratio-bps", 6100)
        expect_report(adjusted["report"], fixed, old)
        active = adjusted["group"]
        assert active["id"] == group["id"] and active["gap"] == GAP, active
        assert active["member_ids"] == [fixed, old], active
        first, second = map(rect, active["member_bounds"])
        assert first == (left, top, second[0] - GAP, bottom), active
        assert second == (first[2] + GAP, top, right, bottom), active
        assert first[2] - left > right - second[0], active
        assert first != original[fixed] and second != original[old], original
        placed = original | {fixed: first, old: second}
        history = request(pipe, "list-snapshots")
        assert len(history) == 1 and history[0]["id"] == group["origin_snapshot_id"], (
            history
        )
        verify(f"建立活组 {active['id']} 并调整中缝", active, placed, history)
        return active, placed, history

    def arguments(group_id, target, source):
        return "--group-id", group_id, "--target-id", target, "--window-id", source

    def drag_start():
        current = request(pipe, "overview")
        source = next(w for w in current["windows"] if w["identity"]["id"] == new)
        snapshot = {
            k: source[k] for k in ("bounds", "normal_bounds", "display_id", "maximized")
        }
        assert rect(snapshot["bounds"]) == original[new], snapshot
        gui.SetWindowPos(new, 0, left + 32, top + 28, 380, 260, MOVE)
        DWM.DwmFlush()
        wait(lambda: bounds(new) != original[new])
        print("拖动起点", snapshot, "释放位置", bounds(new), flush=True)
        return snapshot

    def replaced(label, result):
        expected = group | {"member_ids": [fixed, new]}
        assert result == expected, (label, expected, result)
        history = request(pipe, "list-snapshots")
        assert len(history) == 2 and history[1:] == initial_history, history
        assert history[0]["window_count"] == 2 and history[0]["kind"] == "live-group", (
            history
        )
        verify(
            label,
            expected,
            original | {fixed: placed[fixed], new: placed[old]},
            history,
        )
        return history

    def dissolve_current(label):
        dissolved = request(pipe, "live-group-dissolve", restore=True)
        expect_report(dissolved["report"], fixed, new)
        assert dissolved["group"] is None, dissolved
        verify(label, None, original, [])

    group, placed, initial_history = create()
    first_id = group["id"]
    cli("live-group-replace", *arguments(first_id, other, new), error=REJECTED)
    cli("live-group-replace", *arguments(first_id, old, fixed), error=REJECTED)
    verify("拒绝非成员目标和组内换入", group, placed, initial_history)
    result = cli("live-group-replace", *arguments(first_id, old, new))
    history = replaced("CLI 原位换窗", result)
    for handle in (new, old):
        with without_marker(handle):
            reject(pipe, "undo", "undo-failed", steps=1)
            if handle == new:
                reject(
                    pipe,
                    "live-group-dissolve",
                    "live-group-dissolve-failed",
                    restore=True,
                )
                cli(
                    "live-group-replace",
                    *arguments(first_id, new, other),
                    error=REJECTED,
                )
            verify(
                f"丢失实例标记 {handle} 后拒绝恢复及重新绑定",
                result,
                original | {fixed: placed[fixed], new: placed[old]},
                history,
            )
    expect_report(request(pipe, "undo", steps=1), old, new)
    verify("IPC 撤销并恢复原组身份", group, placed, initial_history)
    with without_marker(old):
        reject(pipe, "live-group-dissolve", "live-group-dissolve-failed", restore=True)
        verify("撤销后原成员仍校验换窗时的实例标记", group, placed, initial_history)
    dissolved = cli("live-group", "dissolve")
    expect_report(dissolved["report"], fixed, old)
    assert dissolved["group"] is None, dissolved
    verify("撤销后解散原组", None, original, [])

    group, placed, initial_history = create()
    group_id = group["id"]
    assert first_id != group_id, group
    cli("live-group-replace", *arguments(first_id, old, new), error=REJECTED)
    verify("拒绝已解散的组 ID", group, placed, initial_history)
    snapshot = drag_start()
    result = cli(
        "live-group",
        "replace",
        *arguments(group_id, old, new),
        "--pre-drag",
        json.dumps(snapshot, separators=(",", ":")),
    )
    replaced("CLI 解析拖动起点 JSON 并换窗", result)
    expect_report(cli("undo", "--steps", 1), old, new)
    verify("CLI 撤销恢复拖动起点", group, placed, initial_history)

    guard = {
        "source_instance": instance(new),
        "target_instance": instance(old),
        "target_bounds": group["member_bounds"][1],
    }
    fields = dict(group_id=group_id, target_id=old, window_id=new)
    target = guard["target_bounds"]
    for invalid in (
        {"source_instance": guard["source_instance"] ^ 1},
        {"target_instance": guard["target_instance"] ^ 1},
        {"target_bounds": target | {"x": target["x"] + 1}},
    ):
        reject(pipe, "live-group-replace", REJECTED, **fields, guard=guard | invalid)
        verify(f"拒绝过期预览 {invalid}", group, placed, initial_history)

    with lock_size(new):
        reject(pipe, "live-group-replace", REJECTED, **fields, guard=guard)
    verify("换入窗口限制尺寸时完整回退两窗", group, placed, initial_history)

    response = send(
        pipe, "live-group-replace", **fields, guard=guard, pre_drag=drag_start()
    )
    assert response.get("Ok", {}).get("type") == "live-group", response
    replaced("IPC 直接提交带拖动快照的换窗请求", response["Ok"]["data"])
    dissolve_current("换窗后直接解散，恢复主窗及新窗拖动起点")

    group, placed, initial_history = create()
    snapshot = drag_start()
    with lock_size(new):
        reject(
            pipe,
            "live-group-replace",
            REJECTED,
            group_id=group["id"],
            target_id=old,
            window_id=new,
            pre_drag=snapshot,
        )
        assert request(pipe, "live-group-get") is None
        history = request(pipe, "list-snapshots")
        assert (
            len(history) == 2
            and history[1:] == initial_history
            and history[0]["window_count"] == 1
        ), history
        expect_windows(
            "仅换入窗口回退失败", {h: r for h, r in placed.items() if h != new}
        )
        assert bounds(new) != original[new]
        retry = request(pipe, "undo", steps=2)
        assert [o["window_id"] for o in retry["outcomes"]] == [new] and not retry[
            "outcomes"
        ][0]["success"], retry
        assert request(pipe, "list-snapshots") == history
    expect_report(request(pipe, "undo", steps=1), new)
    verify("部分回退后仅重试失败窗，恢复拖动起点", None, placed, initial_history)
    with without_marker(old):
        reject(pipe, "undo", "undo-failed", steps=1)
        verify("回退重试仍保留原成员实例", None, placed, initial_history)
    expect_report(request(pipe, "undo", steps=1), fixed, old)
    verify("回退重试保留建组前原位", None, original, [])

    group, placed, initial_history = create()
    result = cli("live-group-replace", *arguments(group["id"], old, new))
    replaced("限制解散尺寸前换窗", result)
    with lock_size(new):
        failed = request(pipe, "live-group-dissolve", restore=True)
        assert failed["group"] is None, failed
        assert {o["window_id"]: o["success"] for o in failed["report"]["outcomes"]} == {
            fixed: True,
            new: False,
        }, failed
        assert bounds(fixed) == original[fixed] and bounds(new) != original[new]
    history = request(pipe, "list-snapshots")
    assert len(history) == 1 and history[0]["window_count"] == 1, history
    with without_marker(new):
        reject(pipe, "undo", "undo-failed", steps=1)
        assert request(pipe, "list-snapshots") == history
    expect_report(request(pipe, "undo", steps=1), new)
    verify("解散按实际位置保留失败项，恢复原位后清空记录", None, original, [])

    group, placed, initial_history = create()
    group_id = group["id"]
    result = cli("live-group-replace", *arguments(group_id, old, new))
    history = replaced("同名重建前换窗", result)
    title = gui.GetWindowText(old)
    close_window(old)
    windows.remove(old)
    twin = gui.SendMessage(fixed, wc.WM_APP, 1, 0)
    assert twin and gui.IsWindow(twin), twin
    windows.append(twin)
    wait(lambda: gui.IsWindowVisible(twin))
    DWM.DwmFlush()
    assert twin != old and gui.GetWindowText(twin) == title, (old, twin, title)
    live = {w["identity"]["id"]: w for w in request(pipe, "overview")["windows"]}
    assert old not in live and live[twin]["title"] == title, (old, twin, live)
    original.pop(old)
    original[twin] = bounds(twin)
    current = original | {fixed: placed[fixed], new: placed[old]}
    cli("live-group-replace", *arguments(group_id, new, old), error=REJECTED)
    cli("undo", error="undo-failed")
    verify(
        "拒绝已关闭的句柄，撤销不触碰同名重建窗口",
        group | {"member_ids": [fixed, new]},
        current,
        history,
    )
    dissolve_current("撤销被拒绝后仍能解散，保留同名新窗原位")


def check(folder, temp):
    for name in ("paneset.exe", "panesetd.exe"):
        if not (folder / name).is_file():
            raise FileNotFoundError(folder / name)
    USER.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    pipe = "\\\\.\\pipe\\" + desktop_name()
    env = {k: v for k, v in os.environ.items() if not k.startswith("PANESET_")}
    env.update(
        LOCALAPPDATA=str(temp), PANESET_STATE_DIR=str(temp), PANESET_IPC_SOCKET=pipe
    )

    def cli(*args, error=None):
        result = subprocess.run(
            [folder / "paneset.exe", "--socket", pipe, "--json", *map(str, args)],
            env=env,
            capture_output=True,
            timeout=12,
            creationflags=subprocess.CREATE_NO_WINDOW,
        )
        try:
            payload = json.loads(result.stdout)["payload"]
        except (ValueError, KeyError) as exc:
            raise AssertionError(
                (args, result.returncode, result.stdout, result.stderr)
            ) from exc
        if error:
            assert (
                result.returncode == 1 and payload.get("Err", {}).get("code") == error
            ), (args, payload)
            return None
        assert result.returncode == 0 and "Ok" in payload, (args, payload)
        return payload["Ok"].get("data")

    @contextmanager
    def service(count):
        with subprocess.Popen(
            [
                folder / "panesetd.exe",
                "--socket",
                pipe,
                "--state-dir",
                temp,
                "--no-watchdog",
            ],
            env=env,
            creationflags=subprocess.CREATE_NO_WINDOW,
        ) as daemon:
            try:

                def ready():
                    if daemon.poll() is not None:
                        return True
                    path = temp / "watchdog.json"
                    return (
                        path.exists()
                        and json.loads(path.read_bytes())["daemon_pid"] == daemon.pid
                    )

                wait(ready)
                assert daemon.poll() is None, ("服务提前退出", daemon.returncode)
                status = cli("status")
                assert (
                    status["pid"] == daemon.pid and status["snapshot_count"] == count
                ), status
                print("独立桌面", desktop_name(), "服务 PID", daemon.pid, flush=True)
                yield
                cli("shutdown")
                assert daemon.wait(timeout=8) == 0, daemon.returncode
            finally:
                if daemon.poll() is None:
                    daemon.terminate()
                    daemon.wait(timeout=8)

    windows = []
    thread = threading.Thread(target=create_windows, args=(windows,), daemon=True)
    thread.start()
    try:
        wait(lambda: len(windows) == 6)
        primary = next(
            m
            for h, *_ in win32api.EnumDisplayMonitors()
            if (m := win32api.GetMonitorInfo(h))["Flags"] & 1
        )
        left, top, right, bottom = primary["Work"]
        for i, hwnd in enumerate(windows):
            gui.SetWindowPos(
                hwnd,
                0,
                left + (right - left) * (i + 1) // 16,
                top + (bottom - top) * (i + 1) // 16,
                460,
                310,
                MOVE,
            )
        DWM.DwmFlush()
        with service(0):
            exercise(pipe, cli, windows)
            fixed, old, new = windows[:3]
            before = positions(windows)
            result = cli(
                "live-group",
                "create",
                "--windows",
                f"{fixed},{old}",
                "--layout",
                "columns",
                "--gap",
                GAP,
            )
            expect_report(result["report"], fixed, old)
            placed = positions(windows)
            request(
                pipe,
                "live-group-replace",
                group_id=result["group"]["id"],
                target_id=old,
                window_id=new,
            )
            changed = positions(windows)
            history = request(pipe, "list-snapshots")
            assert len(history) == 2, history
        with service(2):
            for hwnd in (old, new):
                with without_marker(hwnd):
                    reject(pipe, "undo", "undo-failed", steps=1)
                    expect_windows("重启后标记丢失", changed)
                    assert request(pipe, "list-snapshots") == history
            expect_report(request(pipe, "undo", steps=1), old, new)
            expect_windows("重启后还原两窗", placed)
            with without_marker(old):
                reject(pipe, "undo", "undo-failed", steps=1)
                expect_windows("重启后原始快照继续校验旧成员", placed)
            expect_report(request(pipe, "undo", steps=1), fixed, old)
            expect_windows("重启后还原建组前位置", before)
            assert not request(pipe, "list-snapshots")
            print("重启后两级快照和实例校验通过", flush=True)
    finally:
        for hwnd in reversed(windows):
            close_window(hwnd)
        if thread.is_alive():
            if not USER.PostThreadMessageW(thread.native_id, wc.WM_QUIT, 0, 0):
                raise ctypes.WinError(ctypes.get_last_error())
            thread.join(timeout=8)
            assert not thread.is_alive(), "测试窗口线程未退出"


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("需要启用 Python 断言。")
    sys.exit(main(__file__, check))
