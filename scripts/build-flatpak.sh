#!/usr/bin/env bash
set -e

export VIPS_WARNING=0

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
REPO_DIR="$PROJECT_ROOT/release/flatpak-repo"
source "$SCRIPT_DIR/release-cleanup.sh"
ensure_user_bin_paths

HOST_ARCH="$(normalize_linux_arch "$(uname -m)")"
VERSION="$(resolve_railbench_version "$PROJECT_ROOT")"

has_qemu_binfmt() {
    local FLATPAK_ARCH="$1"
    [ "$HOST_ARCH" = "$FLATPAK_ARCH" ] && return 0
    ls /proc/sys/fs/binfmt_misc/*qemu*"$FLATPAK_ARCH"* /proc/sys/fs/binfmt_misc/qemu-"$FLATPAK_ARCH"* &> /dev/null
}

RAW_TARGET="${1:-}"
if [ -z "$RAW_TARGET" ]; then
    CROSS_ARCH="aarch64"
    HOST_SHORT="x64"
    if [ "$HOST_ARCH" = "aarch64" ]; then
        CROSS_ARCH="x86_64"
        HOST_SHORT="arm64"
    fi
    if has_linux_cross_compiler "$CROSS_ARCH" && has_qemu_binfmt "$CROSS_ARCH"; then
        TARGET="all"
    else
        TARGET="$HOST_SHORT"
        NOTE_CROSS=1
    fi
else
    case "$RAW_TARGET" in
        x64|x86_64) TARGET="x64" ;;
        arm64|aarch64|arm) TARGET="arm64" ;;
        all) TARGET="all" ;;
        *)
            echo "Unknown architecture: $RAW_TARGET (choose x64, arm64, or all)"
            exit 1
            ;;
    esac
fi

echo "=== 1. Checking Flatpak tools & cross-build prerequisites ==="
if ! command -v flatpak-builder &> /dev/null; then
    echo "⚠️  flatpak-builder is not installed."
    echo ""
    echo "To install flatpak-builder:"
    echo "  • Arch Linux / Manjaro: sudo pacman -S flatpak-builder"
    echo "  • Ubuntu / Debian:      sudo apt install flatpak-builder"
    echo "  • Fedora:               sudo dnf install flatpak-builder"
    exit 1
fi

check_flatpak_arch_prereqs() {
    local FLATPAK_ARCH="$1"
    local RUST_TARGET="${FLATPAK_ARCH}-unknown-linux-gnu"
    if ! has_linux_cross_compiler "$FLATPAK_ARCH"; then
        print_linux_cross_compile_help "$RUST_TARGET" "$FLATPAK_ARCH"
        exit 1
    fi
    if ! has_qemu_binfmt "$FLATPAK_ARCH"; then
        echo "⚠️  Cross-building Flatpak for $FLATPAK_ARCH on $HOST_ARCH requires QEMU user-mode binfmt."
        echo ""
        echo "Install QEMU binfmt:"
        echo "  • Arch Linux / Manjaro: sudo pacman -S qemu-user-static qemu-user-static-binfmt"
        echo "  • Ubuntu / Debian:      sudo apt install qemu-user-static binfmt-support"
        echo "  • Fedora:               sudo dnf install qemu-user-static"
        exit 1
    fi
}

case "$TARGET" in
    x64) check_flatpak_arch_prereqs "x86_64" ;;
    arm64) check_flatpak_arch_prereqs "aarch64" ;;
    all)
        check_flatpak_arch_prereqs "x86_64"
        check_flatpak_arch_prereqs "aarch64"
        ;;
esac

if [ "${NOTE_CROSS:-0}" -eq 1 ]; then
    echo "• Defaulting to host architecture ($TARGET); install a Linux cross-compiler + qemu-${CROSS_ARCH} binfmt for 'all'."
fi

case "$TARGET" in
    x64) archive_old_binaries "$PROJECT_ROOT/release" "*-x86_64.flatpak" ;;
    arm64) archive_old_binaries "$PROJECT_ROOT/release" "*-aarch64.flatpak" ;;
    all) archive_old_binaries "$PROJECT_ROOT/release" "*.flatpak" ;;
esac

flatpak --user remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.repo || true
mkdir -p "$REPO_DIR"

build_arch() {
    local RUST_TARGET="$1"  # x86_64-unknown-linux-gnu | aarch64-unknown-linux-gnu
    local FLATPAK_ARCH="$2" # x86_64 | aarch64
    local STAGE_DIR="$PROJECT_ROOT/release/flatpak-stage-$FLATPAK_ARCH"
    local BUILD_DIR="$PROJECT_ROOT/build-flatpak-$FLATPAK_ARCH"
    local OUTPUT_BUNDLE="$PROJECT_ROOT/release/railbench-${VERSION}-${FLATPAK_ARCH}.flatpak"

    echo ""
    echo "==========================================="
    echo " Building Native Rust Flatpak for $FLATPAK_ARCH ($RUST_TARGET)"
    echo "==========================================="

    echo "=== 2. Building Rust release binary ($RUST_TARGET) ==="
    cd "$PROJECT_ROOT"
    compile_linux_rust_binary "$PROJECT_ROOT" "$RUST_TARGET" "$FLATPAK_ARCH"

    rm -rf "$STAGE_DIR"
    mkdir -p "$STAGE_DIR"
    cp "$PROJECT_ROOT/rust/target/$RUST_TARGET/release/railbench-app" "$STAGE_DIR/railbench"
    chmod +x "$STAGE_DIR/railbench"
    strip_linux_binary "$STAGE_DIR/railbench" "$FLATPAK_ARCH"
    verify_linux_glibc_max "$STAGE_DIR/railbench" "${RAILBENCH_FLATPAK_MAX_GLIBC:-2.38}"

    echo ""
    echo "=== 3. Ensuring Freedesktop Flatpak runtime ($FLATPAK_ARCH) is present ==="
    flatpak --user install -y --arch="$FLATPAK_ARCH" flathub \
        "org.freedesktop.Platform/$FLATPAK_ARCH/24.08" \
        "org.freedesktop.Sdk/$FLATPAK_ARCH/24.08" || true

    echo ""
    echo "=== 4. Building Flatpak package ($FLATPAK_ARCH) ==="
    if [ -f "$PROJECT_ROOT/build/icon.png" ] && ! cmp -s "$PROJECT_ROOT/build/icon.png" "$PROJECT_ROOT/packaging/flatpak/icon.png"; then
        cp "$PROJECT_ROOT/build/icon.png" "$PROJECT_ROOT/packaging/flatpak/icon.png"
    fi
    mkdir -p "$BUILD_DIR"
    cd "$PROJECT_ROOT/packaging/flatpak"

    flatpak-builder --force-clean \
        --arch="$FLATPAK_ARCH" \
        --repo="$REPO_DIR" \
        "$BUILD_DIR" \
        io.github.Nicolaikurz.railbench.yml

    echo ""
    echo "=== 5. Creating Standalone Flatpak Bundle ($FLATPAK_ARCH) ==="
    flatpak build-bundle --arch="$FLATPAK_ARCH" "$REPO_DIR" "$OUTPUT_BUNDLE" io.github.Nicolaikurz.railbench

    echo ""
    echo "✅ Flatpak ($FLATPAK_ARCH) ready: $OUTPUT_BUNDLE"
}

case "$TARGET" in
    x64|x86_64)
        build_arch "x86_64-unknown-linux-gnu" "x86_64"
        ;;
    arm64|aarch64)
        build_arch "aarch64-unknown-linux-gnu" "aarch64"
        ;;
    all)
        build_arch "x86_64-unknown-linux-gnu" "x86_64"
        build_arch "aarch64-unknown-linux-gnu" "aarch64"
        ;;
    *)
        echo "Unknown architecture: $TARGET (choose x64, arm64, or all)"
        exit 1
        ;;
esac

cleanup_build_artifacts "$PROJECT_ROOT"

echo ""
echo "==========================================="
echo " Flatpak build complete!"
echo " Bundles located in: $PROJECT_ROOT/release/"
echo " To install: flatpak install --user release/railbench-${VERSION}-<arch>.flatpak"
echo " To run:     flatpak run io.github.Nicolaikurz.railbench"
echo "==========================================="
