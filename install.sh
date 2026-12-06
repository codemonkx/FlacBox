#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT_DIR"

pkill -x flacbox || true
npm run tauri build -- --no-bundle

BIN_SRC="$ROOT_DIR/src-tauri/target/release/flacbox"
ICON_SRC="$ROOT_DIR/src-tauri/icons/128x128.png"
LOCAL_BIN="$HOME/.local/bin/flacbox"
LOCAL_ICON="$HOME/.local/share/icons/hicolor/128x128/apps/flacbox.png"
DESKTOP_DIR="$HOME/.local/share/applications"
DESKTOP_FILE="$DESKTOP_DIR/flacbox.desktop"

install -Dm755 "$BIN_SRC" "$LOCAL_BIN"

if [ -e /usr/local/bin/flacbox ]; then
  if [ -w /usr/local/bin/flacbox ]; then
    install -Dm755 "$BIN_SRC" /usr/local/bin/flacbox
  elif command -v sudo >/dev/null 2>&1; then
    sudo install -Dm755 "$BIN_SRC" /usr/local/bin/flacbox
  fi
fi

install -Dm644 "$ICON_SRC" "$LOCAL_ICON"

mkdir -p "$DESKTOP_DIR"
cat > "$DESKTOP_FILE" <<EOF
[Desktop Entry]
Name=FlacBox
Exec=$LOCAL_BIN
Icon=flacbox
Type=Application
Categories=AudioVideo;Audio;Player;
StartupWMClass=flacbox
EOF

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$DESKTOP_DIR"
fi

echo "Installed FlacBox to $LOCAL_BIN"

