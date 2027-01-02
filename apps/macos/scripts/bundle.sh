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

PROFILE="debug"
CARGO_FLAGS=()
SWIFT_FLAGS=()
APP_BUNDLE="${REPO_ROOT}/target/macos/PaneSet.app"
VERSION_OVERRIDE=""
SIGN_IDENTITY="${PANESET_CODESIGN_IDENTITY:--}"
UNIVERSAL="${PANESET_UNIVERSAL:-0}"
ENTITLEMENTS_PATH="${MACOS_DIR}/Resources/PaneSet.entitlements"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --release)
            PROFILE="release"
            CARGO_FLAGS=(--release)
            SWIFT_FLAGS=(-c release)
            shift
            ;;
        --debug)
            PROFILE="debug"
            CARGO_FLAGS=()
            SWIFT_FLAGS=()
            shift
            ;;
        --output)
            if [[ $# -lt 2 ]]; then
                echo "缺少 --output 路径参数" >&2
                exit 1
            fi
            APP_BUNDLE="$2"
            shift 2
            ;;
        --version-override)
            if [[ $# -lt 2 ]]; then
                echo "缺少 --version-override 版本参数" >&2
                exit 1
            fi
            VERSION_OVERRIDE="$2"
            shift 2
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
        *)
            echo "未知参数: $1 (支持 --debug / --release / --output <path> / --version-override <ver> / --sign-identity <id> / --universal)" >&2
            exit 1
            ;;
    esac
done

WORKSPACE_VERSION="$(parse_workspace_version)"
if [[ -z "${WORKSPACE_VERSION}" ]]; then
    echo "无法从 ${REPO_ROOT}/Cargo.toml 解析 [workspace.package].version" >&2
    exit 1
fi
BUNDLE_VERSION="${VERSION_OVERRIDE:-${WORKSPACE_VERSION}}"

if [[ -z "${APP_BUNDLE}" || "${APP_BUNDLE}" == "/" || "${APP_BUNDLE}" == "." || "${APP_BUNDLE}" != *.app ]]; then
    echo "无效的应用包输出路径: '${APP_BUNDLE}'（必须以 .app 结尾）" >&2
    exit 1
fi

ICNS_SRC="${REPO_ROOT}/designs/paneset-panels/Logo/PaneSet.icns"

STAGE_ROOT="$(mktemp -d "/tmp/paneset-bundle-stage.XXXXXX")"
cleanup_stage() {
    rm -rf "${STAGE_ROOT}"
}
trap cleanup_stage EXIT
STAGED_APP="${STAGE_ROOT}/PaneSet.app"

if [[ "${UNIVERSAL}" -eq 1 ]]; then
    RUST_SYSROOT="$(rustc --print sysroot)"
    for target in aarch64-apple-darwin x86_64-apple-darwin; do
        if [[ ! -d "${RUST_SYSROOT}/lib/rustlib/${target}" ]]; then
            echo "缺少 Rust 目标标准库 ${target} (${RUST_SYSROOT}/lib/rustlib/${target})，请先安装该目标后再启用 --universal。" >&2
            exit 1
        fi
    done

    mkdir -p "${STAGED_APP}/Contents/MacOS" "${STAGED_APP}/Contents/Helpers" "${STAGED_APP}/Contents/Resources"

    echo "[1/4] 编译通用架构 Rust 守护进程、看门狗与 CLI (${PROFILE}, arm64 + x86_64)..."
    (
        cd "${REPO_ROOT}"
        cargo build --locked --target aarch64-apple-darwin -p paneset-daemon -p paneset-watchdog -p paneset-cli ${CARGO_FLAGS[@]+"${CARGO_FLAGS[@]}"}
        cargo build --locked --target x86_64-apple-darwin -p paneset-daemon -p paneset-watchdog -p paneset-cli ${CARGO_FLAGS[@]+"${CARGO_FLAGS[@]}"}
    )

    echo "[2/4] 编译通用架构 Swift macOS 应用 (${PROFILE}, arm64 + x86_64)..."
    (
        cd "${MACOS_DIR}"
        swift build ${SWIFT_FLAGS[@]+"${SWIFT_FLAGS[@]}"} --triple arm64-apple-macosx14.0 --product PaneSet
        swift build ${SWIFT_FLAGS[@]+"${SWIFT_FLAGS[@]}"} --triple x86_64-apple-macosx14.0 --product PaneSet
    )

    SWIFT_ARM64="$(cd "${MACOS_DIR}" && swift build ${SWIFT_FLAGS[@]+"${SWIFT_FLAGS[@]}"} --triple arm64-apple-macosx14.0 --show-bin-path)/PaneSet"
    SWIFT_X64="$(cd "${MACOS_DIR}" && swift build ${SWIFT_FLAGS[@]+"${SWIFT_FLAGS[@]}"} --triple x86_64-apple-macosx14.0 --show-bin-path)/PaneSet"

    echo "[3/4] 合并通用架构并组装 ${APP_BUNDLE} (${BUNDLE_VERSION})..."
    lipo -create "${SWIFT_ARM64}" "${SWIFT_X64}" -output "${STAGED_APP}/Contents/MacOS/PaneSet"
    for bin in panesetd paneset-watchdog; do
        lipo -create \
            "${REPO_ROOT}/target/aarch64-apple-darwin/${PROFILE}/${bin}" \
            "${REPO_ROOT}/target/x86_64-apple-darwin/${PROFILE}/${bin}" \
            -output "${STAGED_APP}/Contents/MacOS/${bin}"
    done
    # Why: keep CLI under Contents/Helpers so case-insensitive APFS never collides with Contents/MacOS/PaneSet.
    lipo -create \
        "${REPO_ROOT}/target/aarch64-apple-darwin/${PROFILE}/paneset" \
        "${REPO_ROOT}/target/x86_64-apple-darwin/${PROFILE}/paneset" \
        -output "${STAGED_APP}/Contents/Helpers/paneset"
else
    mkdir -p "${STAGED_APP}/Contents/MacOS" "${STAGED_APP}/Contents/Helpers" "${STAGED_APP}/Contents/Resources"

    echo "[1/4] 编译 Rust 守护进程、看门狗与 CLI (${PROFILE})..."
    (
        cd "${REPO_ROOT}"
        cargo build --locked -p paneset-daemon -p paneset-watchdog -p paneset-cli ${CARGO_FLAGS[@]+"${CARGO_FLAGS[@]}"}
    )

    echo "[2/4] 编译 Swift macOS 应用 (${PROFILE})..."
    (
        cd "${MACOS_DIR}"
        swift build ${SWIFT_FLAGS[@]+"${SWIFT_FLAGS[@]}"} --product PaneSet
    )

    RUST_BIN_DIR="${REPO_ROOT}/target/${PROFILE}"
    SWIFT_BIN_PATH="$(cd "${MACOS_DIR}" && swift build ${SWIFT_FLAGS[@]+"${SWIFT_FLAGS[@]}"} --show-bin-path)/PaneSet"

    echo "[3/4] 组装 ${APP_BUNDLE} (${BUNDLE_VERSION})..."
    cp "${SWIFT_BIN_PATH}" "${STAGED_APP}/Contents/MacOS/PaneSet"
    cp "${RUST_BIN_DIR}/panesetd" "${STAGED_APP}/Contents/MacOS/panesetd"
    cp "${RUST_BIN_DIR}/paneset-watchdog" "${STAGED_APP}/Contents/MacOS/paneset-watchdog"
    # Why: keep CLI under Contents/Helpers so case-insensitive APFS never collides with Contents/MacOS/PaneSet.
    cp "${RUST_BIN_DIR}/paneset" "${STAGED_APP}/Contents/Helpers/paneset"
fi

cp "${ICNS_SRC}" "${STAGED_APP}/Contents/Resources/PaneSet.icns"

chmod +x \
    "${STAGED_APP}/Contents/MacOS/PaneSet" \
    "${STAGED_APP}/Contents/MacOS/panesetd" \
    "${STAGED_APP}/Contents/MacOS/paneset-watchdog" \
    "${STAGED_APP}/Contents/Helpers/paneset"

cat > "${STAGED_APP}/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>zh_CN</string>
    <key>CFBundleExecutable</key>
    <string>PaneSet</string>
    <key>CFBundleIconFile</key>
    <string>PaneSet</string>
    <key>CFBundleIdentifier</key>
    <string>com.paneset.macos.preview</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>PaneSet</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${BUNDLE_VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${BUNDLE_VERSION}</string>
    <key>LSMinimumSystemVersion</key>
    <string>14.0</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSAccessibilityUsageDescription</key>
    <string>PaneSet 需要辅助功能权限以按你确认的布局移动、调整窗口尺寸并执行撤销恢复。</string>
    <key>NSScreenCaptureUsageDescription</key>
    <string>仅在你主动开启总览窗口缩略图或单窗零泄密演示输出时，PaneSet 才会使用屏幕录制权限采集指定窗口画面；未授权时总览自动回退为应用图标卡片，演示输出立即清黑保护。</string>
</dict>
</plist>
EOF

sign_target() {
    local target="$1"
    if [[ "${SIGN_IDENTITY}" == "-" ]]; then
        codesign --force --sign - "${target}"
    else
        local extra_args=(--options runtime --timestamp)
        if [[ -f "${ENTITLEMENTS_PATH}" ]]; then
            extra_args+=(--entitlements "${ENTITLEMENTS_PATH}")
        fi
        codesign --force "${extra_args[@]}" --sign "${SIGN_IDENTITY}" "${target}"
    fi
}

if [[ "${SIGN_IDENTITY}" == "-" ]]; then
    echo "[4/4] 执行由内向外 ad-hoc 代码签名与校验..."
else
    echo "[4/4] 执行由内向外 Hardened Runtime 代码签名与校验..."
fi

sign_target "${STAGED_APP}/Contents/MacOS/panesetd"
sign_target "${STAGED_APP}/Contents/MacOS/paneset-watchdog"
sign_target "${STAGED_APP}/Contents/Helpers/paneset"
sign_target "${STAGED_APP}"
codesign --verify --deep --strict "${STAGED_APP}"

mkdir -p "$(dirname "${APP_BUNDLE}")"
rm -rf "${APP_BUNDLE}"
ditto "${STAGED_APP}" "${APP_BUNDLE}"
codesign --verify --deep --strict "${APP_BUNDLE}"
echo "打包完成: ${APP_BUNDLE} (${BUNDLE_VERSION})"
