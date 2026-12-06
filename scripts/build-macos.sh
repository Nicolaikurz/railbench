#!/usr/bin/env bash
set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
cd "$PROJECT_ROOT"
source "$SCRIPT_DIR/release-cleanup.sh"

for _bin_dir in "$HOME/.cargo/bin" "$HOME/.local/bin"; do
    if [ -d "$_bin_dir" ]; then
        case ":$PATH:" in
            *":$_bin_dir:"*) ;;
            *) export PATH="$_bin_dir:$PATH" ;;
        esac
    fi
done

# Usage:
#   ./scripts/build-macos.sh [x64|arm64|universal|all] [dmg|zip|both]
ARG1="${1:-all}"
ARG2="${2:-both}"

if [ "$ARG1" = "dmg" ] || [ "$ARG1" = "zip" ] || [ "$ARG1" = "both" ]; then
    FORMAT="$ARG1"
    ARCH="${2:-all}"
else
    ARCH="$ARG1"
    FORMAT="$ARG2"
fi

PRODUCT_NAME="RAILbench"
APP_VERSION="$(resolve_railbench_version "$PROJECT_ROOT")"

IS_MACOS=false
if [[ "$OSTYPE" == "darwin"* ]]; then
    IS_MACOS=true
fi

WANT_DMG=true
WANT_ZIP=true
case "$FORMAT" in
    dmg) WANT_DMG=true; WANT_ZIP=false ;;
    zip) WANT_DMG=false; WANT_ZIP=true ;;
    *) WANT_DMG=true; WANT_ZIP=true ;;
esac

find_rcodesign() {
    if command -v rcodesign &> /dev/null; then
        echo "rcodesign"
    elif [ -x "$HOME/.local/bin/rcodesign" ]; then
        echo "$HOME/.local/bin/rcodesign"
    elif [ -x "$HOME/.cargo/bin/rcodesign" ]; then
        echo "$HOME/.cargo/bin/rcodesign"
    elif [ -x "/usr/local/bin/rcodesign" ]; then
        echo "/usr/local/bin/rcodesign"
    else
        echo ""
    fi
}

RCODESIGN_BIN="$(find_rcodesign)"

echo "=========================================================="
echo " Building Native Rust macOS Packages ($PRODUCT_NAME v$APP_VERSION)"
echo "=========================================================="
echo "Target Architecture : $ARCH"
echo "Build DMG           : $WANT_DMG"
echo "Build ZIP           : $WANT_ZIP"
echo "Host OS             : $([ "$IS_MACOS" = true ] && echo 'macOS (native)' || echo 'Linux/Unix (cross-compilation)')"
echo "----------------------------------------------------------"

case "$ARCH" in
    x64|arm64|all|universal) ;;
    *)
        echo "Unknown architecture: $ARCH (choose x64, arm64, universal, or all)"
        exit 1
        ;;
esac

ensure_rust_target() {
    local TGT="$1"
    if [ "$TGT" = "universal2-apple-darwin" ]; then
        ensure_rust_target "x86_64-apple-darwin"
        ensure_rust_target "aarch64-apple-darwin"
        return 0
    fi
    if command -v rustup &> /dev/null && ! rustup target list --installed | grep -qx "$TGT"; then
        echo "• Installing Rust target $TGT via rustup..."
        rustup target add "$TGT"
    fi
}

find_macos_sdk() {
    if [ -n "${SDKROOT:-}" ] && [ -d "$SDKROOT/System/Library/Frameworks" ]; then
        echo "$SDKROOT"
        return 0
    fi

    local -a search_dirs=(
        "$HOME/macos-sdk"
        "$HOME/.local/share/macos-sdk"
        "$HOME/.cache/macos-sdk"
        "$PROJECT_ROOT/sdk"
        "/opt/osxcross/target/SDK"
        "/usr/local/osxcross/target/SDK"
    )
    local -a candidates=()
    local dir sdk
    for dir in "${search_dirs[@]}"; do
        [ -d "$dir" ] || continue
        for sdk in "$dir"/MacOSX*.sdk; do
            if [ -d "$sdk/System/Library/Frameworks" ]; then
                candidates+=("$sdk")
            fi
        done
    done

    if [ "${#candidates[@]}" -eq 0 ]; then
        return 0
    fi

    printf '%s\n' "${candidates[@]}" | sort -V | tail -n 1
}

print_linux_macos_sdk_help() {
    echo "Linking macOS GUI frameworks (AppKit, Metal, CoreGraphics, Foundation, libobjc) from Linux"
    echo "requires an extracted MacOSX*.sdk directory containing System/Library/Frameworks."
    echo ""
    echo "Setup on Linux:"
    echo "  1. Extract Xcode's MacOSX.sdk or an archived MacOSX*.sdk.tar.xz into ~/macos-sdk/ (auto-detected):"
    echo "       mkdir -p ~/macos-sdk && tar -xf MacOSX*.sdk.tar.xz -C ~/macos-sdk"
    echo "     Or export an existing SDK location explicitly:"
    echo "       export SDKROOT=/path/to/MacOSX.sdk"
    echo "  2. Install target toolchains (if not already present):"
    echo "       cargo install cargo-zigbuild"
    echo "       rustup target add x86_64-apple-darwin aarch64-apple-darwin"
    echo ""
    echo "Alternative (when no MacOSX.sdk is extracted locally):"
    echo "  Build natively on macOS or via GitHub Actions (runs-on: macos-latest)."
}

preflight_cross_compile() {
    if ! command -v cargo-zigbuild &> /dev/null || ! command -v zig &> /dev/null; then
        echo "⚠️  Building macOS binaries from Linux requires 'cargo-zigbuild' + 'zig' (or run natively on macOS)."
        echo ""
        print_linux_macos_sdk_help
        exit 1
    fi

    if [ -n "${SDKROOT:-}" ] && [ ! -d "$SDKROOT/System/Library/Frameworks" ]; then
        echo "⚠️  SDKROOT is set to '$SDKROOT', which does not contain System/Library/Frameworks."
        echo ""
        print_linux_macos_sdk_help
        exit 1
    fi

    local MACOS_SDK
    MACOS_SDK="$(find_macos_sdk)"
    if [ -z "$MACOS_SDK" ]; then
        echo "⚠️  No macOS SDK (MacOSX*.sdk) found for Linux cross-compilation."
        echo ""
        print_linux_macos_sdk_help
        exit 1
    fi

    export SDKROOT="$MACOS_SDK"
    export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
    echo "• Using macOS SDK: $SDKROOT (MACOSX_DEPLOYMENT_TARGET=$MACOSX_DEPLOYMENT_TARGET)"
}

compile_darwin_binary() {
    local RUST_TARGET="$1"
    if [ "$IS_MACOS" = true ]; then
        export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
        ensure_rust_target "$RUST_TARGET"
        cargo build --release --manifest-path "$PROJECT_ROOT/rust/Cargo.toml" -p railbench-app --target "$RUST_TARGET"
    else
        if [ -z "${SDKROOT:-}" ] || [ ! -d "$SDKROOT/System/Library/Frameworks" ]; then
            preflight_cross_compile
        fi
        export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
        ensure_rust_target "$RUST_TARGET"
        cargo zigbuild --release --manifest-path "$PROJECT_ROOT/rust/Cargo.toml" -p railbench-app --target "$RUST_TARGET"
    fi
}

bundle_app_icon() {
    local RESOURCES_DIR="$1"
    local STAGE_DIR="$2"

    if [ -f "$PROJECT_ROOT/build/icon.icns" ]; then
        if [ ! -f "$PROJECT_ROOT/build/icon.png" ] || {
            [ "$PROJECT_ROOT/build/icon.icns" -nt "$PROJECT_ROOT/build/icon.png" ] &&
            { [ ! -f "$PROJECT_ROOT/build/icon.ico" ] || [ "$PROJECT_ROOT/build/icon.icns" -nt "$PROJECT_ROOT/build/icon.ico" ]; };
        }; then
            cp "$PROJECT_ROOT/build/icon.icns" "$RESOURCES_DIR/icon.icns"
            return 0
        fi
    fi

    if [ ! -f "$PROJECT_ROOT/build/icon.png" ] && [ ! -f "$PROJECT_ROOT/build/icon.ico" ]; then
        return 1
    fi

    if [ "$IS_MACOS" = true ] && [ -f "$PROJECT_ROOT/build/icon.png" ] && command -v sips &> /dev/null && command -v iconutil &> /dev/null; then
        local ICONSET_DIR="$STAGE_DIR/icon.iconset"
        mkdir -p "$ICONSET_DIR"
        sips -z 16 16     "$PROJECT_ROOT/build/icon.png" --out "$ICONSET_DIR/icon_16x16.png"      > /dev/null
        sips -z 32 32     "$PROJECT_ROOT/build/icon.png" --out "$ICONSET_DIR/icon_16x16@2x.png"   > /dev/null
        sips -z 32 32     "$PROJECT_ROOT/build/icon.png" --out "$ICONSET_DIR/icon_32x32.png"      > /dev/null
        sips -z 64 64     "$PROJECT_ROOT/build/icon.png" --out "$ICONSET_DIR/icon_32x32@2x.png"   > /dev/null
        sips -z 128 128   "$PROJECT_ROOT/build/icon.png" --out "$ICONSET_DIR/icon_128x128.png"    > /dev/null
        sips -z 256 256   "$PROJECT_ROOT/build/icon.png" --out "$ICONSET_DIR/icon_128x128@2x.png" > /dev/null
        sips -z 256 256   "$PROJECT_ROOT/build/icon.png" --out "$ICONSET_DIR/icon_256x256.png"    > /dev/null
        sips -z 512 512   "$PROJECT_ROOT/build/icon.png" --out "$ICONSET_DIR/icon_256x256@2x.png" > /dev/null
        sips -z 512 512   "$PROJECT_ROOT/build/icon.png" --out "$ICONSET_DIR/icon_512x512.png"    > /dev/null
        sips -z 1024 1024 "$PROJECT_ROOT/build/icon.png" --out "$ICONSET_DIR/icon_512x512@2x.png" > /dev/null
        iconutil -c icns "$ICONSET_DIR" -o "$RESOURCES_DIR/icon.icns"
        return 0
    elif command -v python3 &> /dev/null; then
        if python3 - "$PROJECT_ROOT/build/icon.ico" "$PROJECT_ROOT/build/icon.png" "$RESOURCES_DIR/icon.icns" <<'PYEOF'
import os
import struct
import sys

ico_path, png_path, out_path = sys.argv[1], sys.argv[2], sys.argv[3]
PNG_MAGIC = b"\x89PNG\r\n\x1a\n"
SIZE_TO_TAGS = {
    16: [b"icp4"],
    32: [b"icp5", b"ic11"],
    64: [b"icp6", b"ic12"],
    128: [b"ic07"],
    256: [b"ic08", b"ic13"],
    512: [b"ic09", b"ic14"],
    1024: [b"ic10"],
}

frames = {}  # size -> png_bytes

def add_png(data):
    if len(data) >= 24 and data[:8] == PNG_MAGIC and data[12:16] == b"IHDR":
        w, h = struct.unpack(">II", data[16:24])
        if w == h and w in SIZE_TO_TAGS:
            frames[w] = data

if os.path.isfile(ico_path):
    ico = open(ico_path, "rb").read()
    if len(ico) >= 6:
        reserved, ico_type, count = struct.unpack_from("<HHH", ico, 0)
        if reserved == 0 and ico_type == 1 and len(ico) >= 6 + count * 16:
            for i in range(count):
                _, _, _, _, _, _, size, offset = struct.unpack_from("<BBBBHHII", ico, 6 + i * 16)
                if offset + size <= len(ico):
                    add_png(ico[offset:offset + size])

if os.path.isfile(png_path):
    add_png(open(png_path, "rb").read())

if not frames:
    sys.exit(1)

chunks = []
for sz in sorted(frames):
    payload = frames[sz]
    for tag in SIZE_TO_TAGS[sz]:
        chunks.append(struct.pack(">4sI", tag, 8 + len(payload)) + payload)

body = b"".join(chunks)
with open(out_path, "wb") as f:
    f.write(struct.pack(">4sI", b"icns", 8 + len(body)) + body)
PYEOF
        then
            return 0
        fi
    elif command -v png2icns &> /dev/null && [ -f "$PROJECT_ROOT/build/icon.png" ]; then
        png2icns "$RESOURCES_DIR/icon.icns" "$PROJECT_ROOT/build/icon.png" > /dev/null
        return 0
    fi

    echo "⚠️  build/icon.icns not found (and no converter available); app bundle will use generic icon."
    return 1
}

sign_app_bundle() {
    local APP_BUNDLE="$1"
    if [ -n "$RCODESIGN_BIN" ]; then
        echo "• Code signing with rcodesign: $APP_BUNDLE"
        if [ -n "${APPLE_CERT_P12:-}" ] && [ -f "$APPLE_CERT_P12" ]; then
            if [ -n "${APPLE_CERT_PASSWORD:-}" ]; then
                local PW_FILE
                PW_FILE="$(umask 077 && mktemp)"
                printf '%s' "$APPLE_CERT_PASSWORD" > "$PW_FILE"
                local SIGN_RC=0
                "$RCODESIGN_BIN" sign --p12-file "$APPLE_CERT_P12" --p12-password-file "$PW_FILE" "$APP_BUNDLE" || SIGN_RC=$?
                rm -f "$PW_FILE"
                if [ "$SIGN_RC" -ne 0 ]; then
                    return "$SIGN_RC"
                fi
            else
                "$RCODESIGN_BIN" sign --p12-file "$APPLE_CERT_P12" "$APP_BUNDLE"
            fi
        else
            "$RCODESIGN_BIN" sign "$APP_BUNDLE"
        fi
    elif [ "$IS_MACOS" = true ]; then
        echo "• Code signing with native macOS codesign: $APP_BUNDLE"
        codesign --force --deep -s - "$APP_BUNDLE"
    else
        echo "⚠️  rcodesign not found; bundle remains unsigned (ad-hoc sign on macOS with 'codesign --force --deep -s -')."
    fi
}

create_app_bundle() {
    local TARGET_ARCH="$1" # x64 | arm64 | universal
    local STAGE_DIR="$PROJECT_ROOT/release/mac-stage-${TARGET_ARCH}"
    local APP_BUNDLE="$STAGE_DIR/${PRODUCT_NAME}.app"
    local BIN_DEST="$APP_BUNDLE/Contents/MacOS/railbench"

    rm -rf "$STAGE_DIR"
    mkdir -p "$APP_BUNDLE/Contents/MacOS" "$APP_BUNDLE/Contents/Resources"

    if [ "$TARGET_ARCH" = "x64" ]; then
        compile_darwin_binary "x86_64-apple-darwin"
        cp "$PROJECT_ROOT/rust/target/x86_64-apple-darwin/release/railbench-app" "$BIN_DEST"
    elif [ "$TARGET_ARCH" = "arm64" ]; then
        compile_darwin_binary "aarch64-apple-darwin"
        cp "$PROJECT_ROOT/rust/target/aarch64-apple-darwin/release/railbench-app" "$BIN_DEST"
    else
        if [ "$IS_MACOS" = false ]; then
            compile_darwin_binary "universal2-apple-darwin"
            cp "$PROJECT_ROOT/rust/target/universal2-apple-darwin/release/railbench-app" "$BIN_DEST"
        else
            compile_darwin_binary "x86_64-apple-darwin"
            compile_darwin_binary "aarch64-apple-darwin"
            lipo -create \
                "$PROJECT_ROOT/rust/target/x86_64-apple-darwin/release/railbench-app" \
                "$PROJECT_ROOT/rust/target/aarch64-apple-darwin/release/railbench-app" \
                -output "$BIN_DEST"
        fi
    fi
    chmod +x "$BIN_DEST"

    local ICON_PLIST_ENTRY=""
    if bundle_app_icon "$APP_BUNDLE/Contents/Resources" "$STAGE_DIR"; then
        ICON_PLIST_ENTRY="    <key>CFBundleIconFile</key>
    <string>icon.icns</string>"
    fi

    cat > "$APP_BUNDLE/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleExecutable</key>
    <string>railbench</string>
${ICON_PLIST_ENTRY:+${ICON_PLIST_ENTRY}
}    <key>CFBundleIdentifier</key>
    <string>io.github.Nicolaikurz.railbench</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>RAILbench</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${APP_VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${APP_VERSION}</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
EOF

    sign_app_bundle "$APP_BUNDLE"

    if [ "$WANT_DMG" = true ]; then
        local OUTPUT_DMG="$PROJECT_ROOT/release/railbench-${APP_VERSION}-mac-${TARGET_ARCH}.dmg"
        rm -f "$OUTPUT_DMG"
        mkdir -p "$PROJECT_ROOT/release"
        if [ "$IS_MACOS" = true ]; then
            local DMG_SRC="$STAGE_DIR/dmg-src"
            mkdir -p "$DMG_SRC"
            cp -R "$APP_BUNDLE" "$DMG_SRC/"
            ln -s /Applications "$DMG_SRC/Applications"
            hdiutil create -volname "$PRODUCT_NAME" -srcfolder "$DMG_SRC" -ov -format UDZO "$OUTPUT_DMG"
            echo "✓ Created DMG: $OUTPUT_DMG"
        else
            local ISO_MAKER=""
            command -v genisoimage &> /dev/null && ISO_MAKER="genisoimage"
            [ -z "$ISO_MAKER" ] && command -v mkisofs &> /dev/null && ISO_MAKER="mkisofs"
            if [ -n "$ISO_MAKER" ]; then
                local DMG_SRC="$STAGE_DIR/dmg-src"
                mkdir -p "$DMG_SRC"
                cp -a "$APP_BUNDLE" "$DMG_SRC/"
                ln -s /Applications "$DMG_SRC/Applications"
                "$ISO_MAKER" -V "$PRODUCT_NAME" -D -R -apple -no-pad -quiet -o "$OUTPUT_DMG" "$DMG_SRC"
                echo "✓ Created DMG: $OUTPUT_DMG"
            else
                echo "⚠️  genisoimage/mkisofs not found; skipping DMG on Linux."
            fi
        fi
    fi

    if [ "$WANT_ZIP" = true ]; then
        local OUTPUT_ZIP="$PROJECT_ROOT/release/railbench-${APP_VERSION}-mac-${TARGET_ARCH}.zip"
        rm -f "$OUTPUT_ZIP"
        mkdir -p "$PROJECT_ROOT/release"
        if command -v zip &> /dev/null; then
            (cd "$STAGE_DIR" && zip -qry "$OUTPUT_ZIP" "${PRODUCT_NAME}.app")
        elif command -v python3 &> /dev/null; then
            python3 -c "import shutil; shutil.make_archive('${PROJECT_ROOT}/release/railbench-${APP_VERSION}-mac-${TARGET_ARCH}', 'zip', '${STAGE_DIR}', '${PRODUCT_NAME}.app')"
        else
            echo "⚠️  No zip tool found; skipping ZIP."
        fi
        [ -f "$OUTPUT_ZIP" ] && echo "✓ Created ZIP: $OUTPUT_ZIP"
    fi

    rm -rf "$STAGE_DIR"
}

if [ "$IS_MACOS" = false ]; then
    preflight_cross_compile
fi

[ "$WANT_DMG" = true ] && archive_old_binaries "$PROJECT_ROOT/release" "*-mac-*.dmg"
[ "$WANT_ZIP" = true ] && archive_old_binaries "$PROJECT_ROOT/release" "*-mac-*.zip"

case "$ARCH" in
    x64) create_app_bundle "x64" ;;
    arm64) create_app_bundle "arm64" ;;
    universal) create_app_bundle "universal" ;;
    all)
        create_app_bundle "x64"
        create_app_bundle "arm64"
        ;;
esac

cleanup_build_artifacts "$PROJECT_ROOT"

echo ""
echo "=========================================================="
echo " macOS package build finished!"
echo " Output files in: release/"
echo "=========================================================="