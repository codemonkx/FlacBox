# FlacBox

A fast, native local lossless music player for Linux built with Tauri v2, Rust, and React.

[![FlacBox Interactive Preview](./assets/screen-lyrics.png)](https://codemonkx.github.io/FlacBox/)

[![Interactive Live Preview](https://img.shields.io/badge/Interactive-Live%20Preview-10B981?style=flat-square)](https://codemonkx.github.io/FlacBox/)
[![Design: Figcraft](https://img.shields.io/badge/Design-Figcraft-8B5CF6?style=flat-square)](./design/FlacBox.figcraft)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square)](./LICENSE)

> **[Open Interactive UI Demo](https://codemonkx.github.io/FlacBox/)** — Click through the library, full-screen synced lyrics, and floating Up Next popover directly in your browser.

<details>
<summary>View All UI Screens</summary>

### Full-Screen Synced Lyrics
<img src="./assets/screen-lyrics.png" alt="FlacBox Full-Screen Lyrics" width="100%" />

### Recently Added & 10-Column Library
<img src="./assets/screen-library.png" alt="FlacBox Library View" width="100%" />

### Floating Up Next Queue Popover
<img src="./assets/screen-upnext.png" alt="FlacBox Floating Up Next Popover" width="100%" />

### Albums Grid
<img src="./assets/screen-albums.png" alt="FlacBox Albums Grid" width="100%" />

</details>

## Inspiration

FlacBox was designed in **Figcraft** ([design/FlacBox.figcraft](./design/FlacBox.figcraft)) and inspired by the clean aesthetic and fluid full-screen synced lyrics experience of Apple Music. It is built as a lightweight, offline-first native Linux application—without Electron bloat—using AI agent-assisted development.

It stays strictly focused as a pure local listening player: no playlists, no folder-tree browsing, and no metadata/tag editing.

## What FlacBox Gives You

- **Lossless Local Audio Playback** — Native playback for FLAC, ALAC/M4A, WAV, MP3, OGG, Opus, and AIFF via `symphonia` and `rodio`, complete with bit-depth and sample-rate badges.
- **Full-Screen Synced Teleprompter Lyrics** — Smooth 60 FPS GPU-composited entrance/exit transitions and a `requestAnimationFrame` spring-physics scroll loop for embedded `USLT`/`LYRICS` tags and sidecar `.lrc` files.
- **Sleek Pill-Style Seek & Volume Sliders** — Clean, thumb-free Apple-Music-style pill bars across the transport bar and full-screen Lyrics view.
- **Floating Up Next Queue Popover** — GPU-animated popover card with drag-to-reorder queue management, playback history, and similar-track local Autoplay.
- **Cached Cover-Art Thumbnails** — Dual-resolution on-disk artwork cache extracted via `lofty` and `image`, plus incremental library rescanning and missing-file recovery.
- **Cross-Distro Wayland/X11 Linux Support** — PipeWire audio output, custom borderless window chrome (`decorations: false`) with top-right window controls, and native Wayland/WebKitGTK environment handling.

## Tech Stack

- **Shell & Runtime**: Tauri v2 (Rust + WebKitGTK)
- **Audio & Metadata (Rust)**: `symphonia`, `rodio`, `lofty`, `image`
- **Frontend**: React, TypeScript, Vite, Tailwind CSS
- **UI/UX Design**: Figcraft

## Installation & Uninstall

### Prerequisites

Install the Tauri v2 system dependencies (WebKitGTK 4.1, GTK3, ALSA/PipeWire dev headers), Node.js, and Rust toolchain for your distro (`pacman`, `apt`, `dnf`, `zypper`, or `xbps`).

### Install

Clone the repository and run [install.sh](./install.sh) to build the optimized release binary and install FlacBox to `~/.local/bin/flacbox` along with its icon and `.desktop` launcher entry:

```bash
git clone https://github.com/codemonkx/FlacBox.git
cd FlacBox
npm install
chmod +x install.sh
./install.sh
```

Once installed, launch `flacbox` from your terminal or select **FlacBox** in your desktop launcher.

### Uninstall

Run [uninstall.sh](./uninstall.sh) to remove `~/.local/bin/flacbox`, the icon, and the `.desktop` entry:

```bash
chmod +x uninstall.sh
./uninstall.sh
```

## License

Licensed under the [MIT License](./LICENSE).
