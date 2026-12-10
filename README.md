# FlacBox

A native Linux desktop music player built for local lossless audio libraries.

## Features

- **Bit-Perfect & Gapless Audio** — Direct ALSA hardware output (`hw:X,Y`) and PipeWire rate-matched playback with background pre-decoding for zero-gap transitions between matching tracks, plus a live Signal Path inspector popover on the player bar.
- **Full-Bleed Artwork-Driven UI** — Edge-to-edge dominant-palette color washes on Album Detail and synced Lyrics views, an auto-hiding floating curved glass sidebar, and responsive square-artwork grids for Albums, Recently Added, and Songs.
- **Daily-Driver Polish** — Hover-scroll volume control with transient HUD pill, right-click card context menus (`Play Now`, `Play Next`, `Add to Queue`, `Go to Album`), and an animated crimson equalizer indicator on the active track/album.
- **Live Folder Watcher** — Recursive background filesystem watcher (`notify`) with a 1.5s debounce for automatic incremental rescans without interrupting playback.
- **Desktop Integration & Efficiency** — `org.mpris.MediaPlayer2.flacbox` D-Bus media controls, single-instance Unix socket guard with CLI file opening, `~/.config/flacbox/session.json` persistence, and event-driven repaint scheduling for near-zero idle CPU/GPU usage.

## Downloads

Prebuilt binaries for Windows and Linux are published on the [GitHub Releases](https://github.com/codemonkx/FlacBox/releases) page:

| Platform | File | Best For |
| --- | --- | --- |
| Windows | `FlacBox-Windows-x64.exe` | Single-click portable executable (double-click to run) |
| Windows | `FlacBox-Windows-x64.zip` | Full install with Start Menu shortcut + `PATH` (`install.ps1`) |
| Linux (Debian / Ubuntu / Mint) | `FlacBox-Linux-x64.deb` | System install (`sudo apt install ./FlacBox-Linux-x64.deb`) |
| Linux (Arch / Fedora / openSUSE) | `FlacBox-Linux-x64.AppImage` | Universal portable executable (`chmod +x` and run on any distro) |
| Linux (Archive) | `FlacBox-Linux-x64.tar.gz` | Manual install / build script (`install.sh` + `uninstall.sh`) |

## Tech Stack

- **Language & UI:** Rust (2024 edition), `egui` / `eframe` (`wgpu`)
- **Audio Engine:** Native ALSA (`alsa`), `rtrb` lock-free SPSC ring buffers, `symphonia` decoder
- **Library & System:** SQLite (`rusqlite`), `lofty` metadata reader, `notify` filesystem watcher, `zbus` MPRIS2 D-Bus server

## How to Install

### Prerequisites

Install the C toolchain, `pkg-config`, ALSA development headers, and D-Bus development headers for your distribution:

**Debian / Ubuntu**
```bash
sudo apt update && sudo apt install -y build-essential pkg-config libasound2-dev libdbus-1-dev
```

**Arch / CachyOS / Manjaro**
```bash
sudo pacman -S --needed base-devel pkgconf alsa-lib dbus
```

**Fedora / RHEL**
```bash
sudo dnf install -y gcc pkgconf-pkg-config alsa-lib-devel dbus-devel
```

**openSUSE**
```bash
sudo zypper install -y gcc pkg-config alsa-devel dbus-1-devel
```

**Rust** (if `cargo` / `rustc` are not installed):
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### Build & Install

```bash
git clone https://github.com/codemonkx/FlacBox.git
cd FlacBox
chmod +x install.sh && ./install.sh
```

`install.sh` verifies all required toolchain and system headers up front, builds the stripped release binary, installs it to `~/.local/bin/flacbox` (or `/usr/local/bin/flacbox` if writable), and registers the desktop launcher entry and icon.

### Windows Installation

FlacBox supports **WASAPI Exclusive** bit-perfect output and **Windows SMTC** hardware media keys / volume flyout integration.

From a release archive (or cloned repository with Rust + Visual Studio C++ Build Tools installed):

```powershell
powershell -ExecutionPolicy Bypass -File .\install.ps1
```

This installs `flacbox.exe` to `%LOCALAPPDATA%\Programs\FlacBox\flacbox.exe`, adds it to your user `PATH`, and creates a Start Menu shortcut.

### Uninstall

```bash
# Linux
chmod +x uninstall.sh && ./uninstall.sh
```

```powershell
# Windows
powershell -ExecutionPolicy Bypass -File .\uninstall.ps1
```

Pass `--purge` (Linux) or `-Purge` (Windows) to also remove cached library index, artwork cache, and session state. Your music files are never touched.
