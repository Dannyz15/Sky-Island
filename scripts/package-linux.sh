#!/usr/bin/env bash
set -euo pipefail

# Builds the Linux release binary and packages it with cargo-packager into dist/.
# By default it makes all three: the AppImage (any distribution), the .deb (Debian, Ubuntu) and the Pacman package
# (Arch, Omarchy); pass --formats appimage (or deb, or pacman, or a comma-separated list) to make fewer.
# For Pacman, cargo-packager makes a tarball and a PKGBUILD next to it; the CI job "Linux packages" turns those into
# the .pkg.tar.zst that is released (with makepkg, in an Arch container).

FORMATS="appimage,deb,pacman"
ALLOW_DIRTY=0
CHECK_ONLY=0

while (($# > 0)); do
    case "$1" in
        --formats)
            FORMATS="${2:?missing value for --formats}"
            shift 2
            ;;
        --allow-dirty)
            ALLOW_DIRTY=1
            shift
            ;;
        --check-only)
            CHECK_ONLY=1
            shift
            ;;
        -h|--help)
            cat <<'EOF'
Usage: scripts/package-linux.sh [--formats appimage,deb,pacman] [--allow-dirty] [--check-only]
EOF
            exit 0
            ;;
        *)
            echo "Unknown option: $1" >&2
            exit 2
            ;;
    esac
done

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

cargo_ver="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)"
packager_ver="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Packager.toml | head -n 1)"
if [[ -z "$cargo_ver" || "$cargo_ver" != "$packager_ver" ]]; then
    echo "Version mismatch: Cargo.toml has '$cargo_ver' but Packager.toml has '$packager_ver'" >&2
    exit 1
fi
echo "Packaging Sky Island $cargo_ver ($FORMATS)"

if ! command -v cargo-packager >/dev/null 2>&1; then
    echo "cargo-packager is not installed. Run: cargo install cargo-packager --locked" >&2
    exit 1
fi

if [[ "$ALLOW_DIRTY" -eq 0 ]] && command -v git >/dev/null 2>&1; then
    if [[ -n "$(git status --porcelain --untracked-files=all)" ]]; then
        echo "Working tree has uncommitted changes; commit them or pass --allow-dirty for a local test build." >&2
        exit 1
    fi
fi

if [[ "$CHECK_ONLY" -eq 1 ]]; then
    echo "Checks passed (--check-only: nothing was built)."
    exit 0
fi

cargo test --locked
cargo build --release --locked
# cargo-packager downloads the AppImage tools into its cache and makes them rwxrw-r--; the AppRun it copies from
# them then cannot be run by other users, and appimagetool (since late 2026) refuses to build such an AppImage.
# Make them rwxr-xr-x. On the first run they are only downloaded during packaging, so if it fails then, fix them and
# try once more.
appimage_tools="${XDG_CACHE_HOME:-$HOME/.cache}/.cargo-packager/AppImage"
fix_appimage_tools() {
    if [[ -d "$appimage_tools" ]]; then chmod 755 "$appimage_tools"/*; fi
}
fix_appimage_tools
if ! cargo packager --config Packager.toml --formats "$FORMATS"; then
    if [[ ",$FORMATS," != *",appimage,"* ]]; then exit 1; fi
    echo "Packaging failed; making the AppImage tools runnable by everyone and trying once more." >&2
    fix_appimage_tools
    cargo packager --config Packager.toml --formats "$FORMATS"
fi

# The PKGBUILD that cargo-packager writes copies everything in makepkg's source folder into the package, and that
# folder also holds the tarball itself, which would end up in / on the user's computer. Copy only usr/, which is where
# all the package's files are.
if [[ -f dist/PKGBUILD ]]; then
    sed -i 's|cp -r "${srcdir}"/\* "${pkgdir}"/|cp -r "${srcdir}"/usr "${pkgdir}"/|' dist/PKGBUILD
    grep -q 'cp -r "${srcdir}"/usr "${pkgdir}"/' dist/PKGBUILD || { echo "Could not fix dist/PKGBUILD" >&2; exit 1; }
fi

ls -lh dist/
