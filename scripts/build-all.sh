#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
cd "$PROJECT_ROOT"

source "$SCRIPT_DIR/release-cleanup.sh"
ensure_user_bin_paths

VERSION="$(resolve_railbench_version "$PROJECT_ROOT")"
HOST_OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
HOST_ARCH="$(normalize_linux_arch "$(uname -m)")"

# Defaults
ARCH="all"
MACOS_FORMAT="both"
RUN_TESTS=false
CONTINUE_ON_ERROR=false
DRY_RUN=false

SEL_ANY=false
DO_APPIMAGE=false
DO_FLATPAK=false
DO_SNAP=false
DO_NATIVE=false
DO_WINDOWS=false
DO_MACOS=false

usage() {
    cat <<EOF
RAILbench Multi-Platform Release Builder (v${VERSION})

Usage:
  ./scripts/build-all.sh [OPTIONS]

Platform Selection (default: all release targets):
  --all                 Build AppImage, Flatpak, Snap, Windows Portable, and macOS
  --linux               Build all Linux packages (AppImage, Flatpak, Snap)
  --appimage            Build Linux AppImage (scripts/build-linux-appimage.sh)
  --flatpak             Build Linux Flatpak  (scripts/build-flatpak.sh)
  --snap                Build Linux Snap     (scripts/build-snap.sh)
  --native              Build native binary  (scripts/build-rust-native.sh)
  --windows             Build Windows ZIP    (scripts/build-windows-portable.sh)
  --macos               Build macOS DMG/ZIP  (scripts/build-macos.sh)

Build Options:
  --arch <x64|arm64|all>      Target architecture (default: all)
  --macos-format <dmg|zip|both>
                              macOS package format (default: both)
  --test                      Run 'cargo test --workspace' before building
  -k, --continue-on-error     Continue remaining platforms if one fails
  --dry-run                   Show commands without running them
  -h, --help                  Show this help message

Examples:
  ./scripts/build-all.sh                          # Build all platforms (x64 + arm64)
  ./scripts/build-all.sh --continue-on-error      # Build all, skip/report missing toolchains
  ./scripts/build-all.sh --linux --windows        # Build Linux packages + Windows ZIP
  ./scripts/build-all.sh --appimage --arch x64    # Build Linux x64 AppImage only
  ./scripts/build-all.sh --test --all             # Run tests, then build all platforms
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        --all)
            SEL_ANY=true
            DO_APPIMAGE=true
            DO_FLATPAK=true
            DO_SNAP=true
            DO_WINDOWS=true
            DO_MACOS=true
            ;;
        --linux)
            SEL_ANY=true
            DO_APPIMAGE=true
            DO_FLATPAK=true
            DO_SNAP=true
            ;;
        --appimage) SEL_ANY=true; DO_APPIMAGE=true ;;
        --flatpak)  SEL_ANY=true; DO_FLATPAK=true ;;
        --snap)     SEL_ANY=true; DO_SNAP=true ;;
        --native)   SEL_ANY=true; DO_NATIVE=true ;;
        --windows)  SEL_ANY=true; DO_WINDOWS=true ;;
        --macos)    SEL_ANY=true; DO_MACOS=true ;;
        --arch)
            shift
            [ $# -gt 0 ] || { echo "Missing value for --arch" >&2; exit 1; }
            case "$1" in
                x64|x86_64|amd64) ARCH="x64" ;;
                arm64|aarch64|arm) ARCH="arm64" ;;
                all) ARCH="all" ;;
                *) echo "Unknown architecture: $1 (choose x64, arm64, or all)" >&2; exit 1 ;;
            esac
            ;;
        --macos-format)
            shift
            [ $# -gt 0 ] || { echo "Missing value for --macos-format" >&2; exit 1; }
            case "$1" in
                dmg|zip|both) MACOS_FORMAT="$1" ;;
                *) echo "Unknown macOS format: $1 (choose dmg, zip, or both)" >&2; exit 1 ;;
            esac
            ;;
        --test) RUN_TESTS=true ;;
        -k|--continue-on-error) CONTINUE_ON_ERROR=true ;;
        --dry-run) DRY_RUN=true ;;
        -h|--help) usage; exit 0 ;;
        *)
            echo "Unknown option: $1" >&2
            echo "Run './scripts/build-all.sh --help' for usage." >&2
            exit 1
            ;;
    esac
    shift
done

if [ "$SEL_ANY" = false ]; then
    DO_APPIMAGE=true
    DO_FLATPAK=true
    DO_SNAP=true
    DO_WINDOWS=true
    DO_MACOS=true
fi

echo "==================================================================="
echo "  RAILbench Multi-Platform Build  (v${VERSION})"
echo "  Host         : ${HOST_OS} (${HOST_ARCH})"
echo "  Architecture : ${ARCH}"
echo "  Continue err : ${CONTINUE_ON_ERROR}"
echo "==================================================================="

declare -a STEP_NAMES=()
declare -a STEP_STATUS=()
declare -a STEP_TIMES=()
FAILED_COUNT=0

run_step() {
    local label="$1"
    shift
    local start_ts end_ts dur rc

    echo ""
    echo "-------------------------------------------------------------------"
    echo "▶ ${label}"
    echo "  Command: $*"
    echo "-------------------------------------------------------------------"

    if [ "$DRY_RUN" = true ]; then
        STEP_NAMES+=("$label")
        STEP_STATUS+=("DRY-RUN")
        STEP_TIMES+=("0s")
        return 0
    fi

    start_ts="$(date +%s)"
    set +e
    "$@"
    rc=$?
    set -e
    end_ts="$(date +%s)"
    dur="$((end_ts - start_ts))s"

    STEP_NAMES+=("$label")
    STEP_TIMES+=("$dur")
    if [ "$rc" -eq 0 ]; then
        STEP_STATUS+=("OK")
        echo "✓ ${label} finished in ${dur}"
    else
        STEP_STATUS+=("FAILED (exit $rc)")
        FAILED_COUNT=$((FAILED_COUNT + 1))
        echo "✗ ${label} failed with exit code ${rc} after ${dur}" >&2
        if [ "$CONTINUE_ON_ERROR" = false ]; then
            print_summary
            exit "$rc"
        fi
    fi
}

skip_step() {
    local label="$1"
    local reason="$2"
    echo ""
    echo "⏭  Skipping ${label}: ${reason}"
    STEP_NAMES+=("$label")
    STEP_STATUS+=("SKIPPED (${reason})")
    STEP_TIMES+=("0s")
}

print_summary() {
    echo ""
    echo "==================================================================="
    echo "  Build Summary (RAILbench v${VERSION})"
    echo "==================================================================="
    local i
    for i in "${!STEP_NAMES[@]}"; do
        printf "  %-28s %-26s %s\n" "${STEP_NAMES[$i]}" "${STEP_STATUS[$i]}" "${STEP_TIMES[$i]}"
    done
    if [ "$DRY_RUN" = false ] && [ -d "$PROJECT_ROOT/release" ]; then
        echo ""
        echo "  Artifacts in release/:"
        ls -lh "$PROJECT_ROOT/release" | grep -v '^total ' | grep -v ' old$' | sed 's/^/    /' || true
    fi
    echo "==================================================================="
}

if [ "$RUN_TESTS" = true ]; then
    run_step "Workspace Tests" cargo test --manifest-path "$PROJECT_ROOT/rust/Cargo.toml" --workspace
fi

if [ "$DO_NATIVE" = true ]; then
    if [ "$ARCH" = "all" ]; then
        run_step "Native Rust Binary (host)" "$SCRIPT_DIR/build-rust-native.sh"
    else
        run_step "Native Rust Binary ($ARCH)" "$SCRIPT_DIR/build-rust-native.sh" "$ARCH"
    fi
fi

if [ "$DO_APPIMAGE" = true ]; then
    if [ "$HOST_OS" != "linux" ]; then
        skip_step "Linux AppImage ($ARCH)" "requires Linux host"
    else
        run_step "Linux AppImage ($ARCH)" "$SCRIPT_DIR/build-linux-appimage.sh" "$ARCH"
    fi
fi

if [ "$DO_FLATPAK" = true ]; then
    if [ "$HOST_OS" != "linux" ]; then
        skip_step "Linux Flatpak ($ARCH)" "requires Linux host"
    elif [ "$DRY_RUN" = false ] && ! command -v flatpak-builder >/dev/null 2>&1; then
        skip_step "Linux Flatpak ($ARCH)" "flatpak-builder not installed"
    else
        if [ "$ARCH" = "all" ]; then
            run_step "Linux Flatpak (auto/all)" "$SCRIPT_DIR/build-flatpak.sh"
        else
            run_step "Linux Flatpak ($ARCH)" "$SCRIPT_DIR/build-flatpak.sh" "$ARCH"
        fi
    fi
fi

if [ "$DO_SNAP" = true ]; then
    if [ "$HOST_OS" != "linux" ]; then
        skip_step "Linux Snap ($ARCH)" "requires Linux host"
    elif [ "$DRY_RUN" = false ] && ! command -v snapcraft >/dev/null 2>&1 && ! command -v mksquashfs >/dev/null 2>&1; then
        skip_step "Linux Snap ($ARCH)" "snapcraft/mksquashfs not installed"
    else
        if [ "$ARCH" = "all" ]; then
            run_step "Linux Snap (auto/all)" "$SCRIPT_DIR/build-snap.sh"
        else
            run_step "Linux Snap ($ARCH)" "$SCRIPT_DIR/build-snap.sh" "$ARCH"
        fi
    fi
fi

if [ "$DO_WINDOWS" = true ]; then
    run_step "Windows Portable ($ARCH)" "$SCRIPT_DIR/build-windows-portable.sh" "$ARCH"
fi

if [ "$DO_MACOS" = true ]; then
    run_step "macOS ($ARCH, $MACOS_FORMAT)" "$SCRIPT_DIR/build-macos.sh" "$ARCH" "$MACOS_FORMAT"
fi

print_summary

if [ "$FAILED_COUNT" -gt 0 ]; then
    exit 1
fi
