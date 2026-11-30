#!/usr/bin/env bash
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN="${SCRIPT_DIR}/lumiere-viewer"
if [ ! -f "$BIN" ]; then
  BIN="${SCRIPT_DIR}/../../native/target/release/lumiere-native"
fi
chmod +x "$BIN"
"$BIN" --install
if [ "${1:-}" = "--default" ]; then
  "$BIN" --set-default
fi
echo "Lumiere Viewer installed. Run '$BIN --set-default' to make it your default image viewer."
