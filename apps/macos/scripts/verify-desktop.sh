#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MACOS_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
REPO_ROOT="$(cd "${MACOS_DIR}/../.." && pwd)"

APP_MACOS_DIR="${REPO_ROOT}/target/macos/PaneSet.app/Contents/MacOS"
APP_HELPERS_DIR="${REPO_ROOT}/target/macos/PaneSet.app/Contents/Helpers"
RELEASE_DIR="${REPO_ROOT}/target/release"

if [[ -x "${APP_MACOS_DIR}/panesetd" && -x "${APP_HELPERS_DIR}/paneset" ]]; then
    DAEMON_BIN="${APP_MACOS_DIR}/panesetd"
    CLI_BIN="${APP_HELPERS_DIR}/paneset"
elif [[ -x "${RELEASE_DIR}/panesetd" && -x "${RELEASE_DIR}/paneset" ]]; then
    DAEMON_BIN="${RELEASE_DIR}/panesetd"
    CLI_BIN="${RELEASE_DIR}/paneset"
else
    echo "未找到已编译的 panesetd 或 paneset，请先运行 bundle.sh --release 或 cargo build --release。" >&2
    exit 1
fi

TMP_ROOT="$(mktemp -d "/tmp/paneset-desktop-verify.XXXXXX")"
SOCK_PATH="${TMP_ROOT}/p.sock"
STATE_DIR="${TMP_ROOT}/state"
DAEMON_PID=""

cleanup() {
    set +e
    if [[ -n "${DAEMON_PID}" ]] && kill -0 "${DAEMON_PID}" 2>/dev/null; then
        "${CLI_BIN}" --socket "${SOCK_PATH}" shutdown >/dev/null 2>&1 || true
        sleep 0.3
        if kill -0 "${DAEMON_PID}" 2>/dev/null; then
            kill -TERM "${DAEMON_PID}" 2>/dev/null || true
            sleep 0.3
        fi
        if kill -0 "${DAEMON_PID}" 2>/dev/null; then
            kill -KILL "${DAEMON_PID}" 2>/dev/null || true
        fi
    fi
    rm -rf "${TMP_ROOT}"
}
trap cleanup EXIT

"${DAEMON_BIN}" --socket "${SOCK_PATH}" --state-dir "${STATE_DIR}" --enable-stage >/dev/null 2>&1 &
DAEMON_PID=$!

READY=0
for _ in $(seq 1 100); do
    if [[ -S "${SOCK_PATH}" ]] && "${CLI_BIN}" --socket "${SOCK_PATH}" ping >/dev/null 2>&1; then
        READY=1
        break
    fi
    if ! kill -0 "${DAEMON_PID}" 2>/dev/null; then
        echo "panesetd 启动失败并提前退出。" >&2
        exit 1
    fi
    sleep 0.1
done

if [[ "${READY}" -ne 1 ]]; then
    echo "等待真实驱动 panesetd 就绪超时。" >&2
    exit 1
fi

STATUS_JSON="$("${CLI_BIN}" --socket "${SOCK_PATH}" --json status)"
DISPLAYS_JSON="$("${CLI_BIN}" --socket "${SOCK_PATH}" --json displays)"
WINDOWS_JSON="$("${CLI_BIN}" --socket "${SOCK_PATH}" --json windows)"
SCREEN_CAPTURE_TRUSTED="$(swift -e 'import CoreGraphics; print(CGPreflightScreenCaptureAccess() ? "true" : "false")' 2>/dev/null || echo "unknown")"

SUMMARY="$({
    printf '%s\n\x1e\n' "${STATUS_JSON}"
    printf '%s\n\x1e\n' "${DISPLAYS_JSON}"
    printf '%s\n' "${WINDOWS_JSON}"
} | python3 -c '
import json, sys

parts = sys.stdin.read().split("\x1e")
status_doc = json.loads(parts[0])
displays_doc = json.loads(parts[1])
windows_doc = json.loads(parts[2])

status = status_doc["payload"]["Ok"]["data"]
caps = status["capabilities"]
displays = displays_doc["payload"]["Ok"]["data"]
windows = windows_doc["payload"]["Ok"]["data"]

if caps["os"] != "macos":
    raise SystemExit("unexpected os: " + str(caps["os"]))

print(
    status["version"],
    caps["os"],
    str(caps["accessibility_trusted"]).lower(),
    str(status["watchdog_ready"]).lower(),
    len(displays),
    len(windows),
    sep="|",
)
')"

IFS='|' read -r VER CAP_OS AX_TRUSTED WD_READY DISP_CNT WIN_CNT <<< "${SUMMARY}"

"${CLI_BIN}" --socket "${SOCK_PATH}" shutdown >/dev/null
wait "${DAEMON_PID}" 2>/dev/null || true
DAEMON_PID=""

if [[ -S "${SOCK_PATH}" ]]; then
    echo "shutdown 后仍残留 IPC socket。" >&2
    exit 1
fi

echo "=== PaneSet macOS 非 --mock 真实驱动脱敏检查 ==="
echo "版本: ${VER}"
echo "系统: macOS $(sw_vers -productVersion) ($(sw_vers -buildVersion)) / $(uname -m)"
echo "capabilities.os: ${CAP_OS}"
echo "accessibility_trusted: ${AX_TRUSTED}"
echo "screen_capture_authorized: ${SCREEN_CAPTURE_TRUSTED}"
echo "watchdog_ready: ${WD_READY}"
echo "display_count: ${DISP_CNT}"
echo "window_count: ${WIN_CNT}"
echo "socket_cleaned: true"

PROBE_BIN="${REPO_ROOT}/target/release/examples/sync_scroll_probe"
if [[ "${AX_TRUSTED}" == "true" ]]; then
    if [[ -x "${PROBE_BIN}" ]]; then
        echo "sync_scroll_probe: 已就绪，可使用 --window <id> 实测垂直、水平与反向滚动"
    fi
else
    if [[ -x "${PROBE_BIN}" ]]; then
        set +e
        PROBE_OUT="$("${PROBE_BIN}" --window 4294967295 --steps 1 2>&1)"
        PROBE_EXIT=$?
        set -e
        if [[ "${PROBE_EXIT}" -ne 2 ]]; then
            echo "未授权状态下 sync_scroll_probe 未返回权限拒绝退出码 2 (实际 exit=${PROBE_EXIT})。" >&2
            exit 1
        fi
        echo "sync_scroll_unauthorized_guard: 通过 (exit 2, permission-denied)"
    fi
    echo "后续人工步骤: 在系统设置 -> 隐私与安全性 -> 辅助功能 与 屏幕录制 中勾选 PaneSet.app 后复跑本脚本。"
fi
