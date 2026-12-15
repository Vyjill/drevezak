<script lang="ts">
  // The tabs (one cabinet, or a stack of them); enclosure type and its editor, preset (Cabinet
  // tab only); file, private designs, undo, help and the documentation.
  import privateDesigns from "virtual:private-designs";

  import { library, userTypes } from "../lib/enclosures.svelte";
  import { newProject, parseProject, serializeProject } from "../lib/project";
  import { enclosureTypes, isBuiltin, schemaOf } from "../lib/solver";
  import { app } from "../lib/state.svelte";
  import { baseName, confirmDiscard, openText, saveText } from "../lib/storage";

  /** `onedit`: opens the enclosure editor on a user type, or on a new one for null. */
  let {
    tab = $bindable(),
    onhelp,
    ondocs,
    onedit,
  }: { tab: "cabinet" | "stack"; onhelp: () => void; ondocs: () => void; onedit: (id: string | null) => void } = $props();
  let error = $state("");

  const schema = $derived(schemaOf(app.project.enclosure, app.project.sources));
  const mine = $derived(userTypes(app.project));
  const builtin = $derived(isBuiltin(app.project.enclosure));

  /** Switches the project to type `id`, copying a library type's source into the project. */
  function choose(id: string) {
    app.change((q) => {
      q.enclosure = id;
      const src = library.source(id);
      if (!isBuiltin(id) && q.sources[id] === undefined && src !== undefined) q.sources[id] = src;
    });
  }
  const title = $derived(`${app.file ? baseName(app.file) : "Untitled"}${app.dirty ? " •" : ""}`);
  $effect(() => {
    document.title = `${title} — drevezak`;
  });

  export async function create() {
    if (app.dirty && !(await confirmDiscard())) return;
    app.load(newProject(), null);
  }

  export async function open() {
    if (app.dirty && !(await confirmDiscard())) return;
    try {
      const got = await openText("Open project");
      if (got) app.load(parseProject(got.text), got.file);
      error = "";
    } catch (e) {
      error = `Cannot open: ${e instanceof Error ? e.message : e}`;
    }
  }

  export async function save(as = false) {
    try {
      const suggested = app.file ? baseName(app.file) : `${schema.id}.drevezak.json`;
      const file = await saveText(serializeProject($state.snapshot(app.project)), as ? null : app.file, suggested);
      if (file) app.markSaved(file);
      error = "";
    } catch (e) {
      error = `Cannot save: ${e instanceof Error ? e.message : e}`;
    }
  }

  /** Opens the private design picked in `e`'s select, as an untitled project. */
  async function openPrivate(e: Event) {
    const select = e.target as HTMLSelectElement;
    const d = privateDesigns[Number(select.value)];
    select.value = "";
    if (!d || (app.dirty && !(await confirmDiscard()))) return;
    try {
      app.load(parseProject(d.text), null);
      error = "";
    } catch (err) {
      error = `Cannot open ${d.name}: ${err instanceof Error ? err.message : err}`;
    }
  }

  function preset(e: Event) {
    const select = e.target as HTMLSelectElement;
    const p = schema.presets[Number(select.value)];
    if (p) app.change((q) => (q.params[q.enclosure] = { ...p.values }));
    select.value = "";
  }
</script>

<header>
  <strong class="brand">drevezak</strong>
  <div class="tabs" role="tablist" aria-label="View">
    <button role="tab" aria-selected={tab === "cabinet"} class:on={tab === "cabinet"} onclick={() => (tab = "cabinet")} title="Design one cabinet: its section, network and charts">Cabinet</button>
    <button role="tab" aria-selected={tab === "stack"} class:on={tab === "stack"} onclick={() => (tab = "stack")} title="Place cabinets together and map their sound field">Stack</button>
  </div>
  <span class="sep"></span>
  {#if tab === "cabinet"}
    <label title={schema.description}>
      <span class="muted">Enclosure</span>
      <select class="enclosure" value={app.project.enclosure} onchange={(e) => choose((e.target as HTMLSelectElement).value)}>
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
    </label>
    <button onclick={() => onedit(null)} title="Write a new enclosure type in the description language">New enclosure…</button>
    <button onclick={() => onedit(app.project.enclosure)} disabled={builtin} title={builtin ? "Built-in types cannot be edited yet: start a new enclosure from a template" : "Edit this enclosure's source"}>Edit enclosure…</button>
    <select onchange={preset} value="" aria-label="Load a preset" disabled={schema.presets.length === 0}>
      <option value="" disabled>Load preset…</option>
      {#each schema.presets as p, i (p.name)}<option value={i}>{p.name}</option>{/each}
    </select>
    <span class="sep"></span>
  {/if}
  <button onclick={create} title="New project (Ctrl+N)">New</button>
  <button onclick={open} title="Open a project (Ctrl+O)">Open…</button>
  {#if privateDesigns.length}
    <select onchange={openPrivate} value="" aria-label="Open a private design" title="Project files from your private folder, built into this copy of the app only">
      <option value="" disabled>Private designs…</option>
      {#each privateDesigns as d, i (d.name)}<option value={i}>{d.name}</option>{/each}
    </select>
  {/if}
  <button onclick={() => save()} title="Save (Ctrl+S)">Save</button>
  <button onclick={() => save(true)} title="Save as (Ctrl+Shift+S)">Save as…</button>
  <span class="sep"></span>
  <button onclick={() => app.undo()} disabled={!app.canUndo} title="Undo (Ctrl+Z)">Undo</button>
  <button onclick={() => app.redo()} disabled={!app.canRedo} title="Redo (Ctrl+Shift+Z)">Redo</button>
  <span class="file muted">{title}</span>
  {#if error}<span class="error">{error}</span>{/if}
  <span class="grow"></span>
  <button onclick={ondocs} title="The manual: every panel, the charts, the Stack tab, the enclosure language">Documentation</button>
  <button onclick={onhelp} title="How to use drevezak, what it simulates, licences">Help</button>
</header>

<style>
  header { display: flex; align-items: center; gap: 8px; padding: 8px 12px; background: var(--surface); border-bottom: 1px solid var(--border); flex-wrap: wrap; }
  .brand { font-size: 15px; margin-right: 6px; }
  label { display: flex; gap: 6px; align-items: center; }
  .sep { width: 1px; height: 20px; background: var(--border); margin: 0 4px; }
  .grow { flex: 1; }
  .enclosure { max-width: 230px; }
  .file { margin-left: 8px; }
  .error { color: var(--critical); }
  .tabs { display: flex; border: 1px solid var(--border); border-radius: 7px; padding: 2px; gap: 2px; }
  .tabs button { border: none; border-radius: 5px; padding: 2px 12px; }
  .tabs button.on { background: var(--accent); color: #fff; }
</style>
