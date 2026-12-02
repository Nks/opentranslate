#!/usr/bin/env bash
set -euo pipefail
umask 022

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/../../.." && pwd)
RUST_DIR="$REPO_ROOT/rust"
ICONS_DIR="$REPO_ROOT/build/icons"
OUT_DIR="$RUST_DIR/packaging/linux/out"
PACKAGE_NAME="opentranslate-desktop"
BINARY_NAME="opentranslate-linux"
APPLICATION_ID="com.opentranslate.desktop"
PRODUCT_NAME="OpenTranslate Desktop"
MAINTAINER="OpenTranslate Desktop contributors <contributors@opentranslate.example>"
CATEGORY="Utility;"
SUMMARY="MIT-licensed desktop translator with a two-pane workflow"

fail() {
  printf '%s\n' "build-deb: $*" >&2
  exit 1
}

usage() {
  cat <<'USAGE'
usage: build-deb.sh [--help]

Builds the OpenTranslate Desktop Debian package, on Ubuntu 22.04.

Run it as a non-root user, from the root of a checkout:

  rust/packaging/linux/build-deb.sh

It refuses to run on any other OS release or as root. The build
needs these Ubuntu packages: build-essential, pkg-config,
libgtk-4-dev, libadwaita-1-dev, dpkg-dev, desktop-file-utils;
verification of the result additionally uses lintian and
desktop-file-validate. The Rust toolchain pinned in
rust/rust-toolchain.toml must be on PATH.

It does four things:

  1. cargo build --release -p opentranslate-linux, with the target
     directory rust/target inside this checkout.
  2. Stages the package tree with fixed 0644 file and 0755
     directory modes: the stripped binary in /usr/bin, a GNOME
     desktop entry "OpenTranslate Desktop" (Exec, Icon,
     Categories=Utility) named after the GTK application id the app
     registers, com.opentranslate.desktop, every sized PNG in
     build/icons under usr/share/icons/hicolor, and under
     /usr/share/doc a Debian-format changelog.gz, the project
     license as copyright, CHANGELOG.md and a third-party license
     notices file generated from the locked dependency graph. The
     tray image is embedded in the binary and needs no file.
  3. Computes Depends from the binary's real shared libraries with
     dpkg-shlibdeps, pinned to the Ubuntu 22.04 library versions.
     Nothing is bundled.
  4. Builds rust/packaging/linux/out/opentranslate-desktop_<version>
     _<arch>.deb with dpkg-deb and prints its path.

Version comes from [workspace.package] in rust/Cargo.toml. The
package summary keeps the wording of today's deb, which describes
this app accurately; the extended description states only what this
native build is.
USAGE
}

case "${1:-}" in
  "") ;;
  --help)
    usage
    exit 0
    ;;
  *)
    usage >&2
    fail "unknown argument: $1"
    ;;
esac

. /etc/os-release
[ "${VERSION_CODENAME:-}" = "jammy" ] || fail "the deb is built on Ubuntu 22.04, found ${PRETTY_NAME:-unknown}"
[ "$(id -u)" != "0" ] || fail "run as a non-root user, not root"

for tool in cargo strip gzip install dpkg-deb dpkg-shlibdeps; do
  command -v "$tool" >/dev/null 2>&1 || fail "missing tool on PATH: $tool"
done
[ -d "$ICONS_DIR" ] || fail "no icon directory at $ICONS_DIR"
[ -f "$REPO_ROOT/LICENSE" ] || fail "no LICENSE at the repository root"
[ -f "$REPO_ROOT/CHANGELOG.md" ] || fail "no CHANGELOG.md at the repository root"

workspace_version=$(awk -F'"' '
  /^\[workspace\.package\]/ { in_table = 1; next }
  /^\[/ { in_table = 0 }
  in_table && /^version = / { print $2; exit }
' "$RUST_DIR/Cargo.toml")
[ -n "$workspace_version" ] || fail "no workspace version in rust/Cargo.toml"

architecture=$(dpkg --print-architecture)

export CARGO_TARGET_DIR="$RUST_DIR/target"
( cd "$RUST_DIR" && cargo build --release -p "$BINARY_NAME" )

crate_tree=$( cd "$RUST_DIR" && cargo tree -p "$BINARY_NAME" --prefix none -e normal --format '{p}|{l}' | sort -u )

stage=$(mktemp -d /tmp/translator-rn-pkgdeb-stage.XXXXXX)
depends_dir=$(mktemp -d /tmp/translator-rn-pkgdeb-depends.XXXXXX)
trap 'rm -rf "$stage" "$depends_dir"' EXIT
chmod 755 "$stage" "$depends_dir"

install -d -m 0755 "$stage/usr/bin" "$stage/usr/share/applications"
install -m 0755 "$CARGO_TARGET_DIR/release/$BINARY_NAME" "$stage/usr/bin/$BINARY_NAME"
strip --strip-unneeded --remove-section=.comment "$stage/usr/bin/$BINARY_NAME"

cat >"$stage/usr/share/applications/$APPLICATION_ID.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=$PRODUCT_NAME
Exec=$BINARY_NAME
Icon=$APPLICATION_ID
Categories=$CATEGORY
DESKTOP

for png in "$ICONS_DIR"/[0-9]*x[0-9]*.png; do
  [ -e "$png" ] || fail "no sized icons in $ICONS_DIR"
  size=${png##*/}
  size=${size%.png}
  install -d -m 0755 "$stage/usr/share/icons/hicolor/$size/apps"
  install -m 0644 "$png" "$stage/usr/share/icons/hicolor/$size/apps/$APPLICATION_ID.png"
done

install -d -m 0755 "$depends_dir/debian"
printf 'Source: %s\nBuild-Depends: libadwaita-1-dev, libgtk-4-dev\n\nPackage: %s\nArchitecture: %s\n\n' \
  "$PACKAGE_NAME" "$PACKAGE_NAME" "$architecture" > "$depends_dir/debian/control"

depends=$(cd "$depends_dir" && dpkg-shlibdeps -O "$stage/usr/bin/$BINARY_NAME" | sed 's/^shlibs:Depends=//')
[ -n "$depends" ] || fail "dpkg-shlibdeps found no dependencies for the binary"

doc_dir="$stage/usr/share/doc/$PACKAGE_NAME"
override_dir="$stage/usr/share/lintian/overrides"
install -d -m 0755 "$doc_dir" "$override_dir"
printf 'no-manual-page\n' > "$override_dir/$PACKAGE_NAME"

{
  printf '%s (%s) unstable; urgency=medium\n\n' "$PACKAGE_NAME" "$workspace_version"
  printf '  * Native GTK 4 and libadwaita application over the shared Rust core.\n\n'
  printf ' -- %s  %s\n' "$MAINTAINER" "$(date -R)"
} | gzip -9cn > "$doc_dir/changelog.gz"

{
  cat "$REPO_ROOT/LICENSE"
  printf '\nThis executable statically links the third-party Rust crates listed\n'
  printf 'in third-party-notices.txt in this directory, under the licenses\n'
  printf 'stated there.\n'
} > "$doc_dir/copyright"

install -m 0644 "$REPO_ROOT/CHANGELOG.md" "$doc_dir/CHANGELOG.md"

cargo_home=${CARGO_HOME:-$HOME/.cargo}
{
  printf 'OpenTranslate Desktop third-party notices\n\n'
  printf 'This executable statically links the crates.io packages listed\n'
  printf 'below. Workspace path packages and proc-macro packages are not\n'
  printf 'linked into the binary and are not listed.\n\n'
  listed=0
  without_license_file=0
  while IFS='|' read -r package license; do
    if [[ "$package" == *"("* ]]; then
      continue
    fi
    name=${package%% *}
    rest=${package#* }
    version=${rest%% *}
    version=${version#v}
    crate_dir=$(ls -d "$cargo_home"/registry/src/*/"$name-$version" 2>/dev/null | head -n 1 || true)
    listed=$((listed + 1))
    printf '%s\nLicense: %s\n' "$package" "$license"
    found_license_file=0
    for license_file in "$crate_dir"/[Ll][Ii][Cc][Ee][Nn][Ss][Ee]* "$crate_dir"/[Ll][Ii][Cc][Ee][Nn][Cc][Ee]* "$crate_dir"/[Cc][Oo][Pp][Yy][Ii][Nn][Gg]* "$crate_dir"/UNLICENSE; do
      [ -f "$license_file" ] || continue
      printf -- '--- %s ---\n' "${license_file##*/}"
      cat "$license_file"
      printf '\n'
      found_license_file=1
    done
    if [ "$found_license_file" = "0" ]; then
      without_license_file=$((without_license_file + 1))
      printf 'No license file was found in the package source directory.\n'
    fi
    printf '\n'
  done <<< "$crate_tree"
  printf 'Crates listed: %s\nCrates without a license file: %s\n' "$listed" "$without_license_file"
} > "$doc_dir/third-party-notices.txt"

install -d -m 0755 "$stage/DEBIAN"
{
  printf 'Package: %s\n' "$PACKAGE_NAME"
  printf 'Version: %s\n' "$workspace_version"
  printf 'Architecture: %s\n' "$architecture"
  printf 'Maintainer: %s\n' "$MAINTAINER"
  printf 'Depends: %s\n' "$depends"
  printf 'Section: utils\n'
  printf 'Priority: optional\n'
  printf 'Description: %s\n' "$SUMMARY"
  printf '%s\n' \
    ' Native GTK 4 and libadwaita application over the shared Rust core' \
    ' of OpenTranslate Desktop. Text translation through Google Cloud' \
    ' Translation or LibreTranslate in a two-pane window, local history' \
    ' in a sqlite database, and quick translate from a global shortcut' \
    ' on X11 sessions.'
} > "$stage/DEBIAN/control"

mkdir -p "$OUT_DIR"
deb_path="$OUT_DIR/${PACKAGE_NAME}_${workspace_version}_${architecture}.deb"
dpkg-deb --root-owner-group --build "$stage" "$deb_path"
printf '%s\n' "$deb_path"
