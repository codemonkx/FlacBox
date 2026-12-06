import { invoke } from "@tauri-apps/api/core";
import type { AudioSnapshot } from "../types";
import { DEMO_TRACKS, getDemoScreen } from "./demo";
import { isTauri } from "./window";

const demoScreen = !isTauri ? getDemoScreen() : null;

const demoState: {
  snapshot: AudioSnapshot;
  lastTick: number;
} = {
  snapshot: {
    path: DEMO_TRACKS[0].path ?? null,
    playing: demoScreen !== "lyrics" && demoScreen !== "upnext" && demoScreen !== "library" ? true : false,
    positionMs: 42500,
    durationMs: DEMO_TRACKS[0].durationMs ?? 222000,
    volume: 0.78,
    error: null,
    ended: false,
    generation: 1,
    device: "PipeWire Default Output",
    replayGain: null,
  },
  lastTick: typeof performance !== "undefined" ? performance.now() : 0,
};

function advanceDemoSnapshot(): AudioSnapshot {
  const now = typeof performance !== "undefined" ? performance.now() : demoState.lastTick;
  if (demoState.snapshot.playing) {
    const dt = Math.max(0, now - demoState.lastTick);
    const dur = demoState.snapshot.durationMs ?? 0;
    let nextPos = demoState.snapshot.positionMs + dt;
    if (dur > 0 && nextPos >= dur) {
      nextPos = dur;
      demoState.snapshot.playing = false;
      demoState.snapshot.ended = true;
    }
    demoState.snapshot.positionMs = nextPos;
  }
  demoState.lastTick = now;
  return { ...demoState.snapshot };
}

export async function audioSnapshot(): Promise<AudioSnapshot> {
  if (!isTauri) return advanceDemoSnapshot();
  return invoke<AudioSnapshot>("audio_snapshot");
}

export async function audioOpen(
  path: string,
  seekMs = 0,
  autoplay = true,
): Promise<AudioSnapshot | null> {
  if (!isTauri) {
    const track = DEMO_TRACKS.find((t) => t.path === path);
    demoState.snapshot = {
      ...demoState.snapshot,
      path,
      playing: autoplay,
      positionMs: seekMs,
      durationMs: track?.durationMs ?? 222000,
      ended: false,
      generation: demoState.snapshot.generation + 1,
    };
    demoState.lastTick = typeof performance !== "undefined" ? performance.now() : 0;
    return { ...demoState.snapshot };
  }
  return invoke<AudioSnapshot>("audio_open", { path, seekMs, autoplay });
}

export async function audioToggle(): Promise<AudioSnapshot | null> {
  if (!isTauri) {
    advanceDemoSnapshot();
    demoState.snapshot.playing = !demoState.snapshot.playing;
    demoState.snapshot.ended = false;
    demoState.lastTick = typeof performance !== "undefined" ? performance.now() : 0;
    return { ...demoState.snapshot };
  }
  return invoke<AudioSnapshot>("audio_toggle");
}

export async function audioPause(): Promise<AudioSnapshot | null> {
  if (!isTauri) {
    advanceDemoSnapshot();
    demoState.snapshot.playing = false;
    return { ...demoState.snapshot };
  }
  return invoke<AudioSnapshot>("audio_pause");
}

export async function audioSeek(positionMs: number): Promise<AudioSnapshot | null> {
  if (!isTauri) {
    const dur = demoState.snapshot.durationMs ?? positionMs;
    demoState.snapshot.positionMs = Math.max(0, Math.min(dur, positionMs));
    demoState.snapshot.ended = false;
    demoState.lastTick = typeof performance !== "undefined" ? performance.now() : 0;
    return { ...demoState.snapshot };
  }
  return invoke<AudioSnapshot>("audio_seek", { positionMs });
}

export async function audioSetVolume(volume: number): Promise<AudioSnapshot | null> {
  if (!isTauri) {
    demoState.snapshot.volume = Math.max(0, Math.min(1, volume));
    return { ...demoState.snapshot };
  }
  return invoke<AudioSnapshot>("audio_set_volume", { volume });
}

export async function audioListDevices(): Promise<string[]> {
  if (!isTauri) return ["PipeWire Default Output", "Built-in Audio Analog Stereo"];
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
