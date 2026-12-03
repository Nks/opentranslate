#!/usr/bin/env bash
set -u

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
RUST_DIR=$(CDPATH= cd -- "$SCRIPT_DIR/../.." && pwd)
REPO_ROOT=$(CDPATH= cd -- "$RUST_DIR/.." && pwd)
ICONS_DIR="$RUST_DIR/linux/assets/icons"
OUT_DIR="$RUST_DIR/packaging/linux/out"
MPL_LICENSE_FILE="$SCRIPT_DIR/MPL-2.0.txt"
PACKAGE_NAME="opentranslate-desktop"
BINARY_NAME="opentranslate-linux"
APPLICATION_ID="com.opentranslate.desktop"
PRODUCT_NAME="OpenTranslate Desktop"
MAINTAINER="OpenTranslate Desktop contributors <contributors@opentranslate.example>"
CATEGORY="Utility;"
SUMMARY="MIT-licensed desktop translator with a two-pane workflow"

fail() {
  printf '%s\n' "$BUILD_SCRIPT_NAME: $*" >&2
  exit 1
}

require_ubuntu_2204() {
  local artifact=$1
  . /etc/os-release
  [ "${VERSION_CODENAME:-}" = "jammy" ] || fail "$artifact is built on Ubuntu 22.04, found ${PRETTY_NAME:-unknown}"
}

require_nonroot() {
  [ "$(id -u)" != "0" ] || fail "run as a non-root user, not root"
}

require_tools() {
  local tool
  for tool in "$@"; do
    command -v "$tool" >/dev/null 2>&1 || fail "missing tool on PATH: $tool"
  done
}

check_repository_files() {
  [ -d "$ICONS_DIR" ] || fail "no icon directory at $ICONS_DIR"
  [ -f "$REPO_ROOT/LICENSE" ] || fail "no LICENSE at the repository root"
  [ -f "$REPO_ROOT/CHANGELOG.md" ] || fail "no CHANGELOG.md at the repository root"
  [ -f "$MPL_LICENSE_FILE" ] || fail "no MPL-2.0 text at $MPL_LICENSE_FILE"
}

get_workspace_version() {
  awk -F'"' '
    /^\[workspace\.package\]/ { in_table = 1; next }
    /^\[/ { in_table = 0 }
    in_table && /^version = / { print $2; exit }
  ' "$RUST_DIR/Cargo.toml"
}

build_release_binary() {
  export CARGO_TARGET_DIR="$RUST_DIR/target"
  ( cd "$RUST_DIR" && cargo build --release --locked -p "$BINARY_NAME" )
}

get_crate_tree() {
  ( cd "$RUST_DIR" && cargo tree -p "$BINARY_NAME" --locked -e normal,no-proc-macro \
      --prefix none --format '{p}|{l}' | sed 's/ (\*)//g' | sort -u )
}

stage_desktop_entry() {
  local target=$1
  cat >"$target" <<DESKTOP
[Desktop Entry]
Type=Application
Name=$PRODUCT_NAME
Exec=$BINARY_NAME
Icon=$APPLICATION_ID
Categories=$CATEGORY
DESKTOP
}

stage_icons() {
  local dest_root=$1
  local png size
  for png in "$ICONS_DIR"/[0-9]*x[0-9]*.png; do
    [ -e "$png" ] || fail "no sized icons in $ICONS_DIR"
    size=${png##*/}
    size=${size%.png}
    install -d -m 0755 "$dest_root/usr/share/icons/hicolor/$size/apps"
    install -m 0644 "$png" "$dest_root/usr/share/icons/hicolor/$size/apps/$APPLICATION_ID.png"
  done
}

write_license_copyright() {
  local target=$1
  {
    cat "$REPO_ROOT/LICENSE"
    printf '\nThis executable statically links the third-party Rust crates listed\n'
    printf 'in third-party-notices.txt in this directory, under the licenses\n'
    printf 'stated there.\n'
  } > "$target"
}

generate_crate_notices() {
  local out=$1
  local crate_tree=$2
  local cargo_home=${CARGO_HOME:-$HOME/.cargo}
  {
    printf 'OpenTranslate Desktop third-party notices\n\n'
    printf 'This executable statically links the crates.io packages listed\n'
    printf 'below, from the locked dependency graph (cargo tree --locked\n'
    printf -- '-e normal,no-proc-macro). Workspace path packages, proc-macro\n'
    printf 'packages and build-time-only packages are not linked into the\n'
    printf 'binary and are not listed.\n\n'
    local package license name rest version crate_dir
    local listed=0 mpl_count=0 without_license_file=0 found_license_file=0 license_file
    local mpl_crates='' repository
    while IFS='|' read -r package license; do
      if [[ "$package" == *"("* ]]; then
        continue
      fi
      name=${package%% *}
      rest=${package#* }
      version=${rest%% *}
      version=${version#v}
      crate_dir=$(ls -d "$cargo_home"/registry/src/*/"$name-$version" 2>/dev/null | head -n 1 || true)
      [ -d "$crate_dir" ] || fail "no registry source for $name-$version"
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
        if [[ "$license" == *MPL* ]]; then
          repository=$(grep -m1 '^repository = ' "$crate_dir/Cargo.toml.orig" 2>/dev/null || grep -m1 '^repository = ' "$crate_dir/Cargo.toml" || true)
          repository=${repository#repository = }
          repository=${repository//\"/}
          [ -n "$repository" ] || fail "no repository url in the manifest of $name-$version"
          printf 'The package ships no license text file. Its license is the\n'
          printf 'Mozilla Public License 2.0, reproduced once at the end of\n'
          printf 'this file. Under section 3.2 of that license the Source\n'
          printf 'Code Form is available at %s and as the published package\n' "$repository"
          printf 'at https://crates.io/crates/%s/%s .\n' "$name" "$version"
          mpl_crates="$mpl_crates$name v$version: $repository and https://crates.io/crates/$name/$version\n"
          mpl_count=$((mpl_count + 1))
        else
          without_license_file=$((without_license_file + 1))
          printf 'No license file was found in the package source directory.\n'
        fi
      fi
      printf '\n'
    done <<< "$crate_tree"
    printf 'Crates listed: %s\n' "$listed"
    printf 'MPL-2.0 crates with source location: %s\n' "$mpl_count"
    printf 'Crates without a license file: %s\n' "$without_license_file"
    if [ "$mpl_count" -gt 0 ]; then
      printf '\n\nMozilla Public License Version 2.0\n\n'
      printf 'Applies to:\n%b\n' "$mpl_crates"
      printf 'The text below is reproduced verbatim from the copy shipped as\n'
      printf 'LICENSE.txt of option-ext 0.2.0 in the cargo registry source\n'
      printf 'cache for crates.io, vendored in this repository at\n'
      printf 'rust/packaging/linux/MPL-2.0.txt.\n\n'
      cat "$MPL_LICENSE_FILE"
    fi
  } > "$out"
}

deb_source_epoch() {
  local epoch
  if [ -n "${SOURCE_DATE_EPOCH:-}" ]; then
    [[ "$SOURCE_DATE_EPOCH" =~ ^[0-9]+$ ]] || fail "SOURCE_DATE_EPOCH is not a number of seconds: $SOURCE_DATE_EPOCH"
    printf '%s\n' "$SOURCE_DATE_EPOCH"
    return 0
  fi
  epoch=$(git -C "$REPO_ROOT" log -1 --format=%ct 2>/dev/null) \
    || fail "no SOURCE_DATE_EPOCH and no git history at $REPO_ROOT to date the changelog"
  [ -n "$epoch" ] || fail "no commit timestamp for the changelog date"
  printf '%s\n' "$epoch"
}

write_md5sums() {
  local stage_dir=$1
  ( cd "$stage_dir" \
    && find . -path ./DEBIAN -prune -o -type f -print \
       | LC_ALL=C sort | sed 's|^\./||' | xargs -r -d '\n' md5sum ) > "$stage_dir/DEBIAN/md5sums"
}
