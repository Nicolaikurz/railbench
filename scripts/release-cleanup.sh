#!/usr/bin/env bash
# Shared helpers for RAILbench native Rust release & packaging scripts:
#  1) ensure_user_bin_paths                         -> prepends ~/.cargo/bin and ~/.local/bin to PATH
#  2) normalize_linux_arch <arch>                   -> normalizes x64/amd64/x86_64 and arm/arm64/aarch64
#  3) ensure_rust_target <triple>                   -> installs missing rustup target if rustup exists
#  4) has_linux_cross_compiler <target_arch>        -> returns 0 if native or Linux cross toolchain is present
#  5) compile_linux_rust_binary <root> <triple> <arch> -> builds railbench-app natively or cross-compiled
#  6) strip_linux_binary <bin_path> <target_arch>   -> strips native or cross ELF binaries safely
#  7) resolve_railbench_version <project_root>      -> prints & exports RAILBENCH_VERSION (CalVer YY.MM.P)
#  8) archive_old_binaries <release_dir> <glob>...  -> moves existing matching binaries into release/old/
#  9) cleanup_build_artifacts <project_root>        -> removes intermediate staging directories

ensure_user_bin_paths() {
    local _bin_dir
    for _bin_dir in "$HOME/.cargo/bin" "$HOME/.local/bin"; do
        if [ -d "$_bin_dir" ]; then
            case ":$PATH:" in
                *":$_bin_dir:"*) ;;
                *) export PATH="$_bin_dir:$PATH" ;;
            esac
        fi
    done
}

normalize_linux_arch() {
    case "$1" in
        x86_64|amd64|x64) echo "x86_64" ;;
        aarch64|arm64|arm) echo "aarch64" ;;
        *) echo "$1" ;;
    esac
}

ensure_rust_target() {
    local TGT="$1"
    if command -v rustup &> /dev/null && ! rustup target list --installed | grep -qx "$TGT"; then
        echo "• Installing Rust target $TGT via rustup..."
        rustup target add "$TGT"
    fi
}

has_linux_cross_compiler() {
    local TARGET_ARCH
    TARGET_ARCH="$(normalize_linux_arch "$1")"
    local HOST_ARCH
    HOST_ARCH="$(normalize_linux_arch "$(uname -m)")"
    if [ "$HOST_ARCH" = "$TARGET_ARCH" ]; then
        return 0
    fi
    if command -v cargo-zigbuild &> /dev/null && command -v zig &> /dev/null; then
        return 0
    fi
    if command -v "${TARGET_ARCH}-linux-gnu-gcc" &> /dev/null; then
        return 0
    fi
    if command -v cross &> /dev/null; then
        return 0
    fi
    return 1
}

print_linux_cross_compile_help() {
    local RUST_TARGET="$1"
    local TARGET_ARCH
    TARGET_ARCH="$(normalize_linux_arch "$2")"
    local HOST_ARCH
    HOST_ARCH="$(normalize_linux_arch "$(uname -m)")"
    echo "⚠️  Cross-compiling Linux binaries for $TARGET_ARCH ($RUST_TARGET) on $HOST_ARCH requires one of:"
    echo "  1) cargo-zigbuild + zig (recommended — handles glibc sysroots cleanly):"
    echo "       cargo install cargo-zigbuild"
    echo "       rustup target add $RUST_TARGET"
    echo "       # install 'zig' (e.g. sudo pacman -S zig / sudo apt install zig)"
    echo "  2) GNU cross-compiler:"
    echo "       # install '${TARGET_ARCH}-linux-gnu-gcc' + matching sysroot"
    echo "       rustup target add $RUST_TARGET"
    echo "  3) cross (Docker/Podman container toolchain):"
    echo "       cargo install cross"
}

compile_linux_rust_binary() {
    local PROJECT_ROOT="$1"
    local RUST_TARGET="$2"
    local TARGET_ARCH
    TARGET_ARCH="$(normalize_linux_arch "$3")"
    local HOST_ARCH
    HOST_ARCH="$(normalize_linux_arch "$(uname -m)")"

    ensure_rust_target "$RUST_TARGET"

    local GLIBC_VER="${RAILBENCH_LINUX_GLIBC:-2.31}"
    if command -v cargo-zigbuild &> /dev/null && command -v zig &> /dev/null && { [ "$HOST_ARCH" != "$TARGET_ARCH" ] || { [ "$GLIBC_VER" != "none" ] && [[ "$RUST_TARGET" == *-gnu ]]; }; }; then
        local ZIG_TARGET="$RUST_TARGET"
        if [ "$GLIBC_VER" != "none" ] && [[ "$RUST_TARGET" == *-gnu ]]; then
            ZIG_TARGET="${RUST_TARGET}.${GLIBC_VER}"
        fi
        echo "• Building $ZIG_TARGET with cargo-zigbuild (glibc-compatible)..."
        cargo zigbuild --release --manifest-path "$PROJECT_ROOT/rust/Cargo.toml" -p railbench-app --target "$ZIG_TARGET"
    elif [ "$HOST_ARCH" = "$TARGET_ARCH" ]; then
        if [ "$GLIBC_VER" != "none" ] && [[ "$RUST_TARGET" == *-gnu ]]; then
            echo "⚠️  cargo-zigbuild/zig not found — linking against host glibc (may fail on SteamOS / Flatpak / older distros)."
        fi
        cargo build --release --manifest-path "$PROJECT_ROOT/rust/Cargo.toml" -p railbench-app --target "$RUST_TARGET"
    elif command -v "${TARGET_ARCH}-linux-gnu-gcc" &> /dev/null; then
        local GCC_BIN="${TARGET_ARCH}-linux-gnu-gcc"
        if [ "$TARGET_ARCH" = "aarch64" ]; then
            export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$GCC_BIN"
            export CC_aarch64_unknown_linux_gnu="$GCC_BIN"
        elif [ "$TARGET_ARCH" = "x86_64" ]; then
            export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$GCC_BIN"
            export CC_x86_64_unknown_linux_gnu="$GCC_BIN"
        fi
        cargo build --release --manifest-path "$PROJECT_ROOT/rust/Cargo.toml" -p railbench-app --target "$RUST_TARGET"
    elif command -v cross &> /dev/null; then
        cross build --release --manifest-path "$PROJECT_ROOT/rust/Cargo.toml" -p railbench-app --target "$RUST_TARGET"
    else
        print_linux_cross_compile_help "$RUST_TARGET" "$TARGET_ARCH"
        return 1
    fi
}

# Verifies that an ELF binary does not require a glibc symbol newer than MAX_GLIBC (e.g. 2.38).
# Prevents shipping Flatpaks/AppImages built on rolling distros (glibc 2.43/2.44) that fail on
# SteamOS / Freedesktop runtimes.
verify_linux_glibc_max() {
    local BIN_PATH="$1"
    local MAX_GLIBC="${2:-2.38}"
    if ! command -v readelf &> /dev/null; then
        return 0
    fi
    local HIGHEST
    HIGHEST="$(readelf --version-info "$BIN_PATH" 2>/dev/null \
        | grep -oE 'GLIBC_[0-9]+\.[0-9]+' \
        | sed 's/GLIBC_//' \
        | sort -V \
        | tail -n1 || true)"
    if [ -z "$HIGHEST" ]; then
        return 0
    fi
    echo "• Verified $BIN_PATH max required GLIBC: ${HIGHEST} (limit: ${MAX_GLIBC})"
    if [ "$(printf '%s\n%s\n' "$MAX_GLIBC" "$HIGHEST" | sort -V | tail -n1)" != "$MAX_GLIBC" ]; then
        echo "❌ $BIN_PATH requires GLIBC_${HIGHEST}, which exceeds the limit GLIBC_${MAX_GLIBC}!" >&2
        echo "   Install cargo-zigbuild + zig so release binaries target glibc 2.31 (compatible with SteamOS & Flatpak)." >&2
        return 1
    fi
}

strip_linux_binary() {
    local BIN_PATH="$1"
    local TARGET_ARCH
    TARGET_ARCH="$(normalize_linux_arch "$2")"
    local HOST_ARCH
    HOST_ARCH="$(normalize_linux_arch "$(uname -m)")"
    if [ "$HOST_ARCH" = "$TARGET_ARCH" ] && command -v strip &> /dev/null; then
        strip "$BIN_PATH" || true
    elif command -v "${TARGET_ARCH}-linux-gnu-strip" &> /dev/null; then
        "${TARGET_ARCH}-linux-gnu-strip" "$BIN_PATH" || true
    elif command -v llvm-strip &> /dev/null; then
        llvm-strip "$BIN_PATH" || true
    fi
}

resolve_railbench_version() {
    local PROJECT_ROOT="$1"
    local CARGO_TOML="$PROJECT_ROOT/rust/Cargo.toml"
    local PKG_PATCH="1"
    if [ -f "$CARGO_TOML" ]; then
        local RAW_VER
        RAW_VER="$(grep -E '^[[:space:]]*version[[:space:]]*=' "$CARGO_TOML" | head -n1 | sed -E 's/.*"([^"]+)".*/\1/')"
        if [[ "$RAW_VER" =~ ^[0-9]+\.[0-9]+\.([0-9]+)$ ]]; then
            PKG_PATCH="${BASH_REMATCH[1]}"
        fi
    fi
    local DEFAULT_CALVER
    DEFAULT_CALVER="$(date -u +%y.%m).${PKG_PATCH}"
    local VER="${RAILBENCH_VERSION:-$DEFAULT_CALVER}"
    VER="${VER#v}"
    VER="${VER#V}"
    export RAILBENCH_VERSION="$VER"
    export RAILBENCH_PATCH="$PKG_PATCH"
    echo "$VER"
}

archive_old_binaries() {
    local RELEASE_DIR="$1"
    shift
    local OLD_DIR="$RELEASE_DIR/old"
    local MOVED=0

    shopt -s nullglob
    for pattern in "$@"; do
        for f in "$RELEASE_DIR"/$pattern; do
            [ -f "$f" ] || continue
            mkdir -p "$OLD_DIR"
            local base
            base="$(basename "$f")"
            local dest="$OLD_DIR/$base"
            if [ -e "$dest" ]; then
                local stamp
                stamp="$(date +%Y%m%d-%H%M%S)"
                local name="${base%.*}"
                local ext="${base##*.}"
                if [ "$name" != "$base" ]; then
                    dest="$OLD_DIR/${name}-${stamp}.${ext}"
                else
                    dest="$OLD_DIR/${base}-${stamp}"
                fi
            fi
            mv "$f" "$dest"
            echo "• Archived old binary -> release/old/$(basename "$dest")"
            MOVED=1
        done
    done
    shopt -u nullglob

    if [ "$MOVED" -eq 0 ]; then
        echo "• No previous binaries to archive."
    fi
}

cleanup_build_artifacts() {
    local PROJECT_ROOT="$1"
    local RELEASE_DIR="$PROJECT_ROOT/release"

    echo "• Cleaning intermediate staging artifacts..."
    rm -rf \
        "$RELEASE_DIR"/AppDir* \
        "$RELEASE_DIR"/flatpak-stage* \
        "$RELEASE_DIR"/snap-stage* \
        "$RELEASE_DIR"/mac-stage* \
        "$RELEASE_DIR"/win-stage* \
        "$RELEASE_DIR/flatpak-repo" \
        "$PROJECT_ROOT/build-flatpak" \
        "$PROJECT_ROOT"/build-flatpak-* \
        "$PROJECT_ROOT/snap"
}
