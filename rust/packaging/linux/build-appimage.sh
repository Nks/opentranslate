#!/usr/bin/env bash
set -euo pipefail
umask 022

BUILD_SCRIPT_NAME="build-appimage"
. "$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)/linux-package-common.sh"
. "$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)/appimage-libraries.sh"

APPIMAGETOOL_NAME="appimagetool-x86_64.AppImage"
APPIMAGETOOL_URL="https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage"
APPIMAGETOOL_SHA256="ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0"
APPIMAGETOOL_SIZE=15092216
RUNTIME_NAME="runtime-x86_64"
RUNTIME_URL="https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64"
RUNTIME_SHA256="2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d"
RUNTIME_SIZE=944632
EXCLUDELIST_NAME="excludelist-15a64c2"
EXCLUDELIST_URL="https://raw.githubusercontent.com/AppImage/pkg2appimage/15a64c20dc23a0154622ba25829364323903b6b5/excludelist"
EXCLUDELIST_SHA256="50db0f894f34b169c47a5cbc0c17dbab61e9edebca5bc8269a1e6ac1bf4bdad9"
EXCLUDELIST_SIZE=11859

usage() {
  cat <<'USAGE'
usage: build-appimage.sh [--help]

Builds the OpenTranslate Desktop AppImage, on Ubuntu 22.04, as a
non-root user, from the root of a checkout:

  rust/packaging/linux/build-appimage.sh

It refuses to run on any other OS release or architecture. The
build needs these Ubuntu packages: build-essential, pkg-config,
libgtk-4-dev, libadwaita-1-dev, dpkg-dev, desktop-file-utils,
squashfs-tools, patchelf, libglib2.0-bin, librsvg2-common,
dconf-gsettings-backend, adwaita-icon-theme,
gsettings-desktop-schemas, fontconfig-config, shared-mime-info,
curl. The pinned Rust toolchain must be on PATH.

It does six things:

  1. cargo build --release --locked -p opentranslate-linux into
     rust/target.
  2. Downloads appimagetool 1.9.1, the type2 runtime 20251108 and
     the AppImage project excludelist pinned to pkg2appimage commit
     15a64c2, verifying each against the SHA-256 and size in this
     script, into a reusable cache directory (APPIMAGE_TOOL_CACHE).
  3. Stages a self-contained AppDir with fixed 0644 file and 0755
     directory modes: the stripped binary in usr/bin with an RPATH
     of $ORIGIN/../lib set by patchelf, so no LD_LIBRARY_PATH is
     needed and none leaks into child processes; the library
     closure of the binary, GIO modules and GdkPixbuf loaders in
     usr/lib, except the GNU C library family, the dynamic loader
     and every file name on the excludelist, which the host system
     is expected to provide, with a loaders.cache whose paths are
     rewritten to the mount directory by AppRun at startup; the
     dconf GSettings module; all GSettings schemas of the build
     system, freshly compiled; the fontconfig configuration files;
     the shared MIME database; the Adwaita icon theme; the sized
     PNGs of rust/linux/assets/icons under usr/share/icons/hicolor;
     the GNOME
     desktop entry at the root and in usr/share/applications; and
     in usr/share/doc the copyright with the project license,
     CHANGELOG.md and a third-party notices file listing the
     statically linked crates and, separately, every bundled
     Ubuntu 22.04 package with its copyright file. A file whose
     owning package cannot be found, and a bundled package without
     a copyright file, are build failures, as is any library the
     build host cannot resolve with ldd, and as is any bundled
     shared object carrying its own RUNPATH, which would hide the
     binary's RPATH for its own dependencies.
  4. Writes an AppRun that points GTK at the bundled icon themes,
     schemas, Pixbuf loaders, GIO modules, MIME database and
     fontconfig configuration, prepends them to the session's
     XDG_DATA_DIRS or the XDG base directories when it is unset,
     redirects GTK's module search into the AppDir with GTK_PATH
     and GTK_EXE_PREFIX so host GTK 4 modules are never loaded
     into the bundled one, generates the Pixbuf loader cache with
     absolute paths in a private per-launch directory removed
     after the app exits, records its pid and its pid namespace
     there and holds a lock file the app inherits, and at start
     removes this user's earlier per-launch directories whose
     recorded namespace matches, whose recorded pid is gone and
     whose lock is free, skipping symlinks, foreign or unrecorded
     namespaces and entries it cannot remove. It exits 130 on
     SIGINT and 143 on SIGTERM after stopping the app, escalating
     TERM to KILL if the app is still alive after 10 seconds, and
     removing its directory; when SIGINT is ignored on entry (a
     background job started without job control), bash cannot trap
     it and 130 cannot be produced. AppRun uses flock from
     util-linux if present; without it the launch proceeds and the
     start-up sweep removes nothing. Libraries are found through
     the binary's RPATH, not through LD_LIBRARY_PATH. Fonts stay
     the system ones.
  5. Packs it with appimagetool (zstd squashfs, pinned runtime)
     into rust/packaging/linux/out/OpenTranslate_Desktop_<version>
     -x86_64.AppImage, printing its path and size.
  6. Prints the excludelist entries that matched the closure, so
     each build records which host libraries it relies on.

Version comes from [workspace.package]. The result runs on an
x86_64 desktop with no GTK 4 or libadwaita installed, on hosts
that provide the excludelist libraries of the AppImage project.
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

require_ubuntu_2204 "the AppImage"
require_nonroot
[ "$(dpkg --print-architecture)" = "amd64" ] || fail "the AppImage is built for x86_64 on amd64 hosts, found $(dpkg --print-architecture)"

require_tools cargo strip install ldd realpath readlink readelf dpkg dpkg-query dpkg-architecture patchelf curl sha256sum mksquashfs glib-compile-schemas flock
check_repository_files

multiarch=$(dpkg-architecture -qDEB_HOST_MULTIARCH)
pixbuf_query=$(command -v gdk-pixbuf-query-loaders || true)
[ -n "$pixbuf_query" ] || pixbuf_query="/usr/lib/$multiarch/gdk-pixbuf-2.0/gdk-pixbuf-query-loaders"
[ -x "$pixbuf_query" ] || fail "missing tool on PATH: gdk-pixbuf-query-loaders"

workspace_version=$(get_workspace_version)
[ -n "$workspace_version" ] || fail "no workspace version in rust/Cargo.toml"

build_release_binary

tool_cache=${APPIMAGE_TOOL_CACHE:-"$HOME/.cache/opentranslate-desktop-appimage-tools"}
mkdir -p "$tool_cache"
fetch_pinned() {
  local name=$1 url=$2 expected_sha=$3 expected_size=$4
  local target="$tool_cache/$name"
  if [ -f "$target" ] && [ "$(stat -c %s "$target")" = "$expected_size" ] \
    && printf '%s  %s\n' "$expected_sha" "$target" | sha256sum -c - >/dev/null 2>&1; then
    return 0
  fi
  curl -fsSL --retry 3 "$url" -o "$target.downloading"
  [ "$(stat -c %s "$target.downloading")" = "$expected_size" ] || fail "wrong size for $name from $url"
  printf '%s  %s\n' "$expected_sha" "$target.downloading" | sha256sum -c - >/dev/null \
    || fail "checksum mismatch for $name from $url"
  mv "$target.downloading" "$target"
}
fetch_pinned "$APPIMAGETOOL_NAME" "$APPIMAGETOOL_URL" "$APPIMAGETOOL_SHA256" "$APPIMAGETOOL_SIZE"
fetch_pinned "$RUNTIME_NAME" "$RUNTIME_URL" "$RUNTIME_SHA256" "$RUNTIME_SIZE"
fetch_pinned "$EXCLUDELIST_NAME" "$EXCLUDELIST_URL" "$EXCLUDELIST_SHA256" "$EXCLUDELIST_SIZE"
chmod 0755 "$tool_cache/$APPIMAGETOOL_NAME"

workdir=$(mktemp -d /tmp/translator-rn-pkgappimage-build.XXXXXX)
trap 'rm -rf "$workdir"' EXIT
appdir="$workdir/AppDir"
packages_file="$workdir/packages.txt"
excluded_lines_file="$workdir/excluded-lines.txt"
: > "$packages_file"
: > "$excluded_lines_file"
load_excludelist "$tool_cache/$EXCLUDELIST_NAME"

install -d -m 0755 "$appdir/usr/bin" "$appdir/usr/lib"
install -m 0755 "$CARGO_TARGET_DIR/release/$BINARY_NAME" "$appdir/usr/bin/$BINARY_NAME"
strip --strip-unneeded --remove-section=.comment "$appdir/usr/bin/$BINARY_NAME"
patchelf --force-rpath --set-rpath '$ORIGIN/../lib' "$appdir/usr/bin/$BINARY_NAME"
binary_resolved=$(realpath "$appdir/usr/bin/$BINARY_NAME")
pre_staged[$binary_resolved]=1
seen[$binary_resolved]=1
pending+=("$binary_resolved")

stage_gio_modules
stage_pixbuf_loaders "$pixbuf_query"
drain_pending
report_excluded_libraries
assert_no_runpath

stage_schemas
stage_fonts
stage_mime_and_icons

stage_icons "$appdir"
install -d -m 0755 "$appdir/usr/share/applications"
stage_desktop_entry "$appdir/usr/share/applications/$APPLICATION_ID.desktop"
stage_desktop_entry "$appdir/$APPLICATION_ID.desktop"
install -m 0644 "$ICONS_DIR/512x512.png" "$appdir/$APPLICATION_ID.png"

doc_dir="$appdir/usr/share/doc/$PACKAGE_NAME"
install -d -m 0755 "$doc_dir"
write_license_copyright "$doc_dir/copyright"
install -m 0644 "$REPO_ROOT/CHANGELOG.md" "$doc_dir/CHANGELOG.md"
crate_tree=$(get_crate_tree)
generate_crate_notices "$doc_dir/third-party-notices.txt" "$crate_tree"
write_bundled_package_notices "$doc_dir/third-party-notices.txt"

cat > "$appdir/AppRun" <<APPRUN
#!/usr/bin/env bash
set -euo pipefail
APPDIR="\${APPDIR:-\$(dirname -- "\$(readlink -f -- "\$0")")}"
export APPDIR
export XDG_DATA_DIRS="\$APPDIR/usr/share:\${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
export FONTCONFIG_FILE="\$APPDIR/etc/fonts/fonts.conf"
export FONTCONFIG_PATH="\$APPDIR/etc/fonts"
export GTK_PATH="\$APPDIR/usr/lib/gtk-4.0"
export GTK_EXE_PREFIX="\$APPDIR/usr"
export GIO_MODULE_DIR="\$APPDIR/usr/lib/gio/modules"
pixbuf_dir="\$APPDIR/usr/lib/gdk-pixbuf-2.0/2.10.0"
base_dir="\${XDG_RUNTIME_DIR:-\${TMPDIR:-/tmp}}"
pid_ns=\$(readlink /proc/self/ns/pid 2>/dev/null || true)
if [ -n "\$pid_ns" ] && [ -d /proc/self ]; then
  for stale_dir in "\$base_dir"/opentranslate-desktop.*; do
    [ -L "\$stale_dir" ] && continue
    [ -d "\$stale_dir" ] || continue
    [ -O "\$stale_dir" ] || continue
    recorded_ns=\$(cat "\$stale_dir/pid_namespace" 2>/dev/null) || continue
    [ "\$recorded_ns" = "\$pid_ns" ] || continue
    stale_pid=\$(cat "\$stale_dir/apprun.pid" 2>/dev/null) || continue
    case "\$stale_pid" in
      '' | *[!0-9]*) continue ;;
    esac
    [ -d "/proc/\$stale_pid" ] && continue
    flock -n "\$stale_dir/lock" true 2>/dev/null || continue
    rm -rf -- "\$stale_dir" 2>/dev/null || true
  done
fi
cache_dir=''
cleanup_cache() {
  if [ -n "\$cache_dir" ]; then
    rm -rf -- "\$cache_dir" 2>/dev/null || true
  fi
}
trap cleanup_cache EXIT
app_pid=''
app_alive() {
  kill -0 "\$target" 2>/dev/null || return 1
  if [ -r "/proc/\$target/stat" ]; then
    ! grep -qE '\) (Z|X)' "/proc/\$target/stat"
  fi
}
stop_app() {
  target=\${app_pid:-\${!:-}}
  if [ -n "\$target" ]; then
    kill -TERM "\$target" 2>/dev/null || true
    ticks=0
    while app_alive; do
      sleep 1
      ticks=\$((ticks + 1))
      [ "\$ticks" -lt 10 ] || break
    done
    if app_alive; then
      kill -KILL "\$target" 2>/dev/null || true
      sleep 1
    fi
  fi
}
trap 'stop_app; exit 130' INT
trap 'stop_app; exit 143' TERM
cache_dir=\$(mktemp -d "\$base_dir/opentranslate-desktop.XXXXXX")
printf '%s\n' "\$\$" > "\$cache_dir/apprun.pid"
printf '%s\n' "\$pid_ns" > "\$cache_dir/pid_namespace"
exec 9>"\$cache_dir/lock"
flock -x -n 9 || true
tmp_module_file=\$(mktemp "\$cache_dir/loaders.XXXXXX")
sed "s|@APPDIR@|\$APPDIR|g" "\$pixbuf_dir/loaders.cache" > "\$tmp_module_file"
mv "\$tmp_module_file" "\$cache_dir/gdk-pixbuf-loaders.cache"
export GDK_PIXBUF_MODULE_FILE="\$cache_dir/gdk-pixbuf-loaders.cache"
"\$APPDIR/usr/bin/$BINARY_NAME" "\$@" &
app_pid=\$!
wait "\$app_pid"
exit \$?
APPRUN
chmod 0755 "$appdir/AppRun"

mkdir -p "$OUT_DIR"
appimage_path="$OUT_DIR/${PRODUCT_NAME// /_}-${workspace_version}-x86_64.AppImage"
( cd "$workdir" && "$tool_cache/$APPIMAGETOOL_NAME" --appimage-extract >/dev/null )
chmod 0755 "$workdir/squashfs-root/usr/bin/appimagetool"
ARCH=x86_64 VERSION="$workspace_version" \
  "$workdir/squashfs-root/usr/bin/appimagetool" --runtime-file "$tool_cache/$RUNTIME_NAME" "$appdir" "$appimage_path"
printf '%s\n' "$appimage_path"
ls -l "$appimage_path"
