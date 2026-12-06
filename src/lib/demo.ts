import type { PersistedState, ScannedTrack } from "./library";

const SAMPLE_LRC = `[00:00.00] Midnight static on the studio glass
[00:06.50] Warm tape hiss and the kick drum drops
[00:13.20] Neon reflections across wet concrete
[00:20.00] Every frequency crystal clear in the dark
[00:27.40] Lossless signal straight from the master reel
[00:34.80] Hold the chord as the city lights blur
[00:41.50] Breathing in the space between every note
[00:49.00] Analog warmth on a quiet Linux night
[00:56.40] Turn the dial up until the room disappears
[01:04.20] Zero clutter, just the music and the glow
[01:12.00] Let the bassline carry through the open air
[01:20.50] Fade into the echo of the final bar`;

const ALT_LRC = `[00:00.00] Silver horizon over coastal pines
[00:08.00] Twenty-four bits of rain on the windowpane
[00:16.40] Soft Rhodes chords drifting through the room
[00:24.80] Every harmonic suspended in time`;

export const DEMO_TRACKS: ScannedTrack[] = [
  {
    id: "demo-1",
    path: "/demo/Midnight Tape.flac",
    title: "Midnight Tape (Master)",
    artist: "Nora Vance",
    album: "After Hours Sessions",
    album_artist: "Nora Vance",
    durationMs: 222000,
    codec: "FLAC 24/96",
    bitrate: 2840,
    size: 78_400_000,
    art: "after-hours",
    lrc: SAMPLE_LRC,
  },
  {
    id: "demo-2",
    path: "/demo/Prism Drift.flac",
    title: "Prism Drift",
    artist: "Tame Echoes",
    album: "Currents in Glass",
    album_artist: "Tame Echoes",
    durationMs: 255000,
    codec: "FLAC 24/48",
    bitrate: 1720,
    size: 54_200_000,
    art: "currents",
    lrc: ALT_LRC,
  },
  {
    id: "demo-3",
    path: "/demo/Coastal Green.m4a",
    title: "Coastal Green",
    artist: "Julian Mercer",
    album: "Blonde Horizon",
    album_artist: "Julian Mercer",
    durationMs: 238000,
    codec: "ALAC 24/48",
    bitrate: 1640,
    size: 48_900_000,
    art: "blonde",
    lrc: SAMPLE_LRC,
  },
  {
    id: "demo-4",
    path: "/demo/Velvet Dusk.flac",
    title: "Velvet Dusk",
    artist: "Kairo",
    album: "Sunset Boulevard",
    album_artist: "Kairo",
    durationMs: 246000,
    codec: "FLAC 16/44.1",
    bitrate: 980,
    size: 30_100_000,
    art: "sunset",
    lrc: ALT_LRC,
  },
  {
    id: "demo-5",
    path: "/demo/Amber Signal.flac",
    title: "Amber Signal",
    artist: "Mila Sol",
    album: "Channel Orange",
    album_artist: "Mila Sol",
    durationMs: 209000,
    codec: "FLAC 24/96",
    bitrate: 2910,
    size: 76_000_000,
    art: "orange",
    lrc: SAMPLE_LRC,
  },
  {
    id: "demo-6",
    path: "/demo/Orbital Quiet.flac",
    title: "Orbital Quiet",
    artist: "Sora Takahashi",
    album: "Open Spaces",
    album_artist: "Sora Takahashi",
    durationMs: 312000,
    codec: "FLAC 24/192",
    bitrate: 4600,
    size: 179_000_000,
    art: "spaces",
    lrc: ALT_LRC,
  },
  {
    id: "demo-7",
    path: "/demo/Ultraviolet.flac",
    title: "Ultraviolet Bloom",
    artist: "Nora Vance",
    album: "Violet Noise",
    album_artist: "Nora Vance",
    durationMs: 231000,
    codec: "FLAC 24/48",
    bitrate: 1690,
    size: 48_700_000,
    art: "violet",
    lrc: SAMPLE_LRC,
  },
  {
    id: "demo-8",
    path: "/demo/Golden Hour.wav",
    title: "Golden Hour Tape",
    artist: "Arlo Reed",
    album: "Sunlit Brass",
    album_artist: "Arlo Reed",
    durationMs: 198000,
    codec: "WAV 24/96",
    bitrate: 4608,
    size: 114_000_000,
    art: "gold",
    lrc: ALT_LRC,
  },
  {
    id: "demo-9",
    path: "/demo/Mint Nocturne.flac",
    title: "Mint Nocturne",
    artist: "Clara Lin",
    album: "Glass Conservatory",
    album_artist: "Clara Lin",
    durationMs: 262000,
    codec: "FLAC 16/44.1",
    bitrate: 910,
    size: 29_800_000,
    art: "mint",
    lrc: SAMPLE_LRC,
  },
  {
    id: "demo-10",
    path: "/demo/Emberline.flac",
    title: "Emberline",
    artist: "Kairo",
    album: "Slow Burn",
    album_artist: "Kairo",
    durationMs: 227000,
    codec: "FLAC 24/48",
    bitrate: 1740,
    size: 49_300_000,
    art: "ember",
    lrc: ALT_LRC,
  },
  {
    id: "demo-11",
    path: "/demo/Deep Tide.flac",
    title: "Deep Tide",
    artist: "Sora Takahashi",
    album: "Pacific Blue",
    album_artist: "Sora Takahashi",
    durationMs: 284000,
    codec: "FLAC 24/96",
    bitrate: 2780,
    size: 98_500_000,
    art: "ocean",
    lrc: SAMPLE_LRC,
  },
];

export const DEMO_PERSISTED_STATE: PersistedState = {
  lastPath: DEMO_TRACKS[0].path,
  queuePaths: [
    DEMO_TRACKS[1].path,
    DEMO_TRACKS[2].path,
    DEMO_TRACKS[3].path,
    DEMO_TRACKS[4].path,
  ],
  volume: 0.78,
  autoplay: true,
};

export type DemoScreen = "lyrics" | "library" | "upnext" | "albums" | null;

export function getDemoScreen(): DemoScreen {
  if (typeof window === "undefined") return null;
  const screen = new URLSearchParams(window.location.search).get("screen");
  if (screen === "lyrics" || screen === "library" || screen === "upnext" || screen === "albums") {
    return screen;
  }
  return null;
}
