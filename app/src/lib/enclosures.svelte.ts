// The user's enclosure types: the library saved in the app-data folder (local storage in a
// browser), plus whatever the open project carries in its `sources`.
import type { ProjectState } from "./project";
import { enclosureTemplates, isBuiltin, sourceSchema } from "./solver";
import { loadEnclosures, saveEnclosures, type StoredEnclosure } from "./storage";

class Library {
  items = $state<StoredEnclosure[]>([]);

  async load(): Promise<void> {
    this.items = await loadEnclosures();
  }

  /** Returns the stored source of type `id`, if any. */
  source(id: string): string | undefined {
    return this.items.find((e) => e.id === id)?.source;
  }

  /**
   * Adds `source` to the library, replacing the type of the same id. Throws if the source has
   * errors or takes a built-in type's id.
   */
  async save(source: string): Promise<StoredEnclosure> {
    const schema = sourceSchema(source);
    if (!schema) throw new Error("The source has errors");
    if (isBuiltin(schema.id)) throw new Error(`"${schema.id}" is a built-in type's id: choose another`);
    const entry = { id: schema.id, name: schema.name, source };
    this.items = [...this.items.filter((e) => e.id !== schema.id), entry];
    await saveEnclosures($state.snapshot(this.items));
    return entry;
  }

  /** Removes type `id` from the library. Projects that use it keep their copy. */
  async remove(id: string): Promise<void> {
    this.items = this.items.filter((e) => e.id !== id);
    await saveEnclosures($state.snapshot(this.items));
  }
}

export const library = new Library();

/** Returns the user types to offer for project `p`: its own sources first, then the library's. */
export function userTypes(p: ProjectState): { id: string; name: string }[] {
  const out = new Map<string, string>();
  for (const [id, src] of Object.entries(p.sources)) out.set(id, sourceSchema(src)?.name ?? `${id} (has errors)`);
  for (const e of library.items) if (!out.has(e.id)) out.set(e.id, e.name);
  return [...out].map(([id, name]) => ({ id, name }));
}

/** Returns the source of built-in type `id` written in the language, if it has one. */
export const builtinSource = (id: string): string | undefined =>
  enclosureTemplates().find((t) => sourceSchema(t.source)?.id === id)?.source;

/**
 * Returns `source` as a new type: its `enclosure` line gets the first of the ids `<id>_copy`,
 * `<id>_copy2`, … for which `taken` is false, and the name "Copy of <name>". A source without
 * an `enclosure` line comes back unchanged.
 */
export function copySource(source: string, taken: (id: string) => boolean): string {
  return source.replace(/^enclosure\s+(\w+)\s+"((?:[^"\\]|\\.)*)"/m, (_, id: string, name: string) => {
    let n = 1;
    const next = () => `${id}_copy${n === 1 ? "" : n}`;
    while (taken(next())) n++;
    return `enclosure ${next()} "Copy of ${name}"`;
  });
}
