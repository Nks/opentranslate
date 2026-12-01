#!/usr/bin/env bash
set -euo pipefail

MACOS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RUST_DIR="$(cd "$MACOS_DIR/../rust" && pwd)"
TARGET_TRIPLE="aarch64-apple-darwin"

MODE="production"
if [[ "${1:-}" == "--test-vault" ]]; then
  MODE="test-vault"
fi

if [[ "$MODE" == "test-vault" ]]; then
  ARTIFACT_DIR="$MACOS_DIR/build/core/test-vault"
  GENERATED_DIR="$MACOS_DIR/build/generated-test-vault"
else
  ARTIFACT_DIR="$MACOS_DIR/build/core/production"
  GENERATED_DIR="$MACOS_DIR/build/generated"
fi

mkdir -p "$ARTIFACT_DIR"

(
  cd "$RUST_DIR"
  if [[ "$MODE" == "test-vault" ]]; then
    cargo build --release -p opentranslate-ffi --lib --target "$TARGET_TRIPLE" \
      --features test-vault
  else
    cargo build --release -p opentranslate-ffi --lib --target "$TARGET_TRIPLE"
  fi
)

LIB_NAME="libopentranslate_ffi.a"
BUILT_LIB="$RUST_DIR/target/$TARGET_TRIPLE/release/$LIB_NAME"
DESTINED_LIB="$ARTIFACT_DIR/$LIB_NAME"
cp "$BUILT_LIB" "$DESTINED_LIB.tmp"
mv -f "$DESTINED_LIB.tmp" "$DESTINED_LIB"

GEN_TMP="$GENERATED_DIR.tmp"
rm -rf "$GEN_TMP"
mkdir -p "$GEN_TMP"

(
  cd "$RUST_DIR"
  cargo run --release -p opentranslate-ffi --bin uniffi-bindgen -- generate \
    --library "$DESTINED_LIB" --language swift --out-dir "$GEN_TMP"
)

mkdir -p "$GENERATED_DIR"
for generated_file in "$GEN_TMP"/*; do
  mv -f "$generated_file" "$GENERATED_DIR"/
done
rmdir "$GEN_TMP"

echo "build-core: mode=$MODE lib=$DESTINED_LIB generated=$GENERATED_DIR"
