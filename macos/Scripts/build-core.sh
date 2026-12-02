#!/usr/bin/env bash
set -euo pipefail

MACOS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RUST_DIR="$(cd "$MACOS_DIR/../rust" && pwd)"
TARGET_TRIPLE="aarch64-apple-darwin"

MODE="production"
if [[ "${1:-}" == "--test-vault" ]]; then
  MODE="test-vault"
elif [[ "${1:-}" == "--configuration" ]]; then
  if [[ "${2:-}" == "UITest" ]]; then
    MODE="test-vault"
  fi
fi

if [[ "$MODE" == "test-vault" ]]; then
  ARTIFACT_DIR="$MACOS_DIR/build/core/test-vault"
  GENERATED_DIR="$MACOS_DIR/build/generated-test-vault"
else
  ARTIFACT_DIR="$MACOS_DIR/build/core/production"
  GENERATED_DIR="$MACOS_DIR/build/generated"
fi

mkdir -p "$ARTIFACT_DIR"

install_if_changed() {
  if [[ -f "$2" ]] && cmp -s "$1" "$2"; then
    rm -f "$1"
  else
    mv -f "$1" "$2"
  fi
}

(
  cd "$RUST_DIR"
  if [[ "$MODE" == "test-vault" ]]; then
    cargo build --release --locked -p opentranslate-ffi --lib --target "$TARGET_TRIPLE" \
      --features test-vault
  else
    cargo build --release --locked -p opentranslate-ffi --lib --target "$TARGET_TRIPLE"
  fi
)

LIB_NAME="libopentranslate_ffi.a"
BUILT_LIB="$RUST_DIR/target/$TARGET_TRIPLE/release/$LIB_NAME"
DESTINED_LIB="$ARTIFACT_DIR/$LIB_NAME"
cp "$BUILT_LIB" "$DESTINED_LIB.tmp"
install_if_changed "$DESTINED_LIB.tmp" "$DESTINED_LIB"

GEN_TMP="$GENERATED_DIR.tmp"
rm -rf "$GEN_TMP"
mkdir -p "$GEN_TMP"

(
  cd "$RUST_DIR"
  cargo run --release --locked -p opentranslate-ffi --bin uniffi-bindgen -- generate \
    --library "$DESTINED_LIB" --language swift --out-dir "$GEN_TMP"
)

mkdir -p "$GENERATED_DIR"
for generated_file in "$GEN_TMP"/*; do
  install_if_changed "$generated_file" "$GENERATED_DIR/$(basename "$generated_file")"
done
rmdir "$GEN_TMP"

if [[ "$MODE" == "test-vault" ]]; then
  MEMBERSHIP_DIR="$MACOS_DIR/build/generated"
  mkdir -p "$MEMBERSHIP_DIR"
  for generated_file in "$GENERATED_DIR"/*; do
    target_file="$MEMBERSHIP_DIR/$(basename "$generated_file")"
    if ! cmp -s "$generated_file" "$target_file"; then
      cp -f "$generated_file" "$target_file"
    fi
  done
fi

echo "build-core: mode=$MODE lib=$DESTINED_LIB generated=$GENERATED_DIR"
