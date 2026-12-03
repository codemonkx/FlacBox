import { getCurrentWindow } from "@tauri-apps/api/window";

export const isTauri =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function run(action: () => Promise<unknown>) {
  if (!isTauri) return;

  try {
    await action();
  } catch (error) {
    console.error("FlacBox window action failed", error);
  }
}

export function minimizeWindow() {
  return run(() => getCurrentWindow().minimize());
}

export function toggleMaximizeWindow() {
  return run(() => getCurrentWindow().toggleMaximize());
}

export function closeWindow() {
  return run(() => getCurrentWindow().close());
}
