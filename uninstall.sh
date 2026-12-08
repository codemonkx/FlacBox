#!/usr/bin/env bash
set -euo pipefail

PURGE=0
for arg in "$@"; do
  case "$arg" in
    --purge)
      PURGE=1
      ;;
    -h|--help)
      echo "Usage: ./uninstall.sh [--purge]"
      echo "  --purge  Also remove cached library index, artwork cache, and session config"
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      exit 1
      ;;
  esac
done

# 1. Gracefully stop running FlacBox processes and remove leftover IPC sockets
pkill -x flacbox 2>/dev/null || true
pkill -x flacbox-native 2>/dev/null || true
sleep 0.2

rm -f "/tmp/flacbox-${USER:-default}.sock" /tmp/flacbox-*.sock 2>/dev/null || true
if [ -n "${XDG_RUNTIME_DIR:-}" ]; then
  rm -f "$XDG_RUNTIME_DIR/flacbox.sock" 2>/dev/null || true
fi
rm -f "$HOME/.cache/flacbox/instance.sock" 2>/dev/null || true

# 2. Remove installed binaries
rm -f "$HOME/.local/bin/flacbox"
if [ -e /usr/local/bin/flacbox ]; then
  if [ -w /usr/local/bin/flacbox ] || [ -w /usr/local/bin ]; then
    rm -f /usr/local/bin/flacbox
  elif command -v sudo >/dev/null 2>&1; then
    sudo rm -f /usr/local/bin/flacbox
  fi
fi

# 3. Remove desktop launcher entry and icons
DESKTOP_DIR="$HOME/.local/share/applications"
rm -f "$DESKTOP_DIR/flacbox.desktop"

ICONS_DIR="$HOME/.local/share/icons"
if [ -d "$ICONS_DIR" ]; then
  find "$ICONS_DIR" -type f -name 'flacbox*' -delete 2>/dev/null || true
fi

if command -v update-desktop-database >/dev/null 2>&1 && [ -d "$DESKTOP_DIR" ]; then
  update-desktop-database "$DESKTOP_DIR"
fi

# 4. Optional cleanup of cached index, artwork cache, and session state
if [ "$PURGE" -eq 0 ] && [ -t 0 ]; then
  printf "Also remove cached library index, artwork cache, and session config? [y/N] "
  read -r reply || reply=""
  case "$reply" in
    [yY]|[yY][eE][sS])
      PURGE=1
      ;;
  esac
fi

if [ "$PURGE" -eq 1 ]; then
  rm -rf "$HOME/.config/flacbox" "$HOME/.cache/flacbox" "$HOME/.local/share/com.flacbox.player"
  echo "Removed cached library index, artwork cache, and session config."
fi

echo "Uninstalled FlacBox. Your music files remain completely untouched."
