// Files and the user's libraries (drivers, enclosures): Tauri's dialogs and app-data folder in
// the desktop app; downloads, file pickers and local storage in a browser.
import type { DriverSpec } from "./solver";

export const isTauri = "__TAURI_INTERNALS__" in window;

const PROJECT_FILTER = { name: "drevezak project", extensions: ["json"] };
const DRIVERS = { file: "drivers.json", key: "drevezak.drivers" };
const ENCLOSURES = { file: "enclosures.json", key: "drevezak.enclosures" };

/** A user enclosure type as the library stores it; id and name are copies of its header's. */
export interface StoredEnclosure {
  id: string;
  name: string;
  source: string;
}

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

/**
 * Saves `blob` as a file: in Tauri, where the user picks (`suggested` first, `filter` its
 * kind); in a browser, as a download named `suggested`. Returns false if cancelled.
 */
export async function saveBlob(blob: Blob, suggested: string, filter: { name: string; extensions: string[] }): Promise<boolean> {
  if (isTauri) {
    const { save } = await import("@tauri-apps/plugin-dialog");
    const { writeFile } = await import("@tauri-apps/plugin-fs");
    const target = await save({ title: `Save ${filter.name}`, defaultPath: suggested, filters: [filter] });
    if (!target) return false;
    await writeFile(target, new Uint8Array(await blob.arrayBuffer()));
    return true;
  }
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = suggested;
  a.click();
  URL.revokeObjectURL(a.href);
  return true;
}

/** Returns the base name of `path`. */
export const baseName = (path: string): string => path.split(/[\\/]/).pop() ?? path;

/** Reads the list in library `lib` (app-data file, or local storage key); [] if there is none
 * yet or it cannot be read. */
async function loadList<T>(lib: { file: string; key: string }): Promise<T[]> {
  try {
    if (isTauri) {
      const { BaseDirectory, exists, readTextFile } = await import("@tauri-apps/plugin-fs");
      if (!(await exists(lib.file, { baseDir: BaseDirectory.AppData }))) return [];
      return JSON.parse(await readTextFile(lib.file, { baseDir: BaseDirectory.AppData }));
    }
    return JSON.parse(localStorage.getItem(lib.key) ?? "[]");
  } catch (e) {
    console.error(`cannot read ${lib.file}`, e);
    return [];
  }
}

/** Overwrites library `lib` with `items`. */
async function saveList<T>(lib: { file: string; key: string }, items: T[]): Promise<void> {
  const text = JSON.stringify(items, null, 2);
  if (isTauri) {
    const { BaseDirectory, mkdir, writeTextFile } = await import("@tauri-apps/plugin-fs");
    await mkdir("", { baseDir: BaseDirectory.AppData, recursive: true });
    await writeTextFile(lib.file, text, { baseDir: BaseDirectory.AppData });
  } else {
    localStorage.setItem(lib.key, text);
  }
}

/** Reads the user's drivers. */
export const loadLibrary = (): Promise<DriverSpec[]> => loadList(DRIVERS);
/** Overwrites the user's driver library with `drivers`. */
export const saveLibrary = (drivers: DriverSpec[]): Promise<void> => saveList(DRIVERS, drivers);
/** Reads the user's enclosure types. */
export const loadEnclosures = (): Promise<StoredEnclosure[]> => loadList(ENCLOSURES);
/** Overwrites the user's enclosure library with `items`. */
export const saveEnclosures = (items: StoredEnclosure[]): Promise<void> => saveList(ENCLOSURES, items);

const NUMBER_KEYS = ["Fs", "Re", "Le", "Qes", "Qms", "Vas", "Sd", "Xmax", "Pe", "cutout", "depth", "displacement"] as const;

/** Returns the drivers in `text` (a drivers.json list), dropping entries that are not drivers. */
export function parseDrivers(text: string): DriverSpec[] {
  const raw = JSON.parse(text);
  if (!Array.isArray(raw)) throw new Error("A driver file holds a list of drivers");
  return raw
    .filter((d) => d && typeof d.name === "string" && NUMBER_KEYS.every((k) => typeof d[k] === "number"))
    .map((d) => ({ name: d.name, ...Object.fromEntries(NUMBER_KEYS.map((k) => [k, d[k]])), note: d.note ?? "" }) as DriverSpec);
}

/** Asks `text`, a question whose yes, labelled `ok` in the desktop app, loses something. */
export async function confirmLoss(text: string, ok: string): Promise<boolean> {
  if (isTauri) {
    const { ask } = await import("@tauri-apps/plugin-dialog");
    return ask(text, { title: "drevezak", kind: "warning", okLabel: ok, cancelLabel: "Cancel" });
  }
  return confirm(text);
}

/** Asks `text`, a question whose yes discards unsaved changes. */
export const confirmDiscard = (text = "Discard the unsaved changes to this project?"): Promise<boolean> => confirmLoss(text, "Discard");
