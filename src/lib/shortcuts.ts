export type ShortcutAction =
  | "togglePlay"
  | "next"
  | "prev"
  | "seekForward"
  | "seekBackward"
  | "volumeUp"
  | "volumeDown";

export type Shortcuts = Record<ShortcutAction, string>;

export const DEFAULT_SHORTCUTS: Shortcuts = {
  togglePlay: "Space",
  next: "n",
  prev: "p",
  seekForward: "ArrowRight",
  seekBackward: "ArrowLeft",
  volumeUp: "ArrowUp",
  volumeDown: "ArrowDown",
};

export const SHORTCUT_LABELS: Record<ShortcutAction, string> = {
  togglePlay: "Play / Pause",
  next: "Next track",
  prev: "Previous track",
  seekForward: "Seek forward 5s",
  seekBackward: "Seek back 5s",
  volumeUp: "Volume up",
  volumeDown: "Volume down",
};

/** Normalise a keyboard event into a stable, human-readable binding. */
export function keyFromEvent(event: KeyboardEvent): string {
  if (event.code === "Space" || event.key === " ") return "Space";
  if (event.key.startsWith("Arrow")) return event.key;
  if (event.key.length === 1) return event.key.toLowerCase();
  return event.key;
}

export function formatShortcut(key: string): string {
  switch (key) {
    case "Space":
      return "Space";
    case "ArrowLeft":
      return "←";
    case "ArrowRight":
      return "→";
    case "ArrowUp":
      return "↑";
    case "ArrowDown":
      return "↓";
    default:
      return key.length === 1 ? key.toUpperCase() : key;
  }
}

/** Merge persisted bindings over the defaults, ignoring invalid values. */
export function mergeShortcuts(partial?: Partial<Shortcuts> | null): Shortcuts {
  const merged: Shortcuts = { ...DEFAULT_SHORTCUTS };
  if (!partial) return merged;
  for (const action of Object.keys(DEFAULT_SHORTCUTS) as ShortcutAction[]) {
    const value = partial[action];
    if (typeof value === "string" && value.trim().length > 0) {
      merged[action] = value;
    }
  }
  return merged;
}
