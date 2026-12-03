# FlacBox

A local listening player for your own music. Tauri v2 + React + TypeScript + Tailwind CSS,
with a custom chrome and the FlacBox interface from the FigCraft document.

## Scope

Pure local listening player. No playlists, no folder-tree browsing, no metadata/tag editing.
Import uses a file picker only.

## Features

- **Playback** — native audio backend via `rodio` + `symphonia` (FLAC, WAV, MP3, AAC/M4A, OGG,
  Opus, ALAC, AIFF), play/pause, seek, volume, previous/next, shuffle, and repeat
  `off | all | one`.
- **Library** — file-picker import, read-only metadata and embedded artwork via `lofty`, a
  searchable library, and album/artist/song views.
- **Queue** — Up Next slide-over with drag-to-reorder, remove, clear, and playback history.
  Autoplay continues with similar local tracks (same artist, then same album) when the queue
  and library order run out.
- **Persistence** — volume, last track, queue, library metadata, shuffle/repeat, autoplay,
  output device, and keyboard bindings are stored in the app data directory. Embedded artwork
  is cached on disk, not in `state.json`.
- **Metadata cache** — scans are cached by file path, size, and modified time under
  `<app-data>/cache`, so reopening a library skips re-reading unchanged audio files.
- **Missing-file recovery** — missing saved tracks are reported in-app and can be removed from
  the library in one action (banner or Settings).
- **Settings** — local library stats, output-device selection, cache size/refresh/clear,
  missing-file cleanup, and editable keyboard shortcuts.
- **Custom chrome** — `decorations: false`, drag regions, and top-right
  minimize/maximize/close controls.

## Keyboard shortcuts

Defaults (all rebindable in Settings):

| Action              | Default   |
| ------------------- | --------- |
| Play / Pause        | `Space`   |
| Next track          | `N`       |
| Previous track      | `P`       |
| Seek forward / back | `→` / `←` |
| Volume up / down    | `↑` / `↓` |

Shortcuts are ignored while typing in search or text fields.

## Scripts

```bash
npm install
npm run dev        # Vite on http://127.0.0.1:1420
npm test           # Vitest unit tests
npm run build      # typecheck + production bundle
npm run tauri dev  # desktop window (1440×960, decorations off)
npm run tauri build
```

Rust backend checks:

```bash
cargo check --manifest-path src-tauri/Cargo.toml
```

## Structure

- `src/components` — `AppShell`, `Sidebar`, `TopTransportBar`, `UpNextDrawer`, `AlbumArt`,
  `WindowControls`
- `src/views` — `RecentlyAdded`, `AlbumsView`, `AlbumDetail`, `ArtistsView`, `SongsView`,
  `NowPlayingView`, `SettingsView`
- `src/lib` — Tauri command wrappers (`audio`, `library`, `window`), shortcut/queue helpers
- `src/index.css` — Tailwind v4 theme tokens measured from FigCraft frames 449 / 2219 / 2833
- `src-tauri/src/audio.rs` — playback engine, snapshot state, output-device selection
- `src-tauri/src/library.rs` — metadata scan, artwork extraction, on-disk cache, persisted state
- `src-tauri` — Tauri v2 shell (`decorations: false`, transparent, drag region + custom traffic
  lights)

## Platform notes

Windows uses WASAPI and Linux uses PipeWire through the native audio backend. Output-device
selection is available in Settings and falls back to the system default when a saved device is
no longer present.

## Tests and checks

```bash
npm run lint        # TypeScript typecheck
npm test            # Vitest unit tests
npm run build       # typecheck + production bundle
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
cargo check --manifest-path src-tauri/Cargo.toml
```

Coverage focus: shortcut normalization/merge, queue reorder, duration/album helpers, Rust
persisted-state versioning, cache index versioning, and cache cover GC.
