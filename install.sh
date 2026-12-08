#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT_DIR"

if [ -t 1 ]; then
  RED='\033[0;31m'
  GREEN='\033[0;32m'
  YELLOW='\033[1;33m'
  CYAN='\033[0;36m'
  BOLD='\033[1m'
  NC='\033[0m'
else
  RED=''
  GREEN=''
  YELLOW=''
  CYAN=''
  BOLD=''
  NC=''
fi

if ! command -v cargo >/dev/null 2>&1 || ! command -v rustc >/dev/null 2>&1; then
  if [ -f "$HOME/.cargo/env" ]; then
    # shellcheck disable=SC1091
    . "$HOME/.cargo/env"
  fi
fi

missing_rust=0
missing_sys=()

if ! command -v cargo >/dev/null 2>&1 || ! command -v rustc >/dev/null 2>&1; then
  missing_rust=1
fi

if ! command -v cc >/dev/null 2>&1 && ! command -v gcc >/dev/null 2>&1; then
  missing_sys+=("C compiler / linker (cc or gcc)")
fi

if ! command -v pkg-config >/dev/null 2>&1; then
  missing_sys+=("pkg-config")
fi

if ! (command -v pkg-config >/dev/null 2>&1 && pkg-config --exists alsa) && [ ! -f /usr/include/alsa/asoundlib.h ]; then
  missing_sys+=("ALSA development headers (alsa.pc / alsa/asoundlib.h)")
fi

if ! (command -v pkg-config >/dev/null 2>&1 && pkg-config --exists dbus-1) && [ ! -f /usr/include/dbus-1.0/dbus/dbus.h ]; then
  missing_sys+=("D-Bus development headers (dbus-1.pc / dbus/dbus.h)")
fi

if [ "$missing_rust" -eq 1 ] || [ "${#missing_sys[@]}" -gt 0 ]; then
  printf "\n${RED}${BOLD}Pre-flight dependency check failed.${NC}\n\n" >&2
  printf "${YELLOW}Missing dependencies:${NC}\n" >&2
  if [ "$missing_rust" -eq 1 ]; then
    printf "  ${RED}•${NC} Rust toolchain (cargo / rustc)\n" >&2
  fi
  for dep in "${missing_sys[@]}"; do
    printf "  ${RED}•${NC} %s\n" "$dep" >&2
  done
  printf "\n" >&2

  if [ "${#missing_sys[@]}" -gt 0 ]; then
    OS_ID=""
    OS_LIKE=""
    if [ -f /etc/os-release ]; then
      # shellcheck disable=SC1091
      . /etc/os-release
      OS_ID="${ID:-}"
      OS_LIKE="${ID_LIKE:-}"
    fi

    if command -v apt-get >/dev/null 2>&1 || [[ "$OS_ID $OS_LIKE" =~ (debian|ubuntu|pop|mint) ]]; then
      printf "${CYAN}${BOLD}Install system dependencies (Debian / Ubuntu):${NC}\n" >&2
      printf "  sudo apt update && sudo apt install -y build-essential pkg-config libasound2-dev libdbus-1-dev\n\n" >&2
    elif command -v pacman >/dev/null 2>&1 || [[ "$OS_ID $OS_LIKE" =~ (arch|cachyos|manjaro|endeavouros) ]]; then
      printf "${CYAN}${BOLD}Install system dependencies (Arch / CachyOS / Manjaro):${NC}\n" >&2
      printf "  sudo pacman -S --needed base-devel pkgconf alsa-lib dbus\n\n" >&2
    elif command -v dnf >/dev/null 2>&1 || [[ "$OS_ID $OS_LIKE" =~ (fedora|rhel|centos|rocky|alma) ]]; then
      printf "${CYAN}${BOLD}Install system dependencies (Fedora / RHEL):${NC}\n" >&2
      printf "  sudo dnf install -y gcc pkgconf-pkg-config alsa-lib-devel dbus-devel\n\n" >&2
    elif command -v zypper >/dev/null 2>&1 || [[ "$OS_ID $OS_LIKE" =~ (opensuse|suse) ]]; then
      printf "${CYAN}${BOLD}Install system dependencies (openSUSE):${NC}\n" >&2
      printf "  sudo zypper install -y gcc pkg-config alsa-devel dbus-1-devel\n\n" >&2
    else
      printf "${CYAN}${BOLD}Install system dependencies:${NC}\n" >&2
      printf "  Install a C compiler (gcc), pkg-config, ALSA dev headers (libasound2-dev / alsa-lib-devel), and D-Bus dev headers (libdbus-1-dev / dbus-devel).\n\n" >&2
    fi
  fi

  if [ "$missing_rust" -eq 1 ]; then
    printf "${CYAN}${BOLD}Install Rust (rustup):${NC}\n" >&2
    printf "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh\n\n" >&2
  fi

  exit 1
fi

printf "${GREEN}✓${NC} Pre-flight checks passed (cargo, rustc, cc, pkg-config, alsa, dbus-1)\n"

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
