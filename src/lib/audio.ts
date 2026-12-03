import { invoke } from "@tauri-apps/api/core";
import type { AudioSnapshot } from "../types";
import { isTauri } from "./window";

const empty: AudioSnapshot = {
  path: null,
  playing: false,
  positionMs: 0,
  durationMs: null,
  volume: 0.7,
  error: null,
  ended: false,
  generation: 0,
};

export async function audioSnapshot(): Promise<AudioSnapshot> {
  if (!isTauri) return empty;
  return invoke<AudioSnapshot>("audio_snapshot");
}

export async function audioOpen(
  path: string,
  seekMs = 0,
  autoplay = true,
): Promise<AudioSnapshot | null> {
  if (!isTauri) return null;
  return invoke<AudioSnapshot>("audio_open", { path, seekMs, autoplay });
}

export async function audioToggle(): Promise<AudioSnapshot | null> {
  if (!isTauri) return null;
  return invoke<AudioSnapshot>("audio_toggle");
}

export async function audioPause(): Promise<AudioSnapshot | null> {
  if (!isTauri) return null;
  return invoke<AudioSnapshot>("audio_pause");
}

export async function audioSeek(positionMs: number): Promise<AudioSnapshot | null> {
  if (!isTauri) return null;
  return invoke<AudioSnapshot>("audio_seek", { positionMs });
}

export async function audioSetVolume(volume: number): Promise<AudioSnapshot | null> {
  if (!isTauri) return null;
  return invoke<AudioSnapshot>("audio_set_volume", { volume });
}
