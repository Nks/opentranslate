#!/usr/bin/env bash
set -euo pipefail
umask 022

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
MACOS_DIR=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
RUST_DIR="$MACOS_DIR/../rust"
BUILD_DIR="$MACOS_DIR/build"
DERIVED_DATA="$BUILD_DIR/dd"
OUT_DIR="$BUILD_DIR/dmg"
MPL_LICENSE_FILE="$MACOS_DIR/Resources/MPL-2.0.txt"
APP_NAME="OpenTranslate.app"
PRODUCT_NAME="OpenTranslate Desktop"
PACKAGE_BASE_NAME="opentranslate-desktop"
NOTICES_NAME="third-party-notices.txt"
ARCHITECTURE="arm64"

fail() {
  printf '%s\n' "build-dmg: $*" >&2
  exit 1
}

usage() {
  cat <<'USAGE'
usage: build-dmg.sh [--help]

Builds the ad-hoc signed OpenTranslate Desktop dmg for macOS 15 and
later, on macOS.

Run it from anywhere in a checkout:

  macos/Scripts/build-dmg.sh

It needs xcodegen, xcodebuild, cargo, codesign, hdiutil, plutil and
ditto on PATH, plus the Rust toolchain pinned in
rust/rust-toolchain.toml.

It does six things:

  1. macos/Scripts/bootstrap.sh: the release Rust core and the
     generated UniFFI bindings, then the Xcode project.
  2. xcodebuild -configuration Release for arm64, with derived data
     under macos/build. The Rust core is today built for
     aarch64-apple-darwin only, so the app is arm64 only. A universal
     build needs a second cargo build for x86_64-apple-darwin, lipo
     over the two libopentranslate_ffi.a files, and ARCHS and
     ONLY_ACTIVE_ARCH changed in macos/project.yml: more than a
     one-line change, so it is not done here.
  3. Stages the app and an Applications symlink to /Applications in a
     staging directory under macos/build. Today's dmg positions both
     at fixed window coordinates over a background image, but Finder
     draws that only from a .DS_Store, and there is no reproducible
     script-only way to produce one without driving Finder, so this
     dmg ships without the background and the fixed layout.
  4. Writes the third-party notices for the crates the app links: the
     locked dependency graph of opentranslate-ffi via cargo tree
     with normal edges and proc-macro packages excluded, license
     texts from the registry sources, and for crates whose package
     ships no license text but declares MPL-2.0, the source-code
     location (the crates.io package and the repository from the
     crate manifest) plus the MPL-2.0 text once, from the copy
     vendored at macos/Resources/MPL-2.0.txt. The result goes to the
     staged app's Contents/Resources/third-party-notices.txt.
  5. Signs the staged app ad hoc with codesign --force --deep
     --sign -, matching today's mac identity '-' and no hardened
     runtime or notarization, prints the codesign description and
     checks the result with codesign --verify --deep --strict.
  6. Builds a compressed read-only dmg with hdiutil: the app and the
     Applications link, volume name "OpenTranslate Desktop <version>"
     (today's electron-builder dmg default title "${productName}
     ${version}") and file name
     opentranslate-desktop-<version>-mac-arm64.dmg (today's artifact
     name pattern), under macos/build/dmg. The dmg itself is not
     signed, matching dmg.sign false.

Version and bundle identifier come from the built app's Info.plist,
which the project supplies.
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

for tool in xcodegen xcodebuild cargo codesign hdiutil plutil ditto; do
  command -v "$tool" >/dev/null 2>&1 || fail "missing tool on PATH: $tool"
done
[ "$(uname -s)" = "Darwin" ] || fail "the dmg is built on macOS"
[ -f "$MACOS_DIR/project.yml" ] || fail "no macos/project.yml"
[ -f "$MPL_LICENSE_FILE" ] || fail "no MPL-2.0 text at $MPL_LICENSE_FILE"

mkdir -p "$BUILD_DIR"

bash "$MACOS_DIR/Scripts/bootstrap.sh"

xcodebuild -project "$MACOS_DIR/OpenTranslate.xcodeproj" \
  -scheme OpenTranslate \
  -configuration Release \
  -derivedDataPath "$DERIVED_DATA" \
  build

APP_PATH="$DERIVED_DATA/Build/Products/Release/$APP_NAME"
[ -d "$APP_PATH" ] || fail "no built app at $APP_PATH"

version=$(plutil -extract CFBundleShortVersionString raw -o - "$APP_PATH/Contents/Info.plist")
[ -n "$version" ] || fail "no CFBundleShortVersionString in the built Info.plist"
bundle_id=$(plutil -extract CFBundleIdentifier raw -o - "$APP_PATH/Contents/Info.plist")
[ -n "$bundle_id" ] || fail "no CFBundleIdentifier in the built Info.plist"

staging=$(mktemp -d "$BUILD_DIR/dmg-stage.XXXXXX")
trap 'rm -rf "$staging"' EXIT
chmod 755 "$staging"

ditto "$APP_PATH" "$staging/$APP_NAME"
ln -s /Applications "$staging/Applications"
mkdir -p "$staging/$APP_NAME/Contents/Resources"

crate_tree=$( cd "$RUST_DIR" && cargo tree -p opentranslate-ffi --locked \
  -e normal,no-proc-macro --prefix none --format '{p}|{l}' | sed 's/ (\*)//g' | sort -u )

cargo_home=${CARGO_HOME:-$HOME/.cargo}
{
  printf 'OpenTranslate Desktop third-party notices\n\n'
  printf 'This application bundle links libopentranslate_ffi.a, built from\n'
  printf 'the locked dependency graph of the opentranslate-ffi crate\n'
  printf '(cargo tree --locked -p opentranslate-ffi -e normal,no-proc-macro).\n'
  printf 'Workspace path packages, proc-macro packages and build-time-only\n'
  printf 'packages are not linked into the app and are not listed.\n\n'
  listed=0
  mpl_count=0
  without_license_file=0
  mpl_crates=''
  while IFS='|' read -r package license; do
    if [[ "$package" == *"("* ]]; then
      continue
    fi
    name=${package%% *}
    rest=${package#* }
    crate_version=${rest%% *}
    crate_version=${crate_version#v}
    crate_dir=$(ls -d "$cargo_home"/registry/src/*/"$name-$crate_version" 2>/dev/null | head -n 1 || true)
    [ -d "$crate_dir" ] || fail "no registry source for $name-$crate_version"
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
        [ -n "$repository" ] || fail "no repository url in the manifest of $name-$crate_version"
        printf 'The package ships no license text file. Its license is the\n'
        printf 'Mozilla Public License 2.0, reproduced once at the end of\n'
        printf 'this file. Under section 3.2 of that license the Source\n'
        printf 'Code Form is available at %s and as the published package\n' "$repository"
        printf 'at https://crates.io/crates/%s/%s .\n' "$name" "$crate_version"
        mpl_crates="$mpl_crates$name v$crate_version: $repository and https://crates.io/crates/$name/$crate_version\n"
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
    printf 'macos/Resources/MPL-2.0.txt.\n\n'
    cat "$MPL_LICENSE_FILE"
  fi
} > "$staging/$APP_NAME/Contents/Resources/$NOTICES_NAME"

codesign --force --deep --sign - "$staging/$APP_NAME"
codesign -dvv "$staging/$APP_NAME" 2>&1
codesign --verify --deep --strict --verbose=2 "$staging/$APP_NAME" 2>&1 \
  || fail "the ad-hoc signature does not verify"

mkdir -p "$OUT_DIR"
dmg_path="$OUT_DIR/${PACKAGE_BASE_NAME}-${version}-mac-${ARCHITECTURE}.dmg"
hdiutil create \
  -volname "$PRODUCT_NAME $version" \
  -srcfolder "$staging" \
  -format UDZO \
  -fs HFS+ \
  -ov \
  -o "$dmg_path" >/dev/null

printf 'build-dmg: bundle-id=%s version=%s\n' "$bundle_id" "$version"
printf '%s\n' "$dmg_path"
