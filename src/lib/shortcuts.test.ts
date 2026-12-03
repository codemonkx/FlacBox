import { describe, expect, it } from "vitest";
import {
  DEFAULT_SHORTCUTS,
  findShortcutConflict,
  formatShortcut,
  keyFromEvent,
  mergeShortcuts,
} from "./shortcuts";
import { moveItem } from "./queue";

function keyEvent(init: Partial<KeyboardEvent>): KeyboardEvent {
  return init as KeyboardEvent;
}

describe("shortcut helpers", () => {
  it("normalises space, letters, arrows and combos", () => {
    expect(keyFromEvent(keyEvent({ code: "Space", key: " " }))).toBe("Space");
    expect(keyFromEvent(keyEvent({ code: "KeyN", key: "n" }))).toBe("N");
    expect(keyFromEvent(keyEvent({ key: "ArrowLeft" }))).toBe("ArrowLeft");
    expect(keyFromEvent(keyEvent({ key: "n", ctrlKey: true, shiftKey: true }))).toBe("Ctrl+Shift+N");
    expect(keyFromEvent(keyEvent({ key: "Control", ctrlKey: true }))).toBeNull();
  });

  it("formats bindings for display", () => {
    expect(formatShortcut("ArrowRight")).toBe("→");
    expect(formatShortcut("Ctrl+Shift+N")).toBe("Ctrl+Shift+N");
    expect(formatShortcut("Space")).toBe("Space");
  });

  it("merges persisted bindings and detects conflicts", () => {
    const merged = mergeShortcuts({ next: "J", prev: "", volumeUp: undefined });
    expect(merged.next).toBe("J");
    expect(merged.prev).toBe(DEFAULT_SHORTCUTS.prev);
    expect(merged.volumeUp).toBe(DEFAULT_SHORTCUTS.volumeUp);
    expect(findShortcutConflict(merged, "prev", "J")).toBe("next");
    expect(findShortcutConflict(merged, "next", "J")).toBeNull();
  });
});

describe("moveItem", () => {
  it("reorders a list", () => {
    expect(moveItem(["a", "b", "c"], 0, 2)).toEqual(["b", "c", "a"]);
    expect(moveItem(["a", "b", "c"], 2, 0)).toEqual(["c", "a", "b"]);
  });

  it("returns the same list for no-op or invalid moves", () => {
    const items = ["a", "b"];
    expect(moveItem(items, 1, 1)).toBe(items);
    expect(moveItem(items, -1, 0)).toBe(items);
    expect(moveItem(items, 0, 5)).toBe(items);
  });
});
