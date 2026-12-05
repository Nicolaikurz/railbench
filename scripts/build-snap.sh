#!/usr/bin/env bash
set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
cd "$PROJECT_ROOT"
source "$SCRIPT_DIR/release-cleanup.sh"
ensure_user_bin_paths

HOST_ARCH="$(normalize_linux_arch "$(uname -m)")"
VERSION="$(resolve_railbench_version "$PROJECT_ROOT")"

RAW_TARGET="${1:-}"
if [ -z "$RAW_TARGET" ]; then
    CROSS_ARCH="aarch64"
    HOST_SHORT="x64"
    if [ "$HOST_ARCH" = "aarch64" ]; then
        CROSS_ARCH="x86_64"
        HOST_SHORT="arm64"
    fi
    if has_linux_cross_compiler "$CROSS_ARCH"; then
        TARGET="all"
    else
        TARGET="$HOST_SHORT"
        NOTE_CROSS=1
    fi
else
    case "$RAW_TARGET" in
        x64|amd64|x86_64) TARGET="x64" ;;
        arm64|aarch64|arm) TARGET="arm64" ;;
        all) TARGET="all" ;;
        *)
            echo "Unknown architecture: $RAW_TARGET (choose x64, arm64, or all)"
            exit 1
            ;;
    esac
fi

if ! command -v snapcraft &> /dev/null; then
    echo "⚠️  snapcraft CLI is required to build Snap packages."
    echo "Install snapcraft: sudo snap install snapcraft --classic"
    exit 1
fi

check_snap_arch_prereqs() {
    local LINUX_ARCH="$1"
    if ! has_linux_cross_compiler "$LINUX_ARCH"; then
        print_linux_cross_compile_help "${LINUX_ARCH}-unknown-linux-gnu" "$LINUX_ARCH"
        exit 1
    fi
}

case "$TARGET" in
    x64) check_snap_arch_prereqs "x86_64" ;;
    arm64) check_snap_arch_prereqs "aarch64" ;;
    all)
        check_snap_arch_prereqs "x86_64"
        check_snap_arch_prereqs "aarch64"
        ;;
esac

echo "=== Building Native Rust Snap Package (RAILbench v${VERSION}) ==="
echo "Target Architecture: $TARGET"
if [ "${NOTE_CROSS:-0}" -eq 1 ]; then
    echo "• Defaulting to host architecture ($TARGET); install a Linux cross-compiler for 'all'."
fi

case "$TARGET" in
    x64) archive_old_binaries "$PROJECT_ROOT/release" "*_amd64.snap" ;;
    arm64) archive_old_binaries "$PROJECT_ROOT/release" "*_arm64.snap" ;;
    all) archive_old_binaries "$PROJECT_ROOT/release" "*.snap" ;;
esac

build_snap_arch() {
    local ARCH_LABEL="$1"     # amd64 | arm64
    local RUST_TARGET="$2"    # x86_64-unknown-linux-gnu | aarch64-unknown-linux-gnu
    local STAGE_DIR="$PROJECT_ROOT/release/snap-stage-${ARCH_LABEL}"

    echo ""
    echo "• Compiling Rust release binary ($RUST_TARGET)..."
    compile_linux_rust_binary "$PROJECT_ROOT" "$RUST_TARGET" "$ARCH_LABEL"

    rm -rf "$STAGE_DIR" "$PROJECT_ROOT/snap"
    mkdir -p "$STAGE_DIR/bin" "$STAGE_DIR/share/applications" "$STAGE_DIR/share/icons/hicolor/512x512/apps" "$PROJECT_ROOT/snap/gui"
    cp "$PROJECT_ROOT/rust/target/$RUST_TARGET/release/railbench-app" "$STAGE_DIR/bin/railbench"
    chmod +x "$STAGE_DIR/bin/railbench"
    strip_linux_binary "$STAGE_DIR/bin/railbench" "$ARCH_LABEL"

    local SNAP_ICON_LINE=""
    if [ -f "$PROJECT_ROOT/build/icon.png" ]; then
        cp "$PROJECT_ROOT/build/icon.png" "$STAGE_DIR/share/icons/hicolor/512x512/apps/railbench.png"
        cp "$PROJECT_ROOT/build/icon.png" "$PROJECT_ROOT/snap/gui/railbench.png"
        SNAP_ICON_LINE="icon: snap/gui/railbench.png"
    fi

    cat > "$PROJECT_ROOT/snap/gui/railbench.desktop" <<'EOF'
[Desktop Entry]
Name=Railbench
GenericName=Model Railway Track Planner
Comment=Design and simulate model railway layouts with authentic track geometries
Exec=railbench %U
Icon=${SNAP}/meta/gui/railbench.png
Type=Application
Terminal=false
Categories=Graphics;2DGraphics;Engineering;
StartupWMClass=io.github.Nicolaikurz.railbench
EOF
    cp "$PROJECT_ROOT/snap/gui/railbench.desktop" "$STAGE_DIR/share/applications/railbench.desktop"

    cat > "$PROJECT_ROOT/snap/snapcraft.yaml" <<EOF
name: railbench
base: core24
version: '${VERSION}'
summary: Native Rust Model Railway Track Planner
description: |
  Intuitive, hardware-accelerated 2D & 3D model railway CAD track planner,
  terrain editor, train cab simulator, and electrical traction voltage simulator.
${SNAP_ICON_LINE:+${SNAP_ICON_LINE}
}grade: stable
confinement: strict
platforms:
  ${ARCH_LABEL}:

apps:
  railbench:
    command: bin/railbench
    plugs:
      - desktop
      - desktop-legacy
      - wayland
      - x11
      - opengl
      - network
      - network-bind
      - home
      - removable-media

parts:
  railbench:
    plugin: dump
    source: release/snap-stage-${ARCH_LABEL}
EOF

    snapcraft pack --output "$PROJECT_ROOT/release/railbench_${VERSION}_${ARCH_LABEL}.snap"
    rm -rf "$STAGE_DIR" "$PROJECT_ROOT/snap"
}

case "$TARGET" in
    x64|amd64|x86_64) build_snap_arch "amd64" "x86_64-unknown-linux-gnu" ;;
    arm64|aarch64) build_snap_arch "arm64" "aarch64-unknown-linux-gnu" ;;
    all)
        build_snap_arch "amd64" "x86_64-unknown-linux-gnu"
        build_snap_arch "arm64" "aarch64-unknown-linux-gnu"
        ;;
    *)
        echo "Unknown architecture: $TARGET (choose x64, arm64, or all)"
        exit 1
        ;;
esac

cleanup_build_artifacts "$PROJECT_ROOT"

echo ""
echo "==========================================="
echo " Snap build complete!"
echo " Output files in: release/"
echo "==========================================="
