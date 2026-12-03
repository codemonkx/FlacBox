# FlacBox

A local listening player for your own music. Tauri v2 + React + TypeScript + Tailwind CSS,
with a custom chrome and the exact FlacBox interface from the FigCraft document.

## Scope

Pure local listening player. No playlists, no folder-tree browsing, no metadata editing.

## Scripts

```bash
npm install
npm run dev        # Vite on http://127.0.0.1:1420
npm run build      # typecheck + production bundle
npm run tauri dev  # desktop window (1440×960, decorations off)
npm run tauri build
```

## Structure

- `src/components` — `AppShell`, `Sidebar`, `TopTransportBar`, `UpNextDrawer`, `WindowControls`
- `src/views` — `RecentlyAdded`, `AlbumDetail`, placeholder surfaces
- `src/data/library.ts` — demo local library used by the shell
- `src/index.css` — Tailwind v4 theme tokens measured from FigCraft frames 449 / 2219 / 2833
- `src-tauri` — Tauri v2 shell (`decorations: false`, transparent, drag region + custom traffic lights)

## Audio engine

Windows uses WASAPI, Linux uses PipeWire. This repository currently contains the interface
shell; the audio backend is not wired yet.
