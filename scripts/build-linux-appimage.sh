#!/usr/bin/env bash
set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
cd "$PROJECT_ROOT"
source "$SCRIPT_DIR/release-cleanup.sh"
ensure_user_bin_paths

HOST_ARCH="$(normalize_linux_arch "$(uname -m)")"
RAW_ARCH="${1:-all}"
case "$RAW_ARCH" in
    x64|x86_64) ARCH="x64" ;;
    arm64|aarch64|arm) ARCH="arm64" ;;
    all) ARCH="all" ;;
    *)
        echo "Unknown architecture: $RAW_ARCH (choose x64, arm64, or all)"
        exit 1
        ;;
esac
VERSION="$(resolve_railbench_version "$PROJECT_ROOT")"

preflight_appimage_compilers() {
    case "$ARCH" in
        x64)
            if ! has_linux_cross_compiler "x86_64"; then
                print_linux_cross_compile_help "x86_64-unknown-linux-gnu" "x86_64"
                exit 1
            fi
            ;;
        arm64)
            if ! has_linux_cross_compiler "aarch64"; then
                print_linux_cross_compile_help "aarch64-unknown-linux-gnu" "aarch64"
                exit 1
            fi
            ;;
        all)
            if ! has_linux_cross_compiler "x86_64"; then
                print_linux_cross_compile_help "x86_64-unknown-linux-gnu" "x86_64"
                exit 1
            fi
            if ! has_linux_cross_compiler "aarch64"; then
                print_linux_cross_compile_help "aarch64-unknown-linux-gnu" "aarch64"
                exit 1
            fi
            ;;
    esac
}

preflight_appimage_compilers

find_appimagetool() {
    if [ -n "${APPIMAGETOOL:-}" ] && [ -x "$APPIMAGETOOL" ]; then
        echo "$APPIMAGETOOL"
    elif command -v appimagetool &> /dev/null; then
        command -v appimagetool
    elif [ -x "$HOME/.local/bin/appimagetool" ]; then
        echo "$HOME/.local/bin/appimagetool"
    elif [ -x "$HOME/.local/bin/appimagetool-${HOST_ARCH}.AppImage" ]; then
        echo "$HOME/.local/bin/appimagetool-${HOST_ARCH}.AppImage"
    elif [ -x "$HOME/.local/bin/appimagetool-x86_64.AppImage" ]; then
        echo "$HOME/.local/bin/appimagetool-x86_64.AppImage"
    else
        echo ""
    fi
}

verify_download_sha256() {
    local FILE="$1"
    local EXPECTED="$2"
    local ACTUAL=""
    if command -v sha256sum &> /dev/null; then
        ACTUAL="$(sha256sum "$FILE" | awk '{print $1}')"
    elif command -v shasum &> /dev/null; then
        ACTUAL="$(shasum -a 256 "$FILE" | awk '{print $1}')"
    else
        echo "⚠️  Cannot verify SHA-256 checksum (no sha256sum or shasum found)." >&2
        return 1
    fi
    if [ "$(printf '%s' "$ACTUAL" | tr '[:upper:]' '[:lower:]')" != "$(printf '%s' "$EXPECTED" | tr '[:upper:]' '[:lower:]')" ]; then
        echo "❌ SHA-256 checksum mismatch for $FILE!" >&2
        echo "   Expected: $EXPECTED" >&2
        echo "   Actual:   $ACTUAL" >&2
        return 1
    fi
    return 0
}

resolve_appimage_runtime() {
    local APPIMAGE_ARCH="$1" # x86_64 | aarch64
    if [ -n "${APPIMAGE_RUNTIME_FILE:-}" ] && [ -f "$APPIMAGE_RUNTIME_FILE" ]; then
        echo "$APPIMAGE_RUNTIME_FILE"
        return 0
    fi
    if [ "$HOST_ARCH" = "$APPIMAGE_ARCH" ]; then
        echo ""
        return 0
    fi

    local CACHE_RUNTIME="$HOME/.local/share/appimage/runtime-${APPIMAGE_ARCH}"
    local BIN_RUNTIME="$HOME/.local/bin/runtime-${APPIMAGE_ARCH}"
    if [ -f "$CACHE_RUNTIME" ]; then
        echo "$CACHE_RUNTIME"
        return 0
    fi
    if [ -f "$BIN_RUNTIME" ]; then
        echo "$BIN_RUNTIME"
        return 0
    fi

    local RUNTIME_URL="https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-${APPIMAGE_ARCH}"
    local EXPECTED_SHA="${APPIMAGE_RUNTIME_SHA256:-}"
    if [ -z "$EXPECTED_SHA" ] && [ "${APPIMAGE_ALLOW_UNVERIFIED_DOWNLOAD:-0}" != "1" ]; then
        echo "⚠️  Refusing to auto-download unverified AppImage runtime-${APPIMAGE_ARCH} from mutable 'continuous' release." >&2
        echo "   Provide APPIMAGE_RUNTIME_SHA256=<sha256> or install a verified runtime manually:" >&2
        echo "     mkdir -p ~/.local/share/appimage" >&2
        echo "     curl -fsSL -o ~/.local/share/appimage/runtime-${APPIMAGE_ARCH} $RUNTIME_URL" >&2
        echo "     # Verify checksum, then: chmod +x ~/.local/share/appimage/runtime-${APPIMAGE_ARCH}" >&2
        echo "   (Or set APPIMAGE_ALLOW_UNVERIFIED_DOWNLOAD=1 to bypass checksum verification.)" >&2
        return 1
    fi
    if [ -z "$EXPECTED_SHA" ]; then
        echo "⚠️  Warning: downloading runtime-${APPIMAGE_ARCH} without SHA-256 verification (APPIMAGE_ALLOW_UNVERIFIED_DOWNLOAD=1)." >&2
    fi

    local RUNTIME_TMP="${CACHE_RUNTIME}.tmp.$$"
    echo "• Downloading AppImage ${APPIMAGE_ARCH} runtime to $CACHE_RUNTIME..." >&2
    mkdir -p "$(dirname "$CACHE_RUNTIME")"
    local DL_OK=0
    if command -v curl &> /dev/null; then
        if curl -fsSL -o "$RUNTIME_TMP" "$RUNTIME_URL"; then
            DL_OK=1
        fi
    elif command -v wget &> /dev/null; then
        if wget -qO "$RUNTIME_TMP" "$RUNTIME_URL"; then
            DL_OK=1
        fi
    fi
    if [ "$DL_OK" -eq 1 ] && [ -s "$RUNTIME_TMP" ]; then
        if [ -n "$EXPECTED_SHA" ] && ! verify_download_sha256 "$RUNTIME_TMP" "$EXPECTED_SHA"; then
            rm -f "$RUNTIME_TMP"
            return 1
        fi
        chmod +x "$RUNTIME_TMP"
        mv "$RUNTIME_TMP" "$CACHE_RUNTIME"
        echo "✓ Downloaded runtime-${APPIMAGE_ARCH} -> $CACHE_RUNTIME" >&2
        echo "$CACHE_RUNTIME"
        return 0
    fi

    rm -f "$RUNTIME_TMP"
    echo "⚠️  Cross-building a ${APPIMAGE_ARCH} AppImage on ${HOST_ARCH} requires type2 runtime-${APPIMAGE_ARCH}." >&2
    echo "   Download it manually and re-run:" >&2
    echo "     mkdir -p ~/.local/share/appimage" >&2
    echo "     curl -fsSL -o ~/.local/share/appimage/runtime-${APPIMAGE_ARCH} $RUNTIME_URL" >&2
    echo "     chmod +x ~/.local/share/appimage/runtime-${APPIMAGE_ARCH}" >&2
    return 1
}

APPIMAGETOOL_BIN="$(find_appimagetool)"
if [ -z "$APPIMAGETOOL_BIN" ]; then
    APPIMAGETOOL_URL="https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-${HOST_ARCH}.AppImage"
    APPIMAGETOOL_DEST="$HOME/.local/bin/appimagetool"
    EXPECTED_TOOL_SHA="${APPIMAGETOOL_SHA256:-}"
    if [ -z "$EXPECTED_TOOL_SHA" ] && [ "${APPIMAGE_ALLOW_UNVERIFIED_DOWNLOAD:-0}" != "1" ]; then
        echo "⚠️  appimagetool not found, and refusing to auto-download an unverified binary from mutable 'continuous' release."
        echo "   Provide APPIMAGETOOL_SHA256=<sha256> or install appimagetool manually:"
        echo "     curl -fsSL -o ~/.local/bin/appimagetool $APPIMAGETOOL_URL"
        echo "     # Verify checksum, then: chmod +x ~/.local/bin/appimagetool"
        echo "   (Or set APPIMAGE_ALLOW_UNVERIFIED_DOWNLOAD=1 to bypass checksum verification.)"
        exit 1
    fi
    if [ -z "$EXPECTED_TOOL_SHA" ]; then
        echo "⚠️  Warning: downloading appimagetool without SHA-256 verification (APPIMAGE_ALLOW_UNVERIFIED_DOWNLOAD=1)."
    fi
    APPIMAGETOOL_TMP="${APPIMAGETOOL_DEST}.tmp.$$"
    echo "• appimagetool not found — downloading to $APPIMAGETOOL_DEST..."
    mkdir -p "$HOME/.local/bin"
    DL_OK=0
    if command -v curl &> /dev/null; then
        if curl -fsSL -o "$APPIMAGETOOL_TMP" "$APPIMAGETOOL_URL"; then
            DL_OK=1
        fi
    elif command -v wget &> /dev/null; then
        if wget -qO "$APPIMAGETOOL_TMP" "$APPIMAGETOOL_URL"; then
            DL_OK=1
        fi
    fi
    if [ "$DL_OK" -eq 1 ] && [ -s "$APPIMAGETOOL_TMP" ]; then
        if [ -n "$EXPECTED_TOOL_SHA" ] && ! verify_download_sha256 "$APPIMAGETOOL_TMP" "$EXPECTED_TOOL_SHA"; then
            rm -f "$APPIMAGETOOL_TMP"
            exit 1
        fi
        chmod +x "$APPIMAGETOOL_TMP"
        mv "$APPIMAGETOOL_TMP" "$APPIMAGETOOL_DEST"
        APPIMAGETOOL_BIN="$APPIMAGETOOL_DEST"
        echo "✓ Downloaded appimagetool -> $APPIMAGETOOL_BIN"
    else
        rm -f "$APPIMAGETOOL_TMP"
        echo "⚠️  appimagetool not found and automatic download failed."
        echo ""
        echo "Download appimagetool and place it on your PATH (or ~/.local/bin/appimagetool):"
        echo "  curl -fsSL -o ~/.local/bin/appimagetool $APPIMAGETOOL_URL"
        echo "  chmod +x ~/.local/bin/appimagetool"
        exit 1
    fi
fi

echo "=== Building Native Rust Linux AppImage (RAILbench v${VERSION}) ==="
echo "Target Architecture : $ARCH"
echo "appimagetool        : $APPIMAGETOOL_BIN"

case "$ARCH" in
    x64) archive_old_binaries "$PROJECT_ROOT/release" "*-x64.AppImage" ;;
    arm64) archive_old_binaries "$PROJECT_ROOT/release" "*-arm64.AppImage" ;;
    all) archive_old_binaries "$PROJECT_ROOT/release" "*.AppImage" ;;
esac

build_appimage_arch() {
    local ARCH_LABEL="$1"     # x64 | arm64
    local RUST_TARGET="$2"    # x86_64-unknown-linux-gnu | aarch64-unknown-linux-gnu
    local APPIMAGE_ARCH="$3"  # x86_64 | aarch64
    local APPDIR="$PROJECT_ROOT/release/AppDir-${ARCH_LABEL}"
    local OUT_APPIMAGE="$PROJECT_ROOT/release/railbench-${VERSION}-${ARCH_LABEL}.AppImage"

    local RUNTIME_FILE
    RUNTIME_FILE="$(resolve_appimage_runtime "$APPIMAGE_ARCH")"

    echo ""
    echo "• Compiling Rust release binary ($RUST_TARGET)..."
    compile_linux_rust_binary "$PROJECT_ROOT" "$RUST_TARGET" "$APPIMAGE_ARCH"
    local BIN_PATH="$PROJECT_ROOT/rust/target/$RUST_TARGET/release/railbench-app"

    rm -rf "$APPDIR"
    mkdir -p \
        "$APPDIR/usr/bin" \
        "$APPDIR/usr/share/applications" \
        "$APPDIR/usr/share/icons/hicolor/512x512/apps"

    cp "$BIN_PATH" "$APPDIR/usr/bin/railbench"
    chmod +x "$APPDIR/usr/bin/railbench"
    strip_linux_binary "$APPDIR/usr/bin/railbench" "$APPIMAGE_ARCH"
    verify_linux_glibc_max "$APPDIR/usr/bin/railbench" "${RAILBENCH_APPIMAGE_MAX_GLIBC:-2.38}"

    cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/railbench" "$@"
EOF
    chmod +x "$APPDIR/AppRun"

    cat > "$APPDIR/railbench.desktop" <<'EOF'
[Desktop Entry]
Name=Railbench
GenericName=Model Railway Track Planner
Comment=Design and simulate model railway layouts with authentic track geometries
Exec=railbench %U
Icon=railbench
Type=Application
Terminal=false
Categories=Graphics;2DGraphics;Engineering;
StartupWMClass=io.github.Nicolaikurz.railbench
EOF
    cp "$APPDIR/railbench.desktop" "$APPDIR/usr/share/applications/railbench.desktop"

    if [ -f "$PROJECT_ROOT/build/icon.png" ]; then
        cp "$PROJECT_ROOT/build/icon.png" "$APPDIR/railbench.png"
        ln -sf railbench.png "$APPDIR/.DirIcon"
        cp "$PROJECT_ROOT/build/icon.png" "$APPDIR/usr/share/icons/hicolor/512x512/apps/railbench.png"
    fi

    echo "• Packaging AppImage ($APPIMAGE_ARCH) -> $OUT_APPIMAGE"
    mkdir -p "$PROJECT_ROOT/release"
    local -a TOOL_ARGS=()
    if [ -n "$RUNTIME_FILE" ]; then
        echo "  Using target runtime: $RUNTIME_FILE"
        TOOL_ARGS+=(--runtime-file "$RUNTIME_FILE")
    fi
    ARCH="$APPIMAGE_ARCH" APPIMAGE_EXTRACT_AND_RUN=1 "$APPIMAGETOOL_BIN" "${TOOL_ARGS[@]}" "$APPDIR" "$OUT_APPIMAGE"
    chmod +x "$OUT_APPIMAGE"
    rm -rf "$APPDIR"

    local SIZE
    SIZE="$(du -h "$OUT_APPIMAGE" | awk '{print $1}')"
    echo "✓ Created AppImage: $OUT_APPIMAGE ($SIZE)"
}

case "$ARCH" in
    x64)
        build_appimage_arch "x64" "x86_64-unknown-linux-gnu" "x86_64"
        ;;
    arm64)
        build_appimage_arch "arm64" "aarch64-unknown-linux-gnu" "aarch64"
        ;;
    all)
        build_appimage_arch "x64" "x86_64-unknown-linux-gnu" "x86_64"
        build_appimage_arch "arm64" "aarch64-unknown-linux-gnu" "aarch64"
        ;;
esac

cleanup_build_artifacts "$PROJECT_ROOT"

echo ""
echo "==========================================="
echo " Linux AppImage build complete!"
echo " AppImages located in: release/"
echo "==========================================="
