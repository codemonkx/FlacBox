import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type { Album, ArtVariant, Track } from "../types";
import type { Shortcuts } from "./shortcuts";
import { isTauri } from "./window";

export interface ScannedTrack {
  id: string;
  path: string;
  title: string;
  artist: string;
  album: string;
  durationMs: number;
  codec: string;
  art: string;
  coverDataUrl?: string | null;
}

export interface ScanResult {
  tracks: ScannedTrack[];
  skipped: string[];
  duplicates: string[];
}

export interface PersistedState {
  version?: number | null;
  volume?: number | null;
  lastPath?: string | null;
  queuePaths?: string[] | null;
  tracks?: ScannedTrack[] | null;
  shuffle?: boolean | null;
  repeat?: "off" | "all" | "one" | null;
  autoplay?: boolean | null;
  outputDevice?: string | null;
  useAlbumGain?: boolean | null;
  showDynamicMesh?: boolean | null;
  showCodecBadges?: boolean | null;
  enableMediaKeys?: boolean | null;
  enableScrobbling?: boolean | null;
  shortcuts?: Partial<Shortcuts> | null;
}

export const STATE_VERSION = 1;

export interface CacheStats {
  entries: number;
  bytes: number;
  path: string;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value.toFixed(value >= 10 || unit === 0 ? 0 : 1)} ${units[unit]}`;
}

const ARTS: ArtVariant[] = [
  "sunset",
  "blonde",
  "currents",
  "after-hours",
  "orange",
  "spaces",
  "violet",
  "gold",
  "mint",
  "ember",
  "ocean",
];

export function formatDuration(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const s = total % 60;
  const m = Math.floor(total / 60);
  return `${m}:${String(s).padStart(2, "0")}`;
}

function asArt(art: string): ArtVariant {
  return (ARTS.includes(art as ArtVariant) ? art : "sunset") as ArtVariant;
}

export function toTrack(t: ScannedTrack): Track {
  return {
    id: t.id,
    path: t.path,
    title: t.title,
    artist: t.artist,
    album: t.album,
    duration: formatDuration(t.durationMs),
    durationMs: t.durationMs,
    codec: t.codec,
    art: asArt(t.art),
    coverDataUrl: t.coverDataUrl ?? undefined,
  };
}

export function buildAlbums(tracks: Track[]): Album[] {
  const map = new Map<string, Album>();
  for (const t of tracks) {
    const key = `${t.album}__${t.artist}`;
    if (!map.has(key)) {
      map.set(key, {
        id: key,
        title: t.album,
        artist: t.artist,
        codec: t.codec,
        art: t.art,
        coverDataUrl: t.coverDataUrl,
      });
    }
  }
  return [...map.values()];
}

export async function pickAudioFiles(): Promise<string[]> {
  if (!isTauri) return [];
  const picked = await open({
    multiple: true,
    directory: false,
    filters: [
      {
        name: "Audio",
        extensions: ["flac", "wav", "mp3", "m4a", "aac", "ogg", "opus", "alac", "aiff"],
      },
    ],
  });
  if (!picked) return [];
  return Array.isArray(picked) ? picked : [picked];
}

export async function pickAudioFolder(): Promise<string | null> {
  if (!isTauri) return null;
  const picked = await open({
    multiple: false,
    directory: true,
  });
  if (!picked) return null;
  return Array.isArray(picked) ? picked[0] : picked;
}

export async function scanPaths(paths: string[]): Promise<{ tracks: Track[]; skipped: string[]; duplicates: string[] }> {
  if (!isTauri || paths.length === 0) return { tracks: [], skipped: [], duplicates: [] };
  const scanned = await invoke<ScanResult>("library_scan", { paths });
  return { tracks: scanned.tracks.map(toTrack), skipped: scanned.skipped, duplicates: scanned.duplicates };
}

export async function loadPersistedState(): Promise<PersistedState> {
  if (!isTauri) return {};
  return invoke<PersistedState>("library_load_state");
}

export async function savePersistedState(state: PersistedState): Promise<void> {
  if (!isTauri) return;
  await invoke("library_save_state", { state });
}

export async function libraryCacheStats(): Promise<CacheStats | null> {
  if (!isTauri) return null;
  try {
    return await invoke<CacheStats>("library_cache_stats");
  } catch {
    return null;
  }
}

export async function libraryClearCache(): Promise<void> {
  if (!isTauri) return;
  await invoke("library_clear_cache");
}

export async function libraryPruneCache(keepPaths: string[]): Promise<void> {
  if (!isTauri) return;
  try {
    await invoke("library_prune_cache", { keepPaths });
  } catch {
    // Best-effort; stale covers are harmless.
  }
}
