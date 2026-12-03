# AGENTS.md

## Stack

- **Tauri v2** — Rust backend + React frontend
- **TypeScript** and **Tailwind CSS**
- Targets **Windows and Linux**
- Window: `decorations: false` with custom **top-right window controls**
- Audio engine terminology: **WASAPI** on Windows, **PipeWire** on Linux

## Strict Scope

This is a **pure local listening player only**.

Never add:

- Playlists
- Folder-tree browsing
- Metadata/tag editing

## FigCraft MCP Source of Truth

Before building or modifying any component or view, inspect the live FlacBox document via the **figcraft MCP tools** (`get_node`, `inspect_document`).

Read exact values from frames **449–3110**:

- Hex colors
- Border radii
- Padding and gaps
- Typography sizes
- Layout geometry
