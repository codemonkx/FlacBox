# FlacBox — Pure Rust (`egui` + `wgpu`) & Bit-Perfect Audio Architecture Plan

This blueprint outlines how to migrate **FlacBox** from **Tauri v2 + React + WebKitGTK** to a **100% pure-Rust native GUI (`eframe` + `egui` + `wgpu`)** while preserving **every single UI element, layout, animation, and Figcraft design token** unchanged—and adding **true hardware Bit-Perfect audio playback** on Linux and Windows.

---

## 1. Why Migrate the Stack (While Keeping the Exact UI)

| Aspect | Current (Tauri v2 + React + WebKitGTK) | Target (Pure Rust: `eframe` + `egui` + `wgpu`) |
| --- | --- | --- |
| **Rendering Engine** | WebKitGTK / Skia + DOM/CSS | Native GPU (`wgpu` Vulkan/Metal, `glow` OpenGL fallback) |
| **Frame Pacing** | Limited by WebKitGTK compositor & DMA-BUF quirks | Locked native refresh rate (60 / 120 / 144 / 240 FPS) |
| **Memory Footprint** | ~180–300 MB (WebKit process + JS heap) | ~35–65 MB total (single binary, zero browser process) |
| **Startup Time** | ~400–800 ms | <100 ms |
| **UI ↔ Audio IPC** | Async JSON serialization over Tauri IPC | Direct in-process lock-free channels (`crossbeam-channel`, atomics) |
| **Binary Size** | ~35 MB + system WebKitGTK runtime | ~12–18 MB standalone |

**Strict Scope Unchanged**: FlacBox remains a pure local listening player (no playlists, no folder-tree browsing, no metadata/tag editing). All colors, radii, spacing, and typography continue to follow the Figcraft document (`design/FlacBox.figcraft`, frames 449–3110).

---

## 2. Target Pure-Rust Tech Stack (`Cargo.toml`)

- **GUI & Windowing**:
  - `eframe` / `egui` (`wgpu` Vulkan on Linux/Windows, `glow` OpenGL fallback, Wayland + X11 support)
  - `rfd` (native file/folder picker)
  - `tray-icon` (system tray)
  - `souvlaki` (MPRIS on Linux, SMTC on Windows)
- **Audio Engine & Bit-Perfect Backends**:
  - `symphonia` (FLAC, ALAC/M4A, AAC, WAV, MP3, OGG, Opus, AIFF decoding + sample-accurate seeking)
  - `rtrb` (lock-free single-producer/single-consumer ring buffer for zero-allocation OS audio callbacks)
  - `cpal` (Shared mode output on PipeWire / WASAPI)
  - `alsa` (Linux direct `hw:X,Y` bit-perfect hardware output)
  - `wasapi` (Windows `AUDCLNT_SHAREMODE_EXCLUSIVE` event-driven bit-perfect output)
- **Library, Artwork & Persistence**:
  - `lofty` + `image` (reuse `src-tauri/src/library.rs` directly — metadata scan, dual-res `280px` / `720px` WebP/PNG cover cache, incremental sync)
  - `serde` + `serde_json` (reuse existing `state.json` and `cache/index.json` schemas so existing user libraries migrate seamlessly)

---

## 3. 1-to-1 UI Migration Map (Zero Visual Changes)

All existing Rust backend logic (`library.rs`, `symphonia_source.rs`, `mpris.rs`, `tray.rs`) stays intact. Every React component/view maps 1-to-1 to an `egui` module under `src/ui/`:

| Current React File | Target Rust Module (`src/ui/`) | Exact `egui` Implementation Notes |
| --- | --- | --- |
| `src/components/AppShell.tsx` | `ui/app_shell.rs` | `eframe::App` with `ViewportBuilder::with_decorations(false).with_transparent(true)`, rounded shell border, global keyboard shortcuts (`Space`, `N`, `P`, arrows, `Escape`), and overlay stack. |
| `src/components/Sidebar.tsx` | `ui/sidebar.rs` | Fixed `220px` left `SidePanel` with search input, Library/Player navigation items, and bottom `Import Files` / `Import Folder` buttons. |
| `src/components/TopTransportBar.tsx` | `ui/transport_bar.rs` | Fixed `56px` top bar (`TopBottomPanel`), `start_drag()` on empty areas, transport buttons, center track pill with `AlbumArt` + pill seekbar, volume pill slider, Lyrics/Up Next toggles, and `WindowControls`. |
| `src/components/WindowControls.tsx` | `ui/window_controls.rs` | Custom top-right minimize/maximize/close buttons wired to `ViewportCommand::Minimized`, `Maximized`, and `Close`. |
| `src/components/AlbumArt.tsx` | `ui/album_art.rs` | Async background image decoder (`image` -> `egui::ColorImage`) uploading `egui::TextureHandle` into an LRU GPU texture cache (`280px` for grids, `720px` for Lyrics/NowPlaying), plus vector/gradient fallbacks for the 11 `ArtVariant` styles. |
| `src/views/RecentlyAdded.tsx` & `AlbumsView.tsx` | `ui/albums_grid.rs` | Responsive 10-column grid (`floor(avail_width / min_card_width).clamp(3, 10)`) inside `ScrollArea::vertical().show_rows(...)` so only visible rows render (0.1 ms/frame even for 10,000+ albums). |
| `src/views/AlbumDetail.tsx`, `ArtistsView.tsx`, `SongsView.tsx`, `SearchResultsView.tsx`, `WelcomeView.tsx`, `NowPlayingView.tsx`, `SettingsView.tsx` | `ui/views/*.rs` | Direct 1-to-1 layouts using `egui::Grid`, `egui::ScrollArea::show_rows`, and Figcraft hex tokens (`#0F091A`, `#16161B`, `#252528`, `#FA243C`). |
| `src/views/LyricsView.tsx` | `ui/lyrics_view.rs` | Full-window overlay (`z-50` equivalent `egui::Area` covering `ctx.screen_rect()`). Animated open/close via `ctx.animate_bool_with_time` (`transform` Y-offset + `opacity` over 320ms/240ms). Left column (`5/12`) fixed; right column (`7/12`) runs `current_y += (goal_y - current_y) * 0.13` per frame with `ctx.request_repaint()`, per-line scale (`1.08` / `1.0` / `0.96`) and opacity (`1.0` / `0.58` / `0.32` / `0.16`), plus top/bottom fade gradient overlay. |
| `src/components/UpNextDrawer.tsx` | `ui/up_next.rs` | Floating rounded card (`Area` anchored top-right, `w: 340px`, `Rounding::same(16)`, `Order::Foreground` above `LyricsView`) with GPU slide/opacity animation, Autoplay toggle, drag-to-reorder queue, and history list. |

### Replicating Specific Visual Polish in `egui`
1. **Pill-Style Seek & Volume Sliders (No Thumb Ball)**:
   - Custom widget using `ui.allocate_response(size, Sense::click_and_drag())`.
   - On hover, smoothly animate track height from `6.0px` to `10.0px` via `ui.ctx().animate_value_with_time(...)`, draw rounded background (`rgba(255,255,255,0.15)`) and crisp white progress fill (`#FFFFFF`), with zero circle knob.
2. **Full-Screen Lyrics Edge Fade & Ambient Glow**:
   - **Ambient Mesh**: Draw 3 soft radial gradient meshes behind `LyricsView` using `egui::Mesh` vertex alpha interpolation (zero blur filter cost).
   - **Top/Bottom Lyrics Fade**: Draw top (`0%..14%`) and bottom (`84%..100%`) gradient fade strips over the right lyrics column matching the `#0F091A` backdrop, or use a custom `wgpu` paint callback for alpha masking.
3. **Multilingual Typography**:
   - Bundle `Inter` (`Regular`, `Medium`, `SemiBold`, `Bold`) as the primary font in `egui::FontDefinitions`, and register system/bundled fallback fonts (e.g., Noto Sans Tamil, Noto Sans CJK, Noto Color/Monochrome Emoji) so all international lyrics render without missing-glyph boxes.

---

## 4. True Bit-Perfect Audio Engine (`src/audio/`)

FlacBox currently uses `rodio`, which mixes and resamples tracks to a single shared `f32` sample rate. To achieve **true bit-perfect playback**, replace `rodio::Sink` with a custom lock-free audio engine:

### Core Architecture
```
[Symphonia Decoder Thread] --(native PCM i16/i24/i32/f32)--> [rtrb RingBuffer] --> [OS Audio Callback]
```

1. **Zero Resampling (Dynamic Rate Switching)**:
   - When opening a track, read `(sample_rate, bit_depth, channels)` from `symphonia`'s `CodecParameters`.
   - If `bit_perfect == true` and the new track's `sample_rate` or `channels` differs from the active hardware stream, cleanly drain/close the stream and reopen it at the track's exact native sample rate (`44100`, `48000`, `88200`, `96000`, `176400`, `192000` Hz).
2. **Zero Software DSP / Unity Gain**:
   - When `bit_perfect == true`, lock software volume and ReplayGain to unity (`1.0`), bypassing all multiplication so integer/float samples reach the DAC bit-for-bit unchanged.
   - Disable the UI volume slider (showing `Hardware Volume / Bit-Perfect` badge) while Bit-Perfect mode is active.
3. **Lock-Free Audio Callback**:
   - The OS audio thread only pops from `rtrb::Consumer<SampleFrame>` — zero mutexes, zero heap allocations, zero underruns.

### Platform Backends

#### Linux (`#[cfg(target_os = "linux")]`)
Offer two Bit-Perfect modes in Settings:
- **ALSA Direct (`hw:X,Y` via `alsa` crate)** *(True Hardware Exclusive)*:
  - Enumerate hardware PCM cards (`hw:0,0`, USB DACs).
  - Open `alsa::PCM::new(&device_name, Direction::Playback, false)` directly, bypassing PipeWire/PulseAudio mixer completely.
  - Configure `HwParams`: `Access::RWInterleaved` (or `MMapInterleaved`), exact track `sample_rate`, and closest native hardware format (`Format::s16()`, `Format::s24_3()`, `Format::s32()`, `Format::float()`).
- **PipeWire Rate-Matched (`cpal` / `pipewire-rs`)** *(Non-Exclusive)*:
  - Open the stream at the track's exact native `sample_rate` with software volume = `1.0`.
  - When PipeWire's `default.clock.allowed-rates` includes the track rate, PipeWire switches the DAC clock dynamically without resampling while keeping desktop audio working.

#### Windows (`#[cfg(target_os = "windows")]`)
- **True WASAPI Exclusive (via `wasapi` crate)**:
  - Open `Device` -> `AudioClient` with `ShareMode::Exclusive` and event-driven buffering (`initialize_client(..., Direction::Render, ShareMode::Exclusive, ...)`).
  - Query `is_format_supported_exclusive_with_fallback` for the track's exact `sample_rate` and `bit_depth` (`16`, `24`, `32`), bypassing the Windows audio mixer, APOs, and resampler completely.

### UI Integration (No Layout Breakage)
- **Settings View (`ui/views/settings.rs`)**: Add a **Bit-Perfect Mode** toggle + Linux backend selector (`PipeWire Rate-Matched` vs `ALSA Direct Exclusive`) inside the existing Audio card.
- **Status Badge**: In `LyricsView` and `TopTransportBar`, display `BIT-PERFECT • 24/96` when active, or fall back cleanly with a non-blocking toast if a DAC does not support the track's sample rate in exclusive mode.

---

## 5. Phased Implementation Roadmap

1. **Phase 1 — Bit-Perfect Audio Engine (`audio/` crate/module)**:
   - Replace `rodio::Sink` with `symphonia` -> `rtrb` -> `cpal` (Shared), `alsa` (Linux Direct), and `wasapi` (Windows Exclusive).
   - Verify bit-depth, sample-rate switching, and sample-accurate seeking with existing FLAC/ALAC/WAV/MP3 test suite.
2. **Phase 2 — `eframe` + `wgpu` Shell & Texture Cache**:
   - Set up borderless `eframe` window, `Inter` + fallback fonts, Figcraft theme tokens, custom `WindowControls`, and async `AlbumArt` `TextureHandle` cache.
3. **Phase 3 — Library & Browse Views**:
   - Port `Sidebar`, `TopTransportBar`, `RecentlyAdded`, `AlbumsView` (10-column virtualized grid), `AlbumDetail`, `ArtistsView`, `SongsView`, `SearchResultsView`, and `WelcomeView`.
4. **Phase 4 — Hero Animations & Overlays**:
   - Port `LyricsView` (GPU spring-physics scroll, staggered scale/opacity, ambient mesh, edge fade) and `UpNextDrawer` (floating popover, drag-to-reorder) + `SettingsView`.
5. **Phase 5 — Packaging & Verification**:
   - Update `install.sh` / `.desktop` entry (no `WEBKIT_DISABLE_DMABUF_RENDERER` needed anymore!), verify 120+ FPS frame times and bit-perfect DAC clock switching on Linux Wayland/Hyprland and Windows.

