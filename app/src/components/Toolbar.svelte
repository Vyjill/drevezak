<script lang="ts">
  // Enclosure type, preset, file, undo and help.
  import { newProject, parseProject, serializeProject } from "../lib/project";
  import { enclosureTypes, schemaOf } from "../lib/solver";
  import { app } from "../lib/state.svelte";
  import { baseName, confirmDiscard, openText, saveText } from "../lib/storage";

  let { onhelp }: { onhelp: () => void } = $props();
  let error = $state("");

  const schema = $derived(schemaOf(app.project.enclosure));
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

  function preset(e: Event) {
    const select = e.target as HTMLSelectElement;
    const p = schema.presets[Number(select.value)];
    if (p) app.change((q) => (q.params[q.enclosure] = { ...p.values }));
    select.value = "";
  }
</script>

<header>
  <strong class="brand">drevezak</strong>
  <label title={schema.description}>
    <span class="muted">Enclosure</span>
    <select value={app.project.enclosure} onchange={(e) => app.change((q) => (q.enclosure = (e.target as HTMLSelectElement).value))}>
      {#each enclosureTypes() as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
    </select>
  </label>
  <select onchange={preset} value="" aria-label="Load a preset" disabled={schema.presets.length === 0}>
    <option value="" disabled>Load preset…</option>
    {#each schema.presets as p, i (p.name)}<option value={i}>{p.name}</option>{/each}
  </select>
  <span class="sep"></span>
  <button onclick={create} title="New project (Ctrl+N)">New</button>
  <button onclick={open} title="Open a project (Ctrl+O)">Open…</button>
  <button onclick={() => save()} title="Save (Ctrl+S)">Save</button>
  <button onclick={() => save(true)} title="Save as (Ctrl+Shift+S)">Save as…</button>
  <span class="sep"></span>
  <button onclick={() => app.undo()} disabled={!app.canUndo} title="Undo (Ctrl+Z)">Undo</button>
  <button onclick={() => app.redo()} disabled={!app.canRedo} title="Redo (Ctrl+Shift+Z)">Redo</button>
  <span class="file muted">{title}</span>
  {#if error}<span class="error">{error}</span>{/if}
  <span class="grow"></span>
  <button onclick={onhelp} title="How to use drevezak, what it simulates, licences">Help</button>
</header>

<style>
  header { display: flex; align-items: center; gap: 8px; padding: 8px 12px; background: var(--surface); border-bottom: 1px solid var(--border); flex-wrap: wrap; }
  .brand { font-size: 15px; margin-right: 6px; }
  label { display: flex; gap: 6px; align-items: center; }
  .sep { width: 1px; height: 20px; background: var(--border); margin: 0 4px; }
  .grow { flex: 1; }
  .file { margin-left: 8px; }
  .error { color: var(--critical); }
</style>
