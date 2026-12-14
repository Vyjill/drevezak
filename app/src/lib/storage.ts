// Files and the user's driver library: Tauri's dialogs and app-data folder in the desktop
// app; downloads, file pickers and local storage in a browser.
import type { DriverSpec } from "./solver";

export const isTauri = "__TAURI_INTERNALS__" in window;

const PROJECT_FILTER = { name: "drevezak project", extensions: ["json"] };
const LIBRARY_FILE = "drivers.json";
const LIBRARY_KEY = "drevezak.drivers";

/** Asks for a file to open and returns its name and text, or null if cancelled. */
export async function openText(title: string): Promise<{ file: string; text: string } | null> {
  if (isTauri) {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const { readTextFile } = await import("@tauri-apps/plugin-fs");
    const path = await open({ title, multiple: false, directory: false, filters: [PROJECT_FILTER] });
    return path ? { file: path, text: await readTextFile(path) } : null;
  }
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = ".json,application/json";
    input.addEventListener("change", async () => {
      const f = input.files?.[0];
      resolve(f ? { file: f.name, text: await f.text() } : null);
    });
    input.addEventListener("cancel", () => resolve(null));
    input.click();
  });
}

/**
 * Saves `text`. In Tauri, writes to `path`, or asks where if `path` is null; returns the path,
 * or null if cancelled. In a browser, downloads it as `suggested`.
 */
export async function saveText(text: string, path: string | null, suggested: string): Promise<string | null> {
  if (isTauri) {
    const { save } = await import("@tauri-apps/plugin-dialog");
    const { writeTextFile } = await import("@tauri-apps/plugin-fs");
    const target = path ?? (await save({ title: "Save project", defaultPath: suggested, filters: [PROJECT_FILTER] }));
    if (!target) return null;
    await writeTextFile(target, text);
    return target;
  }
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([text], { type: "application/json" }));
  a.download = suggested;
  a.click();
  URL.revokeObjectURL(a.href);
  return suggested;
}

/** Returns the base name of `path`. */
export const baseName = (path: string): string => path.split(/[\\/]/).pop() ?? path;

/** Reads the user's drivers; [] if there are none yet or the library cannot be read. */
export async function loadLibrary(): Promise<DriverSpec[]> {
  try {
    if (isTauri) {
      const { BaseDirectory, exists, readTextFile } = await import("@tauri-apps/plugin-fs");
      if (!(await exists(LIBRARY_FILE, { baseDir: BaseDirectory.AppData }))) return [];
      return JSON.parse(await readTextFile(LIBRARY_FILE, { baseDir: BaseDirectory.AppData }));
    }
    return JSON.parse(localStorage.getItem(LIBRARY_KEY) ?? "[]");
  } catch (e) {
    console.error("cannot read the driver library", e);
    return [];
  }
}

/** Overwrites the user's driver library with `drivers`. */
export async function saveLibrary(drivers: DriverSpec[]): Promise<void> {
  const text = JSON.stringify(drivers, null, 2);
  if (isTauri) {
    const { BaseDirectory, mkdir, writeTextFile } = await import("@tauri-apps/plugin-fs");
    await mkdir("", { baseDir: BaseDirectory.AppData, recursive: true });
    await writeTextFile(LIBRARY_FILE, text, { baseDir: BaseDirectory.AppData });
  } else {
    localStorage.setItem(LIBRARY_KEY, text);
  }
}

const NUMBER_KEYS = ["Fs", "Re", "Le", "Qes", "Qms", "Vas", "Sd", "Xmax", "Pe", "cutout", "depth", "displacement"] as const;

/** Returns the drivers in `text` (a drivers.json list), dropping entries that are not drivers. */
export function parseDrivers(text: string): DriverSpec[] {
  const raw = JSON.parse(text);
  if (!Array.isArray(raw)) throw new Error("A driver file holds a list of drivers");
  return raw
    .filter((d) => d && typeof d.name === "string" && NUMBER_KEYS.every((k) => typeof d[k] === "number"))
    .map((d) => ({ name: d.name, ...Object.fromEntries(NUMBER_KEYS.map((k) => [k, d[k]])), note: d.note ?? "" }) as DriverSpec);
}

/** Asks whether to discard unsaved changes. */
export async function confirmDiscard(): Promise<boolean> {
  const text = "Discard the unsaved changes to this project?";
  if (isTauri) {
    const { ask } = await import("@tauri-apps/plugin-dialog");
    return ask(text, { title: "drevezak", kind: "warning", okLabel: "Discard", cancelLabel: "Cancel" });
  }
  return confirm(text);
}
