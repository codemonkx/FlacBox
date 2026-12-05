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
  device: null,
  replayGain: null,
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

export async function audioListDevices(): Promise<string[]> {
  if (!isTauri) return [];
  try {
    return await invoke<string[]>("audio_list_devices");
  } catch {
    return [];
  }
}

export async function audioSetDevice(device: string | null): Promise<AudioSnapshot | null> {
  if (!isTauri) return null;
  return invoke<AudioSnapshot>("audio_set_device", { device });
}

export async function audioSetReplayGainMode(useAlbum: boolean): Promise<AudioSnapshot | null> {
  if (!isTauri) return null;
  return invoke<AudioSnapshot>("audio_set_replay_gain_mode", { useAlbum });
}

/**
 * Register the OS-level media keys (play/pause, next, previous) only.
 * Everything else is handled inside the window, so we never hijack keys
 * such as Space or the arrow keys from other applications.
 */
export async function registerGlobalShortcuts(): Promise<void> {
  if (!isTauri) return;
  await invoke("register_global_shortcuts");
}

export async function unregisterGlobalShortcuts(): Promise<void> {
  if (!isTauri) return;
  await invoke("unregister_global_shortcuts");
}
