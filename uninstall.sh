#!/usr/bin/env bash
set -euo pipefail

pkill -x flacbox || true

LOCAL_BIN="$HOME/.local/bin/flacbox"
LOCAL_ICON="$HOME/.local/share/icons/hicolor/128x128/apps/flacbox.png"
DESKTOP_DIR="$HOME/.local/share/applications"
DESKTOP_FILE="$DESKTOP_DIR/flacbox.desktop"

rm -f "$LOCAL_BIN" "$LOCAL_ICON" "$DESKTOP_FILE"

if [ -e /usr/local/bin/flacbox ]; then
  if [ -w /usr/local/bin/flacbox ]; then
    rm -f /usr/local/bin/flacbox
  elif command -v sudo >/dev/null 2>&1; then
    sudo rm -f /usr/local/bin/flacbox
  fi
fi

if command -v update-desktop-database >/dev/null 2>&1 && [ -d "$DESKTOP_DIR" ]; then
  update-desktop-database "$DESKTOP_DIR"
fi

echo "Uninstalled FlacBox."

