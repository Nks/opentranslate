#!/usr/bin/env bash
set -euo pipefail

excluded_lines_file=""
packages_file=""
appdir=""
multiarch=""
declare -A seen=()
declare -A pre_staged=()
declare -a pending=()
declare -a excluded_entries=()

load_excludelist() {
  local line entry
  while IFS= read -r line; do
    line=${line%%#*}
    line=${line//[[:space:]]/}
    [ -n "$line" ] && excluded_entries+=("$line")
  done < "$1"
}

matches_excludelist() {
  local name=$1 entry
  for entry in "${excluded_entries[@]}"; do
    if [ "$name" = "$entry" ] || [[ "$name" == "$entry".* ]]; then
      printf '%s %s\n' "$name" "$entry" >> "$excluded_lines_file"
      return 0
    fi
  done
  return 1
}

record_package_of() {
  local path=$1 resolved owner candidate
  local -a forms
  resolved=$(realpath "$path")
  forms=("$resolved")
  case "$resolved" in
    /usr/lib/*) forms+=("/${resolved#/usr/}") ;;
    /lib/*) forms+=("/usr/${resolved#/}") ;;
  esac
  for candidate in "${forms[@]}"; do
    owner=$(dpkg -S -- "$candidate" 2>/dev/null | head -n 1 | sed 's/: .*//; s/:[^.]*$//' || true)
    if [ -n "$owner" ]; then
      printf '%s\n' "$owner" >> "$packages_file"
      return 0
    fi
  done
  fail "no owning Ubuntu package found for $resolved"
}

is_base_system_library() {
  [[ "$1" =~ ^(ld-linux|ld\.so|linux-vdso|libc\.so|libm\.so|libmvec|libdl\.so|libpthread\.so|librt\.so|libresolv\.so|libutil\.so|libanl\.so|libnss_|libBrokenLocale|libthread_db|libmemusage|libpcprofile|libSegFault|libsegfault|libgcc_s\.so) ]]
}

consider_file() {
  local path=$1
  local name=${path##*/}
  if is_base_system_library "$name"; then
    return 0
  fi
  if matches_excludelist "$name"; then
    return 0
  fi
  if [ -n "${seen[$path]:-}" ]; then
    return 0
  fi
  seen[$path]=1
  pending+=("$path")
}

trace_libraries_of() {
  local ldd_out dep missing
  ldd_out=$(ldd "$1")
  missing=$(printf '%s\n' "$ldd_out" | awk '$3 == "not" && $4 == "found" { print $1 }')
  if [ -n "$missing" ]; then
    fail "unresolved library dependencies of $1: $(printf '%s ' $missing)"
  fi
  while IFS= read -r dep; do
    consider_file "$dep"
  done < <(printf '%s\n' "$ldd_out" | awk '$3 ~ /^\// { print $3 }')
}

drain_pending() {
  local current name
  while [ ${#pending[@]} -gt 0 ]; do
    current=${pending[0]}
    pending=("${pending[@]:1}")
    name=${current##*/}
    if [ -z "${pre_staged[$current]:-}" ] && [ ! -e "$appdir/usr/lib/$name" ]; then
      install -m 0644 "$current" "$appdir/usr/lib/$name"
      record_package_of "$current"
    fi
    trace_libraries_of "$current"
  done
}

stage_gio_modules() {
  local stage_gio_dir="$appdir/usr/lib/gio/modules"
  local gio_module gio_resolved
  install -d -m 0755 "$stage_gio_dir"
  if [ -d "/usr/lib/$multiarch/gio/modules" ]; then
    while IFS= read -r gio_module; do
      install -m 0644 "$gio_module" "$stage_gio_dir/${gio_module##*/}"
      record_package_of "$gio_module"
      gio_resolved=$(realpath "$gio_module")
      pre_staged[$gio_resolved]=1
      consider_file "$gio_module"
    done < <(find "/usr/lib/$multiarch/gio/modules" -maxdepth 1 \( -type f -o -type l \) \
      \( -name '*.so' -o -name '*.so.*' \) -printf '%p\n')
  fi
}

stage_pixbuf_loaders() {
  local pixbuf_query=$1
  local stage_pixbuf_dir="$appdir/usr/lib/gdk-pixbuf-2.0/2.10.0"
  local pixbuf_loader loader_resolved
  if [ -d "/usr/lib/$multiarch/gdk-pixbuf-2.0/2.10.0/loaders" ]; then
    install -d -m 0755 "$stage_pixbuf_dir/loaders"
    while IFS= read -r pixbuf_loader; do
      install -m 0644 "$pixbuf_loader" "$stage_pixbuf_dir/loaders/${pixbuf_loader##*/}"
      record_package_of "$pixbuf_loader"
      loader_resolved=$(realpath "$pixbuf_loader")
      pre_staged[$loader_resolved]=1
      consider_file "$pixbuf_loader"
    done < <(find "/usr/lib/$multiarch/gdk-pixbuf-2.0/2.10.0/loaders" -maxdepth 1 \( -type f -o -type l \) -name 'libpixbufloader-*.so' -printf '%p\n')
    GDK_PIXBUF_MODULEDIR="$stage_pixbuf_dir/loaders" "$pixbuf_query" \
      | sed "s|$appdir|@APPDIR@|g" > "$stage_pixbuf_dir/loaders.cache"
    chmod 0644 "$stage_pixbuf_dir/loaders.cache"
  fi
}

stage_schemas() {
  local schema_dir="$appdir/usr/share/glib-2.0/schemas"
  local schema_xml
  install -d -m 0755 "$schema_dir"
  for schema_xml in /usr/share/glib-2.0/schemas/*.xml; do
    if [ -f "$schema_xml" ]; then
      install -m 0644 "$schema_xml" "$schema_dir/${schema_xml##*/}"
      record_package_of "$schema_xml"
    fi
  done
  glib-compile-schemas "$schema_dir"
}

stage_fonts() {
  local fonts_conf_dir="$appdir/etc/fonts"
  local fontconfig_conf
  install -d -m 0755 "$fonts_conf_dir/conf.d"
  if [ -f /etc/fonts/fonts.conf ]; then
    install -m 0644 /etc/fonts/fonts.conf "$fonts_conf_dir/fonts.conf"
    record_package_of /etc/fonts/fonts.conf
  fi
  for fontconfig_conf in /etc/fonts/conf.d/*.conf; do
    if [ -f "$fontconfig_conf" ]; then
      install -m 0644 "$fontconfig_conf" "$fonts_conf_dir/conf.d/${fontconfig_conf##*/}"
      record_package_of "$fontconfig_conf"
    fi
  done
}

stage_mime_and_icons() {
  if [ -f /usr/share/mime/mime.cache ]; then
    install -d -m 0755 "$appdir/usr/share/mime"
    install -m 0644 /usr/share/mime/mime.cache "$appdir/usr/share/mime/mime.cache"
    record_package_of /usr/share/mime/packages/freedesktop.org.xml
  fi
  install -d -m 0755 "$appdir/usr/share/icons"
  cp -a "/usr/share/icons/Adwaita" "$appdir/usr/share/icons/"
  find "$appdir/usr/share/icons/Adwaita" -type d -exec chmod 0755 {} +
  find "$appdir/usr/share/icons/Adwaita" -type f -exec chmod 0644 {} +
  record_package_of /usr/share/icons/Adwaita/index.theme
}

write_bundled_package_notices() {
  local target=$1
  local bundled_package package_version package_copyright
  {
    printf '\nBundled system libraries and data\n\n'
    printf 'This AppImage bundles the following Ubuntu 22.04 packages so that\n'
    printf 'the application runs with no GTK 4 or libadwaita installed.\n'
    printf 'Libraries on the pinned AppImage excludelist are not bundled and\n'
    printf 'are expected from the host.\n'
    printf 'The copyright and license terms of each follow.\n\n'
    while IFS= read -r bundled_package; do
      if [ -n "$bundled_package" ]; then
        package_version=$(dpkg-query -W -f '${Version}' "$bundled_package" 2>/dev/null || printf 'unknown')
        package_copyright=$(dpkg -L "$bundled_package" 2>/dev/null | grep -m1 '/usr/share/doc/[^/]*/copyright$' || true)
        [ -n "$package_copyright" ] || fail "bundled package $bundled_package has no copyright file"
        printf -- '-- %s (%s) --\n\n' "$bundled_package" "$package_version"
        cat "$package_copyright"
        printf '\n'
      fi
    done < <(sort -u "$packages_file")
  } >> "$target"
}

report_excluded_libraries() {
  local name entry
  while IFS=' ' read -r name entry; do
    printf 'excludelist: not bundled: %s (matches entry %s)\n' "$name" "$entry"
  done < <(sort -u "$excluded_lines_file")
}

assert_no_runpath() {
  local target count=0
  while IFS= read -r target; do
    count=$((count + 1))
    if readelf -d -- "$target" 2>/dev/null | grep -q "(RUNPATH)"; then
      fail "bundled shared object carries a RUNPATH and would hide the binary's RPATH for its dependencies: $target"
    fi
  done < <(find "$appdir/usr/lib" -type f \( -name '*.so' -o -name '*.so.*' \) -printf '%p\n')
  if readelf -d -- "$appdir/usr/bin/$BINARY_NAME" 2>/dev/null | grep -q "(RUNPATH)"; then
    fail "the staged binary carries a RUNPATH instead of the intended RPATH"
  fi
  printf 'runpath check: no RUNPATH in %s bundled shared objects or the binary\n' "$count"
}
