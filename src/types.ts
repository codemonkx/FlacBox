export type ViewId = "recent" | "albums" | "artists" | "songs" | "now-playing" | "settings" | "search-results" | "lyrics";

export type ArtVariant =
  | "sunset"
  | "blonde"
  | "currents"
  | "after-hours"
  | "orange"
  | "spaces"
  | "violet"
  | "gold"
  | "mint"
  | "ember"
  | "ocean";

export interface Track {
  id: string;
  path?: string;
  title: string;
  artist: string;
  album: string;
  duration: string;
  durationMs?: number;
  codec: string;
  art: ArtVariant;
  coverDataUrl?: string;
  plays?: number;
  favorite?: boolean;
}

export interface Album {
  id: string;
  title: string;
  artist: string;
  codec: string;
  art: ArtVariant;
  coverDataUrl?: string;
}

export interface ReplayGain {
  trackGain: number | null;
  trackPeak: number | null;
  albumGain: number | null;
  albumPeak: number | null;
}

export interface AudioSnapshot {
  path: string | null;
  playing: boolean;
  positionMs: number;
  durationMs: number | null;
  volume: number;
  error: string | null;
  ended: boolean;
  generation: number;
  device: string | null;
  replayGain: ReplayGain | null;
}
