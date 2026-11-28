#!/usr/bin/env bash
set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
cd "$PROJECT_ROOT"
source "$SCRIPT_DIR/release-cleanup.sh"
ensure_user_bin_paths

VERSION="$(resolve_railbench_version "$PROJECT_ROOT")"
RAW_TARGET="${1:-}"
HOST_OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
OS="$HOST_OS"
ARCH="$(normalize_linux_arch "$(uname -m)")"
EXE_EXT=""
TARGET_TRIPLE=""

case "$RAW_TARGET" in
    "") TARGET_TRIPLE="" ;;
    x64|x86_64)
        case "$HOST_OS" in
            mingw*|msys*|cygwin*|windows*) TARGET_TRIPLE="x86_64-pc-windows-msvc" ;;
            darwin*) TARGET_TRIPLE="x86_64-apple-darwin" ;;
            *) TARGET_TRIPLE="x86_64-unknown-linux-gnu" ;;
        esac
        ;;
    arm64|aarch64|arm)
        case "$HOST_OS" in
            mingw*|msys*|cygwin*|windows*) TARGET_TRIPLE="aarch64-pc-windows-msvc" ;;
            darwin*) TARGET_TRIPLE="aarch64-apple-darwin" ;;
            *) TARGET_TRIPLE="aarch64-unknown-linux-gnu" ;;
        esac
        ;;
    linux-x64) TARGET_TRIPLE="x86_64-unknown-linux-gnu" ;;
    linux-arm64) TARGET_TRIPLE="aarch64-unknown-linux-gnu" ;;
    win-x64) TARGET_TRIPLE="x86_64-pc-windows-msvc" ;;
    win-arm64) TARGET_TRIPLE="aarch64-pc-windows-msvc" ;;
    *) TARGET_TRIPLE="$RAW_TARGET" ;;
esac

if [ -n "$TARGET_TRIPLE" ]; then
    BIN_SRC="$PROJECT_ROOT/rust/target/$TARGET_TRIPLE/release/railbench-app"
    case "$TARGET_TRIPLE" in
        *windows*)
            OS="windows"
            EXE_EXT=".exe"
            BIN_SRC="${BIN_SRC}.exe"
            ;;
        *apple-darwin*) OS="darwin" ;;
        *linux*) OS="linux" ;;
    esac
    case "$TARGET_TRIPLE" in
        x86_64*) ARCH="x86_64" ;;
        aarch64*|arm64*) ARCH="aarch64" ;;
    esac
else
    case "$HOST_OS" in
        mingw*|msys*|cygwin*|windows*)
            OS="windows"
            EXE_EXT=".exe"
            ;;
    esac
    BIN_SRC="$PROJECT_ROOT/rust/target/release/railbench-app${EXE_EXT}"
fi

OUT_BIN="$PROJECT_ROOT/release/railbench-${VERSION}-native-${OS}-${ARCH}${EXE_EXT}"

echo "=== Building Native Rust RAILbench v${VERSION} (${OS}/${ARCH}) ==="

archive_old_binaries "$PROJECT_ROOT/release" "*-native-${OS}-${ARCH}*"

if [ "$OS" = "linux" ] && [ -n "$TARGET_TRIPLE" ]; then
    compile_linux_rust_binary "$PROJECT_ROOT" "$TARGET_TRIPLE" "$ARCH"
elif [ "$OS" = "windows" ] && [ -n "$TARGET_TRIPLE" ] && [[ ! "$HOST_OS" =~ ^(mingw|msys|cygwin|windows) ]]; then
    ensure_rust_target "$TARGET_TRIPLE"
    if command -v cargo-xwin &> /dev/null; then
        cargo xwin build --release --manifest-path "$PROJECT_ROOT/rust/Cargo.toml" -p railbench-app --target "$TARGET_TRIPLE"
    else
        echo "⚠️  Cross-compiling Windows target '$TARGET_TRIPLE' from $HOST_OS requires 'cargo-xwin' (cargo install cargo-xwin)."
        exit 1
    fi
else
    CARGO_ARGS=(build --release --manifest-path "$PROJECT_ROOT/rust/Cargo.toml" -p railbench-app)
    if [ -n "$TARGET_TRIPLE" ]; then
        ensure_rust_target "$TARGET_TRIPLE"
        CARGO_ARGS+=(--target "$TARGET_TRIPLE")
    fi
    cargo "${CARGO_ARGS[@]}"
fi

mkdir -p "$PROJECT_ROOT/release"
cp "$BIN_SRC" "$OUT_BIN"
if [ -z "$EXE_EXT" ]; then
    chmod +x "$OUT_BIN"
fi
if [ "$OS" = "linux" ]; then
    strip_linux_binary "$OUT_BIN" "$ARCH"
elif [ -z "$TARGET_TRIPLE" ] && command -v strip &> /dev/null; then
    case "$OS" in
        darwin*) strip -x "$OUT_BIN" || true ;;
        *) strip "$OUT_BIN" || true ;;
    esac
fi

SIZE="$(du -h "$OUT_BIN" | awk '{print $1}')"
echo ""
echo "==========================================="
echo " Native Rust release build complete!"
echo " Binary: $OUT_BIN ($SIZE)"
echo "==========================================="
