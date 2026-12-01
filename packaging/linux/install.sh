#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN="${SCRIPT_DIR}/lumiere-viewer"
if [ ! -f "$BIN" ]; then
  BIN="${SCRIPT_DIR}/../../native/target/release/lumiere-native"
fi

if [ ! -f "$BIN" ]; then
  echo "[ERROR] lumiere-viewer binary not found." >&2
  exit 1
fi

chmod +x "$BIN"

case "${1:-}" in
  --uninstall)
    "$BIN" --uninstall
    echo "Lumiere Viewer uninstalled."
    ;;
  --default)
    "$BIN" --install
    "$BIN" --set-default
    echo "Lumiere Viewer installed and set as default image viewer."
    ;;
  --help|-h)
    echo "Usage: ./install.sh [--default | --uninstall]"
    ;;
  *)
    "$BIN" --install
    echo "Installed! Run '$HOME/.local/bin/lumiere-viewer --set-default' to set as default viewer."
    ;;
esac
