#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT_DIR"

pkill -x flacbox || true
pkill -x flacbox-native || true

cargo build --release --manifest-path flacbox-native/Cargo.toml

BIN_SRC="$ROOT_DIR/flacbox-native/target/release/flacbox-native"
if [ -x "$ROOT_DIR/flacbox-native/target/release/flacbox" ]; then
  BIN_SRC="$ROOT_DIR/flacbox-native/target/release/flacbox"
fi

ICON_SRC="$ROOT_DIR/src-tauri/icons/128x128@2x.png"
if [ ! -f "$ICON_SRC" ]; then
  ICON_SRC="$ROOT_DIR/src-tauri/icons/icon.png"
fi

LOCAL_BIN="$HOME/.local/bin/flacbox"
LOCAL_ICON="$HOME/.local/share/icons/hicolor/256x256/apps/flacbox.png"
DESKTOP_DIR="$HOME/.local/share/applications"
DESKTOP_FILE="$DESKTOP_DIR/flacbox.desktop"

if [ -w /usr/local/bin ]; then
  install -Dm755 "$BIN_SRC" /usr/local/bin/flacbox
  INSTALL_BIN="/usr/local/bin/flacbox"
else
  install -Dm755 "$BIN_SRC" "$LOCAL_BIN"
  INSTALL_BIN="$LOCAL_BIN"
fi

install -Dm644 "$ICON_SRC" "$LOCAL_ICON"

mkdir -p "$DESKTOP_DIR"
cat > "$DESKTOP_FILE" <<EOF
[Desktop Entry]
Name=FlacBox
Comment=Pure-Rust Bit-Perfect Audio Player
Exec=$INSTALL_BIN %U
Icon=flacbox
Type=Application
Categories=AudioVideo;Audio;Player;
StartupWMClass=flacbox
StartupNotify=false
EOF

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$DESKTOP_DIR"
fi

echo "Installed FlacBox to $INSTALL_BIN"
echo "Installed icon to $LOCAL_ICON"
echo "Wrote desktop entry to $DESKTOP_FILE"
