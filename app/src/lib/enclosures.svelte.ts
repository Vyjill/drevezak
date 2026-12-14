// The user's enclosure types: the library saved in the app-data folder (local storage in a
// browser), plus whatever the open project carries in its `sources`.
import type { ProjectState } from "./project";
import { isBuiltin, sourceSchema } from "./solver";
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
}

export const library = new Library();

/** Returns the user types to offer for project `p`: its own sources first, then the library's. */
export function userTypes(p: ProjectState): { id: string; name: string }[] {
  const out = new Map<string, string>();
  for (const [id, src] of Object.entries(p.sources)) out.set(id, sourceSchema(src)?.name ?? `${id} (has errors)`);
  for (const e of library.items) if (!out.has(e.id)) out.set(e.id, e.name);
  return [...out].map(([id, name]) => ({ id, name }));
}
