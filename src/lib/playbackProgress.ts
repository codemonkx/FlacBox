import { useSyncExternalStore } from "react";

export interface PlaybackProgressState {
  positionMs: number;
  durationMs: number;
  playing: boolean;
}

let state: PlaybackProgressState = {
  positionMs: 0,
  durationMs: 0,
  playing: false,
};

let seekLockUntil = 0;

const listeners = new Set<() => void>();

/** Read the latest playback progress snapshot outside React render. */
export function getPlaybackProgress(): PlaybackProgressState {
  return state;
}

/** True while ignoring stale pre-seek status polls right after a seek. */
export function isSeekLocked(): boolean {
  return typeof performance !== "undefined" && performance.now() < seekLockUntil;
}

/** Immediately anchor playback progress on seek and lock out stale polls for 350ms. */
export function lockSeekProgress(positionMs: number): void {
  if (typeof performance !== "undefined") {
    seekLockUntil = performance.now() + 350;
  }
  setPlaybackProgress({ positionMs });
}

/** Update playback progress and notify subscribed components only when values change. */
export function setPlaybackProgress(next: Partial<PlaybackProgressState>): void {
  const positionMs = next.positionMs ?? state.positionMs;
  const durationMs = next.durationMs ?? state.durationMs;
  const playing = next.playing ?? state.playing;
  if (
    positionMs === state.positionMs &&
    durationMs === state.durationMs &&
    playing === state.playing
  ) {
    return;
  }
  state = { positionMs, durationMs, playing };
  for (const listener of listeners) {
    listener();
  }
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** Subscribe to high-frequency playback progress without re-rendering AppShell. */
export function usePlaybackProgress(): PlaybackProgressState {
  return useSyncExternalStore(subscribe, getPlaybackProgress, getPlaybackProgress);
}

