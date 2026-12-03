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
  next: "N",
  prev: "P",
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

const MOD_ORDER = ["Ctrl", "Alt", "Shift", "Meta"] as const;
type Mod = (typeof MOD_ORDER)[number];

function normalizeKey(key: string): string {
  if (key === " " || key === "Spacebar" || key === "Space") return "Space";
  if (key.startsWith("Arrow")) return key;
  if (key === "Esc") return "Escape";
  if (key.length === 1) return key.toUpperCase();
  return key;
}

function isModifierKey(key: string): boolean {
  return ["Shift", "Control", "Alt", "Meta", "AltGraph", "CapsLock", "Tab"].includes(key);
}

/** Normalise a keyboard event into a stable, human-readable binding. */
export function keyFromEvent(event: KeyboardEvent): string | null {
  if (isModifierKey(event.key)) return null;
  const mods: Mod[] = [];
  if (event.ctrlKey) mods.push("Ctrl");
  if (event.altKey) mods.push("Alt");
  if (event.shiftKey) mods.push("Shift");
  if (event.metaKey) mods.push("Meta");
  const key = normalizeKey(event.key);
  const parts = [...MOD_ORDER.filter((m) => mods.includes(m)), key];
  return parts.join("+");
}

export function formatShortcut(binding: string): string {
  return binding
    .split("+")
    .map((part) => {
      switch (part) {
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
        case "Ctrl":
          return "Ctrl";
        case "Alt":
          return "Alt";
        case "Shift":
          return "Shift";
        case "Meta":
          return "Meta";
        default:
          return part.length === 1 ? part.toUpperCase() : part;
      }
    })
    .join("+");
}

/** Merge persisted bindings over the defaults, ignoring invalid values. */
export function mergeShortcuts(partial?: Partial<Shortcuts> | null): Shortcuts {
  const merged: Shortcuts = { ...DEFAULT_SHORTCUTS };
  if (!partial) return merged;
  for (const action of Object.keys(DEFAULT_SHORTCUTS) as ShortcutAction[]) {
    const value = partial[action];
    if (typeof value === "string" && value.trim().length > 0) {
      merged[action] = value.trim();
    }
  }
  return merged;
}

export function findShortcutConflict(
  shortcuts: Shortcuts,
  action: ShortcutAction,
  binding: string,
): ShortcutAction | null {
  for (const [other, value] of Object.entries(shortcuts) as [ShortcutAction, string][]) {
    if (other !== action && value === binding) return other;
  }
  return null;
}
