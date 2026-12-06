import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type { Album, ArtVariant, Track } from "../types";
import type { Shortcuts } from "./shortcuts";
import { isTauri } from "./window";
import { DEMO_PERSISTED_STATE, DEMO_TRACKS } from "./demo";

export interface ScannedTrack {
  id: string;
  path: string;
  title: string;
  artist: string;
  album: string;
  album_artist?: string | null;
  durationMs: number;
  codec: string;
  bitrate?: number | null;
  size?: number;
  art: string;
  /// Absolute path to the cached cover thumbnail, load with convertFileSrc().
  coverFile?: string | null;
  lrc?: string | null;
}

export interface ScanResult {
  tracks: ScannedTrack[];
  skipped: string[];
  duplicates: string[];
}

export interface ScanProgress {
  scanned: number;
  total: number;
  currentTrack?: string | null;
  stage: "discovering" | "scanning" | "saving" | "done";
}

export type ScanProgressCallback = (progress: ScanProgress) => void;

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
  watchedFolders?: string[] | null;
}

export interface LibraryData {
  tracks: ScannedTrack[];
  watchedFolders: string[];
}

export interface IncrementalSyncResult {
  newTracks: ScannedTrack[];
  removedPaths: string[];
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
  const durationMs = t.durationMs;
  const bitrate =
    t.bitrate && t.bitrate > 0
      ? t.bitrate
      : t.size && t.size > 0 && durationMs > 0
        ? Math.round((t.size * 8) / durationMs)
        : null;
  return {
    id: t.id,
    path: t.path,
    title: t.title,
    artist: t.artist,
    album: t.album,
    albumArtist: t.album_artist ?? null,
    duration: formatDuration(t.durationMs),
    durationMs: t.durationMs,
    codec: t.codec,
    bitrate,
    size: t.size,
    art: asArt(t.art),
    coverFile: t.coverFile ?? undefined,
    lrc: t.lrc ?? null,
  };
}

/**
 * Get normalized album key for grouping.
 * Returns track.album.trim().toLowerCase() or 'unknown album' if empty.
 */
export function getAlbumKey(track: Track): string {
  return track.album.trim().toLowerCase() || "unknown album";
}

/**
 * Determine display artist for album card:
 * - If all tracks share the same non-empty albumArtist, use it
 * - If all tracks share the same track artist (and no albumArtist), use that artist
 * - If multiple distinct artists exist under the same album name, display "Various Artists"
 */
function getAlbumDisplayArtist(tracks: Track[]): string {
  const albumArtists = new Set(tracks.map(t => (t.albumArtist ?? "").trim().toLowerCase()).filter(Boolean));
  const trackArtists = new Set(tracks.map(t => t.artist.trim().toLowerCase()).filter(Boolean));
  
  // If all tracks have the same non-empty album artist, use it
  if (albumArtists.size === 1) {
    const aa = tracks[0].albumArtist?.trim();
    if (aa && aa.length > 0) return aa;
  }
  
  // If no album artist but all tracks share the same track artist, use it
  if (albumArtists.size === 0 && trackArtists.size === 1) {
    return tracks[0].artist;
  }
  
  // Multiple distinct artists under same album name
  return "Various Artists";
}

export function buildAlbums(tracks: Track[]): Album[] {
  // Group exclusively by normalized album name
  const albumMap = new Map<string, Track[]>();
  
  for (const t of tracks) {
    const key = getAlbumKey(t);
    
    if (!albumMap.has(key)) albumMap.set(key, []);
    albumMap.get(key)!.push(t);
  }
  
  const albums: Album[] = [];
  
  for (const [key, albumTracks] of albumMap.entries()) {
    const firstTrack = albumTracks[0];
    const displayArtist = getAlbumDisplayArtist(albumTracks);
    
    const totalDurationMs = albumTracks.reduce((sum, t) => sum + (t.durationMs ?? 0), 0);
    const trackCount = albumTracks.length;
    const coverFile = albumTracks.find(t => t.coverFile)?.coverFile ?? null;
    const codec = albumTracks[0]?.codec ?? "unknown";
    const art = asArt(firstTrack.art);
    
    albums.push({
      id: key,
      title: firstTrack.album,
      artist: displayArtist,
      trackCount,
      durationMs: totalDurationMs,
      coverFile,
      codec,
      art,
    });
  }
  
  // Sort by album title
  albums.sort((a, b) => a.title.localeCompare(b.title));
  
  return albums;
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

export async function scanPaths(paths: string[]): Promise<ScanSummary> {
  if (!isTauri || paths.length === 0) return { imported: 0, added: 0, updated: 0, skipped: [], duplicates: [] };
  return invoke<ScanSummary>("library_scan", { paths });
}

/**
 * Extract and cache an album's cover on demand. Called by AlbumArt the first
 * time artwork becomes visible; resolves to the absolute thumbnail path.
 */
export async function extractAlbumCover(
  album: string,
  highRes = false,
): Promise<string | null> {
  if (!isTauri) return null;
  return invoke<string | null>("extract_album_cover", { album, highRes });
}

export interface ScanSummary {
  imported: number;
  added: number;
  updated: number;
  skipped: string[];
  duplicates: string[];
}

export async function scanLibrary(
  paths: string[],
  onProgress?: ScanProgressCallback
): Promise<ScanSummary> {
  if (!isTauri || paths.length === 0) return { imported: 0, added: 0, updated: 0, skipped: [], duplicates: [] };
  
  // Set up progress listener
  let unlisten: (() => void) | null = null;
  if (onProgress) {
    const { listen } = await import("@tauri-apps/api/event");
    unlisten = await listen<ScanProgress>("library-scan-progress", (event) => {
      onProgress(event.payload);
    });
  }
  
  try {
    return await invoke<ScanSummary>("scan_library", { paths });
  } finally {
    if (unlisten) unlisten();
  }
}

export async function libraryScanAudioFolder(path: string): Promise<string[]> {
  if (!isTauri) return [];
  return invoke<string[]>("library_scan_audio_folder", { path });
}

export async function loadPersistedState(): Promise<PersistedState> {
  if (!isTauri) return DEMO_PERSISTED_STATE;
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

export async function loadLibrary(): Promise<LibraryData | null> {
  if (!isTauri) {
    return { tracks: DEMO_TRACKS, watchedFolders: ["~/Music/Lossless"] };
  }
  try {
    const result = await invoke<LibraryData>("library_load_library");
    console.log("[loadLibrary] OK:", result.tracks.length, "tracks,", result.watchedFolders.length, "watched folders");
    return result;
  } catch (e) {
    console.error("[loadLibrary] ERROR:", e);
    return null;
  }
}

export async function incrementalSync(): Promise<IncrementalSyncResult | null> {
  if (!isTauri) return null;
  try {
    const result = await invoke<IncrementalSyncResult>("library_incremental_sync");
    console.log("[incrementalSync] OK:", result.newTracks.length, "new tracks,", result.removedPaths.length, "removed");
    return result;
  } catch (e) {
    console.error("[incrementalSync] ERROR:", e);
    return null;
  }
}

/** Format a codec string into a compact badge label (at most two tokens). */
export function formatCodecBadge(codec: string): string {
  const trimmed = codec.trim();
  if (!trimmed) return "";
  return trimmed.split(/\s+/).slice(0, 2).join(" ");
}
