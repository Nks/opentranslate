#!/usr/bin/env bash
set -euo pipefail
umask 022

BUILD_SCRIPT_NAME="build-deb"
. "$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)/linux-package-common.sh"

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

It does five things:

  1. cargo build --release -p opentranslate-linux, with the target
     directory rust/target inside this checkout.
  2. Stages the package tree with fixed 0644 file and 0755
     directory modes: the stripped binary in /usr/bin, a GNOME
     desktop entry "OpenTranslate Desktop" (Exec, Icon,
     Categories=Utility) named after the GTK application id the app
     registers, com.opentranslate.desktop, every sized PNG in
     rust/linux/assets/icons under usr/share/icons/hicolor, and under
     /usr/share/doc a Debian-format changelog.gz, the project
     license as copyright, CHANGELOG.md and a third-party license
     notices file generated from the locked dependency graph. The
     tray image is embedded in the binary and needs no file.
  3. Computes Depends from the binary's real shared libraries with
     dpkg-shlibdeps, pinned to the Ubuntu 22.04 library versions.
     Nothing is bundled.
  4. Writes DEBIAN/md5sums for every packaged file, as dh_md5sums
     does, and dates the Debian changelog from SOURCE_DATE_EPOCH
     when it is set, otherwise from the last commit, exports the
     chosen epoch and stamps every staged file's mtime from it, so
     a build is byte-identical to a second build of the same tree
     in either mode.
  5. Builds rust/packaging/linux/out/opentranslate-desktop_<version>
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

require_ubuntu_2204 "the deb"
require_nonroot

require_tools cargo strip gzip install dpkg-deb dpkg-shlibdeps
check_repository_files

workspace_version=$(get_workspace_version)
[ -n "$workspace_version" ] || fail "no workspace version in rust/Cargo.toml"

architecture=$(dpkg --print-architecture)

build_release_binary

crate_tree=$(get_crate_tree)

stage=$(mktemp -d /tmp/translator-rn-pkgdeb-stage.XXXXXX)
depends_dir=$(mktemp -d /tmp/translator-rn-pkgdeb-depends.XXXXXX)
trap 'rm -rf "$stage" "$depends_dir"' EXIT
chmod 755 "$stage" "$depends_dir"

install -d -m 0755 "$stage/usr/bin" "$stage/usr/share/applications"
install -m 0755 "$CARGO_TARGET_DIR/release/$BINARY_NAME" "$stage/usr/bin/$BINARY_NAME"
strip --strip-unneeded --remove-section=.comment "$stage/usr/bin/$BINARY_NAME"

stage_desktop_entry "$stage/usr/share/applications/$APPLICATION_ID.desktop"

stage_icons "$stage"

install -d -m 0755 "$depends_dir/debian"
printf 'Source: %s\nBuild-Depends: libadwaita-1-dev, libgtk-4-dev\n\nPackage: %s\nArchitecture: %s\n\n' \
  "$PACKAGE_NAME" "$PACKAGE_NAME" "$architecture" > "$depends_dir/debian/control"

depends=$(cd "$depends_dir" && dpkg-shlibdeps -O "$stage/usr/bin/$BINARY_NAME" | sed 's/^shlibs:Depends=//')
[ -n "$depends" ] || fail "dpkg-shlibdeps found no dependencies for the binary"

doc_dir="$stage/usr/share/doc/$PACKAGE_NAME"
override_dir="$stage/usr/share/lintian/overrides"
install -d -m 0755 "$doc_dir" "$override_dir"
printf 'no-manual-page\n' > "$override_dir/$PACKAGE_NAME"

source_epoch=$(deb_source_epoch)
export SOURCE_DATE_EPOCH="$source_epoch"
changelog_date=$(date -R -d "@$source_epoch")
{
  printf '%s (%s) unstable; urgency=medium\n\n' "$PACKAGE_NAME" "$workspace_version"
  printf '  * Native GTK 4 and libadwaita application over the shared Rust core.\n\n'
  printf ' -- %s  %s\n' "$MAINTAINER" "$changelog_date"
} | gzip -9cn > "$doc_dir/changelog.gz"

write_license_copyright "$doc_dir/copyright"

install -m 0644 "$REPO_ROOT/CHANGELOG.md" "$doc_dir/CHANGELOG.md"

generate_crate_notices "$doc_dir/third-party-notices.txt" "$crate_tree"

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

write_md5sums "$stage"
find "$stage" -exec touch -h -d "@$source_epoch" {} +

mkdir -p "$OUT_DIR"
deb_path="$OUT_DIR/${PACKAGE_NAME}_${workspace_version}_${architecture}.deb"
dpkg-deb --root-owner-group --build "$stage" "$deb_path"
printf '%s\n' "$deb_path"
