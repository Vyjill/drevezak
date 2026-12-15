<script lang="ts">
  // The enclosure type: which one, what it is, its preset, and the editor. A built-in type opens
  // in the editor as a copy written in the language, with the current values; the user's types
  // open as they are. The preset menu shows the preset the values match, or "Custom values".
  import { browser } from "../lib/designs.svelte";
  import { builtinSource, copySource, library, userTypes } from "../lib/enclosures.svelte";
  import { carryValues, currentValues, presetIndex } from "../lib/project";
  import { enclosureTypes, isBuiltin, schemaOf, sourceSchema, type Values } from "../lib/solver";
  import { app } from "../lib/state.svelte";
  import { confirmLoss } from "../lib/storage";

  /**
   * `onedit`: opens the enclosure editor on user type `id`, or on a new type for null: from a
   * template, or from `copy`, a source and its starting values.
   */
  let { onedit }: { onedit: (id: string | null, copy?: { source: string; values: Values }) => void } = $props();
  /** A note on type `id`, shown while it is the current type. */
  let note = $state<{ id: string; text: string } | null>(null);

  const id = $derived(app.project.enclosure);
  const schema = $derived(schemaOf(id, app.project.sources));
  const builtin = $derived(isBuiltin(id));
  const mine = $derived(userTypes(app.project));
  const stored = $derived(library.source(id) !== undefined);
  const preset = $derived(presetIndex(schema, currentValues(app.project)));

  /** Switches the project to the type chosen in `e`'s select, copying a library type's source into the project. */
  function choose(e: Event) {
    const next = (e.target as HTMLSelectElement).value;
    app.change((q) => {
      q.enclosure = next;
      const src = library.source(next);
      if (!isBuiltin(next) && q.sources[next] === undefined && src !== undefined) q.sources[next] = src;
    });
  }

  /** Sets every parameter to the preset chosen in `e`'s select. */
  function loadPreset(e: Event) {
    const p = schema.presets[Number((e.target as HTMLSelectElement).value)];
    if (p) app.change((q) => (q.params[q.enclosure] = { ...p.values }));
  }

  /** Opens the editor on a copy of the current built-in type, under an id no type uses, with the current values. */
  function editCopy() {
    const port = builtinSource(id);
    if (port === undefined) return;
    const taken = (x: string) => isBuiltin(x) || library.source(x) !== undefined || x in app.project.sources;
    const source = copySource(port, taken);
    const to = sourceSchema(source);
    onedit(null, { source, values: to ? carryValues(schema, currentValues(app.project), to) : {} });
  }

  async function remove() {
    const name = schema.name;
    if (!(await confirmLoss(`Remove "${name}" from your enclosures? Projects that use it keep their copy.`, "Remove"))) return;
    const removed = id;
    await library.remove(removed);
    note = { id: removed, text: `Removed "${name}" from your enclosures. This project keeps its copy.` };
  }
</script>

<section class="panel" aria-labelledby="enclosure-heading">
  <h2 id="enclosure-heading">Enclosure</h2>
  <div class="type">
    <select value={id} onchange={choose} aria-label="Enclosure type">
      {#if mine.length}
        <optgroup label="Built-in">
          {#each enclosureTypes() as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
        </optgroup>
        <optgroup label="Yours">
          {#each mine as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
        </optgroup>
      {:else}
        {#each enclosureTypes() as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
      {/if}
    </select>
    <button onclick={() => (browser.mode = "open")} title="Every design: built-in presets, your types, private designs, snapshots; with search (Ctrl+P)">Browse…</button>
  </div>
  <p class="summary">{schema.description}</p>
  <label class="preset" title="Sets every parameter of the type at once">
    <span class="muted">Preset</span>
    <select value={preset} onchange={loadPreset}>
      {#if preset < 0}<option value={-1} disabled>Custom values</option>{/if}
      {#each schema.presets as p, i (p.name)}<option value={i}>{p.name}</option>{/each}
    </select>
  </label>
  <div class="buttons">
    {#if builtin}
      <button onclick={editCopy} title="Open this type in the enclosure editor as a new type of yours, with the current values">Edit a copy…</button>
    {:else}
      <button onclick={() => onedit(id)} title="Edit this enclosure's source">Edit…</button>
    {/if}
    <button onclick={() => onedit(null)} title="Write a new enclosure type in the description language, from a template">New…</button>
    {#if stored}<button onclick={remove} title="Remove from your enclosures; projects that use it keep their copy">Remove</button>{/if}
  </div>
  {#if note?.id === id}<p class="muted note">{note.text}</p>{/if}
</section>

<style>
  .type { display: flex; gap: 6px; }
  .type select { flex: 1; min-width: 0; }
  .summary { margin: 6px 0; color: var(--ink-2); font-size: 12px; line-height: 1.4; }
  .preset { display: flex; gap: 8px; align-items: center; margin-bottom: 8px; }
  .preset select { flex: 1; min-width: 0; }
  .buttons { display: flex; gap: 6px; flex-wrap: wrap; }
  p.note { margin: 6px 0 0; font-size: 12px; }
</style>
