#!/usr/bin/env bash
# Đóng gói mac_fireworks thành ứng dụng macOS (.app), tuỳ chọn tạo .dmg / .zip
# Cách dùng:
#   ./package.sh                                    -> dist/MacFireworks.app
#   ./package.sh --dmg --zip                        -> thêm .dmg + .zip để phát hành
#   ./package.sh --target x86_64-apple-darwin ...   -> build chéo cho macOS Intel
#   ./package.sh --package-only --dmg --zip         -> chỉ đóng gói bundle đã có (sau khi notarize)
set -euo pipefail

cd "$(dirname "$0")"

BIN_NAME="mac_fireworks"
APP_NAME="Mac Fireworks"
BUNDLE_NAME="MacFireworks.app"
BUNDLE_ID="com.macfireworks.app"
MIN_MACOS="11.0"
ICON_SRC="assets/AppIcon.png"

TARGET=""
MAKE_DMG=0
MAKE_ZIP=0
PACKAGE_ONLY=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --dmg) MAKE_DMG=1 ;;
        --zip) MAKE_ZIP=1 ;;
        --package-only) PACKAGE_ONLY=1 ;;
        --target)
            if [[ $# -lt 2 ]]; then
                echo "--target cần một triple, ví dụ aarch64-apple-darwin" >&2
                exit 1
            fi
            TARGET="$2"
            shift
            ;;
        --target=*) TARGET="${1#*=}" ;;
        -h|--help)
            sed -n '2,7p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            echo "Tham số không hợp lệ: $1 (dùng --help để xem hướng dẫn)" >&2
            exit 1
            ;;
    esac
    shift
done

VERSION="$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' Cargo.toml | head -n 1)"
VERSION="${VERSION:-0.1.0}"

# Kiến trúc nằm trong tên file để updater chọn đúng asset của máy đang chạy
if [[ -n "$TARGET" ]]; then
    case "$TARGET" in
        aarch64-apple-darwin) ARCH="arm64" ;;
        x86_64-apple-darwin) ARCH="x64" ;;
        universal-apple-darwin) ARCH="universal" ;;
        *) ARCH="$TARGET" ;;
    esac
    BUILD_ARGS=(--release --target "$TARGET")
    BIN_PATH="target/$TARGET/release/$BIN_NAME"
else
    case "$(uname -m)" in
        arm64) ARCH="arm64" ;;
        x86_64) ARCH="x64" ;;
        *) ARCH="$(uname -m)" ;;
    esac
    BUILD_ARGS=(--release)
    BIN_PATH="target/release/$BIN_NAME"
fi

DIST="dist"
APP="$DIST/$BUNDLE_NAME"
CONTENTS="$APP/Contents"

if [[ $PACKAGE_ONLY -eq 0 ]]; then
    echo "==> Biên dịch bản release ($BIN_NAME $VERSION, ${TARGET:-máy này})"
    cargo build "${BUILD_ARGS[@]}"
    if [[ ! -f "$BIN_PATH" ]]; then
        echo "Không thấy $BIN_PATH — cần 'rustup target add ${TARGET:-<triple>}' trước." >&2
        exit 1
    fi

    echo "==> Tạo bundle $APP"
    rm -rf "$APP"
    mkdir -p "$CONTENTS/MacOS" "$CONTENTS/Resources"
    cp "$BIN_PATH" "$CONTENTS/MacOS/$BIN_NAME"

    cat > "$CONTENTS/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>vi</string>
    <key>CFBundleDisplayName</key>
    <string>$APP_NAME</string>
    <key>CFBundleExecutable</key>
    <string>$BIN_NAME</string>
    <key>CFBundleIdentifier</key>
    <string>$BUNDLE_ID</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>$APP_NAME</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>$VERSION</string>
    <key>CFBundleVersion</key>
    <string>$VERSION</string>
    <key>LSMinimumSystemVersion</key>
    <string>$MIN_MACOS</string>
    <!-- Ứng dụng chạy nền dạng overlay, không hiện icon trên Dock -->
    <key>LSUIElement</key>
    <true/>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
</dict>
</plist>
PLIST
    plutil -lint "$CONTENTS/Info.plist" > /dev/null

    # Âm thanh khi click: click.wav có sẵn (CC0) + các bản tổng hợp bởi tools/make_sounds.py
    shopt -s nullglob
    WAVS=(assets/*.wav)
    shopt -u nullglob
    if [[ ${#WAVS[@]} -gt 0 ]]; then
        for wav in "${WAVS[@]}"; do
            cp "$wav" "$CONTENTS/Resources/$(basename "$wav")"
        done
    else
        echo "    (không có file .wav trong assets — app sẽ chạy không tiếng)"
    fi

    if [[ -f "$ICON_SRC" ]]; then
        echo "==> Tạo icon từ $ICON_SRC"
        ICONSET="$(mktemp -d)/AppIcon.iconset"
        mkdir -p "$ICONSET"
        for size in 16 32 128 256 512; do
            sips -z $size $size "$ICON_SRC" --out "$ICONSET/icon_${size}x${size}.png" > /dev/null
            sips -z $((size * 2)) $((size * 2)) "$ICON_SRC" --out "$ICONSET/icon_${size}x${size}@2x.png" > /dev/null
        done
        iconutil -c icns "$ICONSET" -o "$CONTENTS/Resources/AppIcon.icns"
        rm -rf "$(dirname "$ICONSET")"
        /usr/libexec/PlistBuddy -c "Add :CFBundleIconFile string AppIcon" "$CONTENTS/Info.plist"
    fi

    # Ký bằng chứng chỉ có sẵn nếu có: TCC sẽ nhớ quyền theo danh tính chứng chỉ,
    # nên build lại không làm mất quyền Accessibility / Input Monitoring.
    IDENTITY="${CODESIGN_IDENTITY:-}"
    if [[ -z "$IDENTITY" ]]; then
        IDENTITY="$(security find-identity -v -p codesigning 2>/dev/null \
            | sed -n 's/.*"\(Apple Development: .*\)"/\1/p' | head -n 1)"
    fi
    if [[ -z "$IDENTITY" ]]; then
        IDENTITY="$(security find-identity -v -p codesigning 2>/dev/null \
            | sed -n 's/.*"\(Developer ID Application: .*\)"/\1/p' | head -n 1)"
    fi

    if [[ -n "$IDENTITY" ]]; then
        echo "==> Ký bằng chứng chỉ: $IDENTITY"
        # Developer ID (bản phát hành) cần hardened runtime + timestamp để notarize được
        if [[ "$IDENTITY" == Developer\ ID\ Application:* ]]; then
            codesign --force --options runtime --timestamp --sign "$IDENTITY" "$APP"
        else
            codesign --force --sign "$IDENTITY" "$APP"
        fi
    else
        echo "==> Không có chứng chỉ ký code, dùng ad-hoc (mỗi lần build lại sẽ mất quyền TCC)"
        codesign --force --sign - "$APP"
    fi
    codesign --verify --strict "$APP"
    echo "    Designated requirement: $(codesign -d -r- "$APP" 2>&1 | sed -n 's/^designated => //p')"
else
    if [[ ! -d "$APP" ]]; then
        echo "Chưa có $APP — chạy ./package.sh trước (đừng dùng --package-only)." >&2
        exit 1
    fi
fi

if [[ $MAKE_DMG -eq 1 ]]; then
    DMG="$DIST/MacFireworks-$VERSION-$ARCH.dmg"
    echo "==> Tạo $DMG"
    STAGE="$(mktemp -d)"
    cp -R "$APP" "$STAGE/"
    ln -s /Applications "$STAGE/Applications"
    rm -f "$DMG"
    hdiutil create -volname "$APP_NAME" -srcfolder "$STAGE" -ov -format UDZO "$DMG" > /dev/null
    rm -rf "$STAGE"
    echo "Đã tạo: $DMG"
fi

if [[ $MAKE_ZIP -eq 1 ]]; then
    ZIP="$DIST/MacFireworks-$VERSION-$ARCH.zip"
    echo "==> Tạo $ZIP"
    rm -f "$ZIP"
    # --keepParent: giải nén ra đúng MacFireworks.app để updater thay bundle
    ditto -c -k --keepParent "$APP" "$ZIP"
    echo "Đã tạo: $ZIP"
fi

echo "Hoàn tất: $APP"
echo "Mở app: open \"$APP\""
