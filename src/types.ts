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
  albumArtist?: string | null;
  duration: string;
  durationMs?: number;
  codec: string;
  bitrate?: number | null;
  size?: number;
  art: ArtVariant;
  /// Absolute path to the cached cover thumbnail, load with convertFileSrc().
  coverFile?: string | null;
  /// Embedded or sidecar LRC / unsynced lyrics text.
  lrc?: string | null;
  plays?: number;
  favorite?: boolean;
  missing?: boolean;
}

export interface Album {
  id: string;
  title: string;
  artist: string;
  albumArtist?: string | null;
  trackCount: number;
  durationMs: number;
  codec: string;
  art: ArtVariant;
  /// Absolute path to the cached cover thumbnail, load with convertFileSrc().
  coverFile?: string | null;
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
