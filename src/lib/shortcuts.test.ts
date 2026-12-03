import { describe, expect, it } from "vitest";
import {
  DEFAULT_SHORTCUTS,
  formatShortcut,
  keyFromEvent,
  mergeShortcuts,
} from "./shortcuts";
import { moveItem } from "./queue";

function keyEvent(init: Partial<KeyboardEvent>): KeyboardEvent {
  return init as KeyboardEvent;
}

describe("shortcut helpers", () => {
  it("normalises space, letters, and arrows", () => {
    expect(keyFromEvent(keyEvent({ code: "Space", key: " " }))).toBe("Space");
    expect(keyFromEvent(keyEvent({ code: "KeyN", key: "n" }))).toBe("n");
    expect(keyFromEvent(keyEvent({ key: "ArrowLeft" }))).toBe("ArrowLeft");
  });

  it("formats bindings for display", () => {
    expect(formatShortcut("ArrowRight")).toBe("→");
    expect(formatShortcut("Space")).toBe("Space");
    expect(formatShortcut("n")).toBe("N");
  });

  it("merges persisted bindings and ignores invalid values", () => {
    const merged = mergeShortcuts({ next: "j", prev: "", volumeUp: undefined });
    expect(merged.next).toBe("j");
    expect(merged.prev).toBe(DEFAULT_SHORTCUTS.prev);
    expect(merged.volumeUp).toBe(DEFAULT_SHORTCUTS.volumeUp);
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
