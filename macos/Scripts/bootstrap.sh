#!/usr/bin/env bash
set -euo pipefail

MACOS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

bash "$MACOS_DIR/Scripts/build-core.sh"
cd "$MACOS_DIR"
xcodegen generate --spec project.yml
