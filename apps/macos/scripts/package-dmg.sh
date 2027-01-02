#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MACOS_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
REPO_ROOT="$(cd "${MACOS_DIR}/../.." && pwd)"

parse_workspace_version() {
    awk '
        /^\[workspace\.package\]/ { in_section=1; next }
        /^\[/ { in_section=0 }
        in_section && /^version[[:space:]]*=/ {
            gsub(/^version[[:space:]]*=[[:space:]]*"/, "")
            gsub(/".*$/, "")
            print
            exit
        }
    ' "${REPO_ROOT}/Cargo.toml"
}

SKIP_BUILD=0
RUN_VERIFY=0
SIGN_IDENTITY="${PANESET_CODESIGN_IDENTITY:--}"
UNIVERSAL="${PANESET_UNIVERSAL:-0}"
NOTARY_PROFILE="${PANESET_NOTARY_PROFILE:-}"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --skip-build)
            SKIP_BUILD=1
            shift
            ;;
        --verify)
            RUN_VERIFY=1
            shift
            ;;
        --sign-identity)
            if [[ $# -lt 2 ]]; then
                echo "缺少 --sign-identity 参数" >&2
                exit 1
            fi
            SIGN_IDENTITY="$2"
            shift 2
            ;;
        --universal)
            UNIVERSAL=1
            shift
            ;;
        --notarize-profile)
            if [[ $# -lt 2 ]]; then
                echo "缺少 --notarize-profile 参数" >&2
                exit 1
            fi
            NOTARY_PROFILE="$2"
            shift 2
            ;;
        *)
            echo "未知参数: $1 (支持 --skip-build / --verify / --sign-identity <id> / --universal / --notarize-profile <name>)" >&2
            exit 1
            ;;
    esac
done

VERSION="$(parse_workspace_version)"
if [[ -z "${VERSION}" ]]; then
    echo "无法从 ${REPO_ROOT}/Cargo.toml 解析 [workspace.package].version" >&2
    exit 1
fi

HOST_ARCH="$(uname -m)"
if [[ "${UNIVERSAL}" -eq 1 ]]; then
    DMG_ARCH="universal"
    EXPECTED_ARCHS=("arm64" "x86_64")
else
    DMG_ARCH="${HOST_ARCH}"
    EXPECTED_ARCHS=("${HOST_ARCH}")
fi

APP_BUNDLE="${REPO_ROOT}/target/macos/PaneSet.app"
DMG_PATH="${REPO_ROOT}/target/macos/PaneSet-${VERSION}-${DMG_ARCH}.dmg"

STAGE_DIR=""
VERIFY_ROOT=""
MNT_DIR=""
VERIFY_SUITE=""
ACTIVE_APP_PID=""

cleanup() {
    set +e
    if [[ -n "${ACTIVE_APP_PID}" ]] && kill -0 "${ACTIVE_APP_PID}" 2>/dev/null; then
        kill -TERM "${ACTIVE_APP_PID}" 2>/dev/null
        sleep 0.5
        if kill -0 "${ACTIVE_APP_PID}" 2>/dev/null; then
            kill -KILL "${ACTIVE_APP_PID}" 2>/dev/null
        fi
    fi
    if [[ -n "${VERIFY_ROOT}" ]]; then
        local verify_tag
        verify_tag="$(basename "${VERIFY_ROOT}")"
        local leftover_pids
        leftover_pids="$(/bin/ps -axo pid=,comm= | TAG_FILTER="${verify_tag}" awk -v self="$$" 'BEGIN { tag = ENVIRON["TAG_FILTER"] } tag != "" && $1 != self && index($0, tag) > 0 { print $1 }')"
        if [[ -n "${leftover_pids}" ]]; then
            for p in ${leftover_pids}; do
                kill -TERM "${p}" 2>/dev/null
            done
            sleep 0.3
            for p in ${leftover_pids}; do
                if kill -0 "${p}" 2>/dev/null; then
                    kill -KILL "${p}" 2>/dev/null
                fi
            done
        fi
    fi
    if [[ -n "${MNT_DIR}" ]] && mount | grep -Fq " on ${MNT_DIR} "; then
        hdiutil detach "${MNT_DIR}" -force >/dev/null 2>&1 || true
    fi
    if [[ -n "${VERIFY_SUITE}" ]]; then
        defaults delete "${VERIFY_SUITE}" >/dev/null 2>&1 || true
    fi
    if [[ -n "${STAGE_DIR}" && -d "${STAGE_DIR}" ]]; then
        rm -rf "${STAGE_DIR}"
    fi
    if [[ -n "${VERIFY_ROOT}" && -d "${VERIFY_ROOT}" ]]; then
        rm -rf "${VERIFY_ROOT}"
    fi
}
trap cleanup EXIT

assert_plist_value() {
    local plist_path="$1"
    local key="$2"
    local expected="$3"
    local actual
    actual="$(/usr/libexec/PlistBuddy -c "Print :${key}" "${plist_path}")"
    if [[ "${actual}" != "${expected}" ]]; then
        echo "Info.plist 键 ${key} 不匹配: 期望 '${expected}', 实际 '${actual}'" >&2
        exit 1
    fi
}

if [[ "${SKIP_BUILD}" -eq 0 ]]; then
    BUNDLE_ARGS=(--release --sign-identity "${SIGN_IDENTITY}")
    if [[ "${UNIVERSAL}" -eq 1 ]]; then
        BUNDLE_ARGS+=(--universal)
    fi
    "${SCRIPT_DIR}/bundle.sh" "${BUNDLE_ARGS[@]}"
else
    if [[ ! -d "${APP_BUNDLE}" ]]; then
        echo "已指定 --skip-build，但未找到 ${APP_BUNDLE}" >&2
        exit 1
    fi
fi

CLI_BIN="${APP_BUNDLE}/Contents/Helpers/paneset"
if [[ ! -x "${CLI_BIN}" ]]; then
    CLI_BIN="${REPO_ROOT}/target/release/paneset"
fi

echo "[检查 1/3] 校验 Release 应用包完整性..."
for rel_bin in Contents/MacOS/PaneSet Contents/MacOS/panesetd Contents/MacOS/paneset-watchdog Contents/Helpers/paneset; do
    if [[ ! -x "${APP_BUNDLE}/${rel_bin}" ]]; then
        echo "缺少可执行文件: ${APP_BUNDLE}/${rel_bin}" >&2
        exit 1
    fi
    BIN_ARCHS="$(lipo -archs "${APP_BUNDLE}/${rel_bin}")"
    for req_arch in "${EXPECTED_ARCHS[@]}"; do
        if [[ " ${BIN_ARCHS} " != *" ${req_arch} "* ]]; then
            echo "可执行文件架构不匹配 (${rel_bin}): 期望包含 '${req_arch}', 实际 '${BIN_ARCHS}'" >&2
            exit 1
        fi
    done
done
if [[ ! -s "${APP_BUNDLE}/Contents/Resources/PaneSet.icns" ]]; then
    echo "缺少图标资源: ${APP_BUNDLE}/Contents/Resources/PaneSet.icns" >&2
    exit 1
fi

plutil -lint "${APP_BUNDLE}/Contents/Info.plist" >/dev/null
assert_plist_value "${APP_BUNDLE}/Contents/Info.plist" "CFBundleShortVersionString" "${VERSION}"
assert_plist_value "${APP_BUNDLE}/Contents/Info.plist" "CFBundleVersion" "${VERSION}"
assert_plist_value "${APP_BUNDLE}/Contents/Info.plist" "LSMinimumSystemVersion" "14.0"

DAEMON_VER_OUT="$("${APP_BUNDLE}/Contents/MacOS/panesetd" --version)"
if [[ "${DAEMON_VER_OUT}" != "panesetd ${VERSION}" ]]; then
    echo "panesetd --version 不匹配: 期望 'panesetd ${VERSION}', 实际 '${DAEMON_VER_OUT}'" >&2
    exit 1
fi

WATCHDOG_VER_OUT="$("${APP_BUNDLE}/Contents/MacOS/paneset-watchdog" --version)"
if [[ "${WATCHDOG_VER_OUT}" != "paneset-watchdog ${VERSION}" ]]; then
    echo "paneset-watchdog --version 不匹配: 期望 'paneset-watchdog ${VERSION}', 实际 '${WATCHDOG_VER_OUT}'" >&2
    exit 1
fi

CLI_VER_OUT="$("${APP_BUNDLE}/Contents/Helpers/paneset" --version)"
if [[ "${CLI_VER_OUT}" != "paneset ${VERSION}" ]]; then
    echo "paneset --version 不匹配: 期望 'paneset ${VERSION}', 实际 '${CLI_VER_OUT}'" >&2
    exit 1
fi

echo "[检查 2/3] 创建只读压缩 UDZO DMG: ${DMG_PATH}"
STAGE_DIR="$(mktemp -d "/tmp/paneset-dmg-stage.XXXXXX")"
ditto "${APP_BUNDLE}" "${STAGE_DIR}/PaneSet.app"
ln -s /Applications "${STAGE_DIR}/Applications"

mkdir -p "$(dirname "${DMG_PATH}")"
rm -f "${DMG_PATH}"
hdiutil create \
    -volname "PaneSet ${VERSION}" \
    -srcfolder "${STAGE_DIR}" \
    -ov \
    -format UDZO \
    "${DMG_PATH}" >/dev/null

if [[ "${SIGN_IDENTITY}" != "-" ]]; then
    codesign --force --timestamp --sign "${SIGN_IDENTITY}" "${DMG_PATH}"
fi

NOTARIZED=0
if [[ -n "${NOTARY_PROFILE}" ]]; then
    echo "[公证] 使用 notarytool 提交公证并装订票据..."
    xcrun notarytool submit "${DMG_PATH}" --keychain-profile "${NOTARY_PROFILE}" --wait
    xcrun stapler staple "${DMG_PATH}"
    xcrun stapler validate "${DMG_PATH}"
    NOTARIZED=1
fi

echo "[检查 3/3] 校验 DMG 完整性与代码签名..."
hdiutil verify "${DMG_PATH}" >/dev/null
CODESIGN_OUT="$(codesign --verify --deep --strict --verbose=2 "${APP_BUNDLE}" 2>&1)"
CODESIGN_DETAILS="$(codesign -dvv "${APP_BUNDLE}" 2>&1 || true)"

if grep -q "Signature=adhoc" <<< "${CODESIGN_DETAILS}"; then
    ACTUAL_SIGN_MODE="ad-hoc"
elif grep -q "flags=.*runtime" <<< "${CODESIGN_DETAILS}"; then
    ACTUAL_SIGN_MODE="Developer ID (Hardened Runtime)"
else
    ACTUAL_SIGN_MODE="Developer ID"
fi

if [[ "${SIGN_IDENTITY}" != "-" && "${ACTUAL_SIGN_MODE}" == "ad-hoc" ]]; then
    echo "指定了正式签名身份，但复用的 ${APP_BUNDLE} 实际仍为 ad-hoc 签名，请去掉 --skip-build 后重新构建。" >&2
    exit 1
fi

set +e
SPCTL_OUT="$(spctl --assess --type execute --verbose=4 "${APP_BUNDLE}" 2>&1)"
SPCTL_EXIT=$?
set -e

MACOS_PRODUCT_VERSION="$(sw_vers -productVersion)"
MACOS_BUILD_VERSION="$(sw_vers -buildVersion)"
DMG_SIZE_BYTES="$(stat -f%z "${DMG_PATH}")"
DMG_SHA256="$(shasum -a 256 "${DMG_PATH}" | awk '{print $1}')"

echo "=== PaneSet macOS DMG 打包报告 ==="
echo "版本: ${VERSION}"
echo "架构: ${DMG_ARCH}"
echo "系统: macOS ${MACOS_PRODUCT_VERSION} (${MACOS_BUILD_VERSION})"
echo "签名模式: ${ACTUAL_SIGN_MODE}"
echo "大小: ${DMG_SIZE_BYTES} bytes"
echo "SHA-256: ${DMG_SHA256}"
echo "hdiutil verify: 通过 (exit 0)"
echo "codesign --verify --deep --strict: 通过 (exit 0)"
echo "${CODESIGN_OUT}"
if [[ "${SPCTL_EXIT}" -eq 0 ]]; then
    echo "spctl --assess --type execute --verbose=4: 通过 (exit 0, 已公证)"
elif [[ "${SIGN_IDENTITY}" != "-" && "${NOTARIZED}" -eq 0 ]]; then
    echo "spctl --assess --type execute --verbose=4: exit ${SPCTL_EXIT} (已使用 Developer ID 签名，未执行公证)"
else
    echo "spctl --assess --type execute --verbose=4: exit ${SPCTL_EXIT} (当前为本地预览签名，未公证)"
fi
echo "${SPCTL_OUT}"

if [[ "${RUN_VERIFY}" -eq 0 ]]; then
    exit 0
fi

canonical_file_path() {
    local target="$1"
    local dir base
    dir="$(cd "$(dirname "${target}")" 2>/dev/null && pwd -P)" || return 1
    base="$(basename "${target}")"
    printf '%s/%s\n' "${dir}" "${base}"
}

wait_for_app_ready() {
    local sock_path="$1"
    local expected_app_path="$2"
    local expected_snapshots="$3"
    local expected_daemon_path
    expected_daemon_path="$(canonical_file_path "${expected_app_path}/Contents/MacOS/panesetd")"
    local attempt=0
    local status_json=""
    local parsed=""

    while [[ "${attempt}" -lt 120 ]]; do
        if [[ -n "${ACTIVE_APP_PID}" ]] && ! kill -0 "${ACTIVE_APP_PID}" 2>/dev/null; then
            echo "PaneSet 进程提前退出 (pid=${ACTIVE_APP_PID})" >&2
            exit 1
        fi
        if status_json="$("${CLI_BIN}" --socket "${sock_path}" --json status 2>/dev/null)"; then
            parsed="$(python3 -c '
import json, sys
doc = json.loads(sys.argv[1])
ok = doc.get("payload", {}).get("Ok")
if ok and ok.get("type") == "status":
    d = ok["data"]
    print(d["pid"], d["version"], d["snapshot_count"], str(d["watchdog_ready"]).lower(), sep="|")
' "${status_json}")"
            if [[ -n "${parsed}" ]]; then
                local d_pid d_ver d_snaps d_wd
                IFS='|' read -r d_pid d_ver d_snaps d_wd <<< "${parsed}"
                if [[ "${d_wd}" == "true" ]]; then
                    local daemon_comm daemon_real
                    daemon_comm="$(/bin/ps -p "${d_pid}" -o comm= | sed 's/^[[:space:]]*//; s/[[:space:]]*$//')"
                    daemon_real="$(canonical_file_path "${daemon_comm}" || printf '%s' "${daemon_comm}")"
                    if [[ "${daemon_real}" != "${expected_daemon_path}" ]]; then
                        echo "守护进程路径未指向应用包内兄弟目录: 期望 '${expected_daemon_path}', 实际 '${daemon_real}'" >&2
                        exit 1
                    fi
                    if [[ "${d_snaps}" != "${expected_snapshots}" ]]; then
                        echo "快照数量不匹配: 期望 ${expected_snapshots}, 实际 ${d_snaps}" >&2
                        exit 1
                    fi
                    echo "  IPC 就绪: daemon_pid=${d_pid}, version=${d_ver}, snapshots=${d_snaps}, watchdog_ready=${d_wd}"
                    return 0
                fi
            fi
        fi
        attempt=$((attempt + 1))
        sleep 0.1
    done

    echo "等待 PaneSet/panesetd 就绪超时 (socket=${sock_path})" >&2
    exit 1
}

stop_app_and_verify_clean() {
    local app_pid="$1"
    local sock_path="$2"
    local root_dir="$3"

    kill -TERM "${app_pid}"
    local wait_i=0
    while kill -0 "${app_pid}" 2>/dev/null; do
        if [[ "${wait_i}" -ge 80 ]]; then
            echo "等待 PaneSet (pid=${app_pid}) 响应 SIGTERM 超时" >&2
            exit 1
        fi
        wait_i=$((wait_i + 1))
        sleep 0.1
    done
    wait "${app_pid}" 2>/dev/null || true
    ACTIVE_APP_PID=""

    local proc_i=0
    local lingering=""
    local verify_tag
    verify_tag="$(basename "${root_dir}")"
    while [[ "${proc_i}" -lt 50 ]]; do
        lingering="$(/bin/ps -axo pid=,comm= | TAG_FILTER="${verify_tag}" awk -v self="$$" 'BEGIN { tag = ENVIRON["TAG_FILTER"] } tag != "" && $1 != self && index($0, tag) > 0 { print }')"
        if [[ -z "${lingering}" && ! -e "${sock_path}" ]]; then
            return 0
        fi
        proc_i=$((proc_i + 1))
        sleep 0.1
    done

    if [[ -e "${sock_path}" ]]; then
        echo "退出后仍残留 IPC socket: ${sock_path}" >&2
        exit 1
    fi
    if [[ -n "${lingering}" ]]; then
        echo "退出后仍有残留进程:" >&2
        echo "${lingering}" >&2
        exit 1
    fi
}

echo "=== 开始隔离生命周期验收 (--verify) ==="
RAW_VERIFY_ROOT="$(mktemp -d "/tmp/paneset-dmg-verify.XXXXXX")"
VERIFY_ROOT="$(cd "${RAW_VERIFY_ROOT}" && pwd -P)"
VERIFY_SUITE="com.paneset.verify.$$"
MNT_DIR="${VERIFY_ROOT}/mnt"
PREFIX_APPS="${VERIFY_ROOT}/prefix/Applications"
BACKUP_APP="${VERIFY_ROOT}/backup/PaneSet-0.4.0-alpha.0.app"
INSTALLED_APP="${PREFIX_APPS}/PaneSet.app"
RUN_DIR="${VERIFY_ROOT}/run"
STATE_DIR="${VERIFY_ROOT}/state"
SOCK_PATH="${RUN_DIR}/paneset.sock"

mkdir -p "${MNT_DIR}" "${PREFIX_APPS}" "${VERIFY_ROOT}/backup" "${RUN_DIR}" "${STATE_DIR}"

echo "[Gate 1/5] 只读挂载 DMG 并校验包内容与签名..."
hdiutil attach "${DMG_PATH}" -readonly -nobrowse -mountpoint "${MNT_DIR}" >/dev/null
if [[ ! -d "${MNT_DIR}/PaneSet.app" ]]; then
    echo "挂载卷中缺少 PaneSet.app" >&2
    exit 1
fi
if [[ ! -L "${MNT_DIR}/Applications" ]] || [[ "$(readlink "${MNT_DIR}/Applications")" != "/Applications" ]]; then
    echo "挂载卷中缺少指向 /Applications 的符号链接" >&2
    exit 1
fi
codesign --verify --deep --strict "${MNT_DIR}/PaneSet.app"

echo "[Gate 2/5] 模拟旧版 0.4.0-alpha.0 首次安装、兄弟进程查找、快照与偏好写入..."
ditto "${MNT_DIR}/PaneSet.app" "${BACKUP_APP}"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString 0.4.0-alpha.0" "${BACKUP_APP}/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion 0.4.0-alpha.0" "${BACKUP_APP}/Contents/Info.plist"
codesign --force --deep --sign - "${BACKUP_APP}"
codesign --verify --deep --strict "${BACKUP_APP}"
ditto "${BACKUP_APP}" "${INSTALLED_APP}"
assert_plist_value "${INSTALLED_APP}/Contents/Info.plist" "CFBundleShortVersionString" "0.4.0-alpha.0"

defaults write "${VERIFY_SUITE}" "paneset.defaultGap" -int 16
defaults write "${VERIFY_SUITE}" "paneset.themeMode" -string "dark"

(
    unset PANESETD_BIN
    export PANESET_SOCKET="${SOCK_PATH}"
    export PANESET_STATE_DIR="${STATE_DIR}"
    export PANESET_DEFAULTS_SUITE="${VERIFY_SUITE}"
    export PANESET_DISABLE_GLOBAL_HOTKEYS=1
    exec "${INSTALLED_APP}/Contents/MacOS/PaneSet" --mock
) >/dev/null 2>&1 &
ACTIVE_APP_PID=$!

wait_for_app_ready "${SOCK_PATH}" "${INSTALLED_APP}" 0
"${CLI_BIN}" --socket "${SOCK_PATH}" mru --count 2 --gap 16 >/dev/null
if [[ ! -s "${STATE_DIR}/snapshots.json" ]]; then
    echo "执行 mru 后未生成 ${STATE_DIR}/snapshots.json" >&2
    exit 1
fi
stop_app_and_verify_clean "${ACTIVE_APP_PID}" "${SOCK_PATH}" "${VERIFY_ROOT}"

echo "[Gate 3/5] 覆盖升级至挂载 DMG 的 ${VERSION} 并校验偏好与快照保留..."
rm -rf "${INSTALLED_APP}"
ditto "${MNT_DIR}/PaneSet.app" "${INSTALLED_APP}"
assert_plist_value "${INSTALLED_APP}/Contents/Info.plist" "CFBundleShortVersionString" "${VERSION}"

(
    unset PANESETD_BIN
    export PANESET_SOCKET="${SOCK_PATH}"
    export PANESET_STATE_DIR="${STATE_DIR}"
    export PANESET_DEFAULTS_SUITE="${VERIFY_SUITE}"
    export PANESET_DISABLE_GLOBAL_HOTKEYS=1
    exec "${INSTALLED_APP}/Contents/MacOS/PaneSet" --mock
) >/dev/null 2>&1 &
ACTIVE_APP_PID=$!

wait_for_app_ready "${SOCK_PATH}" "${INSTALLED_APP}" 1
ACTUAL_GAP="$(defaults read "${VERIFY_SUITE}" "paneset.defaultGap")"
ACTUAL_THEME="$(defaults read "${VERIFY_SUITE}" "paneset.themeMode")"
if [[ "${ACTUAL_GAP}" != "16" || "${ACTUAL_THEME}" != "dark" ]]; then
    echo "升级后隔离偏好未保留: defaultGap=${ACTUAL_GAP}, themeMode=${ACTUAL_THEME}" >&2
    exit 1
fi
stop_app_and_verify_clean "${ACTIVE_APP_PID}" "${SOCK_PATH}" "${VERIFY_ROOT}"

echo "[Gate 4/5] 回滚至备份版 0.4.0-alpha.0 并校验状态与干净退出..."
rm -rf "${INSTALLED_APP}"
ditto "${BACKUP_APP}" "${INSTALLED_APP}"
assert_plist_value "${INSTALLED_APP}/Contents/Info.plist" "CFBundleShortVersionString" "0.4.0-alpha.0"

(
    unset PANESETD_BIN
    export PANESET_SOCKET="${SOCK_PATH}"
    export PANESET_STATE_DIR="${STATE_DIR}"
    export PANESET_DEFAULTS_SUITE="${VERIFY_SUITE}"
    export PANESET_DISABLE_GLOBAL_HOTKEYS=1
    exec "${INSTALLED_APP}/Contents/MacOS/PaneSet" --mock
) >/dev/null 2>&1 &
ACTIVE_APP_PID=$!

wait_for_app_ready "${SOCK_PATH}" "${INSTALLED_APP}" 1
stop_app_and_verify_clean "${ACTIVE_APP_PID}" "${SOCK_PATH}" "${VERIFY_ROOT}"

echo "[Gate 5/5] 重装 ${VERSION}、卸载卷并验证完整清理..."
rm -rf "${INSTALLED_APP}"
ditto "${MNT_DIR}/PaneSet.app" "${INSTALLED_APP}"
assert_plist_value "${INSTALLED_APP}/Contents/Info.plist" "CFBundleShortVersionString" "${VERSION}"

hdiutil detach "${MNT_DIR}" >/dev/null
rm -rf "${INSTALLED_APP}" "${STATE_DIR}" "${RUN_DIR}"
defaults delete "${VERIFY_SUITE}" >/dev/null 2>&1 || true

if [[ -e "${INSTALLED_APP}" || -e "${STATE_DIR}" || -d "${MNT_DIR}/PaneSet.app" ]]; then
    echo "卸载清理后仍存在残留目录或挂载点" >&2
    exit 1
fi
VERIFY_TAG="$(basename "${VERIFY_ROOT}")"
REMAINING_PROCS="$(/bin/ps -axo pid=,comm= | TAG_FILTER="${VERIFY_TAG}" awk -v self="$$" 'BEGIN { tag = ENVIRON["TAG_FILTER"] } tag != "" && $1 != self && index($0, tag) > 0 { print }')"
if [[ -n "${REMAINING_PROCS}" ]]; then
    echo "卸载清理后仍有残留进程:" >&2
    echo "${REMAINING_PROCS}" >&2
    exit 1
fi

echo "=== 所有 5 项生命周期验收门禁全部通过 ==="
