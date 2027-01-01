#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MACOS_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
REPO_ROOT="$(cd "${MACOS_DIR}/../.." && pwd)"

PROFILE="debug"
CARGO_FLAGS=()
SWIFT_FLAGS=()

for arg in "$@"; do
    case "$arg" in
        --release)
            PROFILE="release"
            CARGO_FLAGS+=(--release)
            SWIFT_FLAGS+=(-c release)
            ;;
        --debug)
            PROFILE="debug"
            ;;
        *)
            echo "未知参数: $arg (支持 --debug / --release)" >&2
            exit 1
            ;;
    esac
done

echo "[1/4] 编译 Rust 守护进程与看门狗 (${PROFILE})..."
(
    cd "${REPO_ROOT}"
    cargo build --locked -p paneset-daemon -p paneset-watchdog ${CARGO_FLAGS[@]+"${CARGO_FLAGS[@]}"}
)

echo "[2/4] 编译 Swift macOS 应用 (${PROFILE})..."
(
    cd "${MACOS_DIR}"
    swift build ${SWIFT_FLAGS[@]+"${SWIFT_FLAGS[@]}"} --product PaneSet
)

RUST_BIN_DIR="${REPO_ROOT}/target/${PROFILE}"
SWIFT_BIN_PATH="$(cd "${MACOS_DIR}" && swift build ${SWIFT_FLAGS[@]+"${SWIFT_FLAGS[@]}"} --show-bin-path)/PaneSet"
APP_BUNDLE="${REPO_ROOT}/target/macos/PaneSet.app"
ICNS_SRC="${REPO_ROOT}/designs/paneset-panels/Logo/PaneSet.icns"

echo "[3/4] 组装 ${APP_BUNDLE}..."
rm -rf "${APP_BUNDLE}"
mkdir -p "${APP_BUNDLE}/Contents/MacOS" "${APP_BUNDLE}/Contents/Resources"

cp "${SWIFT_BIN_PATH}" "${APP_BUNDLE}/Contents/MacOS/PaneSet"
cp "${RUST_BIN_DIR}/panesetd" "${APP_BUNDLE}/Contents/MacOS/panesetd"
cp "${RUST_BIN_DIR}/paneset-watchdog" "${APP_BUNDLE}/Contents/MacOS/paneset-watchdog"
cp "${ICNS_SRC}" "${APP_BUNDLE}/Contents/Resources/PaneSet.icns"

chmod +x \
    "${APP_BUNDLE}/Contents/MacOS/PaneSet" \
    "${APP_BUNDLE}/Contents/MacOS/panesetd" \
    "${APP_BUNDLE}/Contents/MacOS/paneset-watchdog"

cat > "${APP_BUNDLE}/Contents/Info.plist" <<'EOF'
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
    <string>0.4.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
    <key>LSMinimumSystemVersion</key>
    <string>14.0</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSAccessibilityUsageDescription</key>
    <string>PaneSet 需要辅助功能权限以按你确认的布局移动、调整窗口尺寸并执行撤销恢复。</string>
    <key>NSScreenCaptureUsageDescription</key>
    <string>仅在你主动开启窗口缩略图预览时，PaneSet 才会使用屏幕录制权限采集候选窗口缩略图；未授权时默认使用应用图标卡片。</string>
</dict>
</plist>
EOF

echo "[4/4] 执行 ad-hoc 代码签名与校验..."
codesign --force --deep --sign - "${APP_BUNDLE}"
codesign --verify --deep --strict "${APP_BUNDLE}"
echo "打包完成: ${APP_BUNDLE}"
