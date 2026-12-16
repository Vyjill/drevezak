<script lang="ts">
  // The tabs (one cabinet, or a stack of them), the File menu (project files and private
  // designs), undo, the project's name, the Help menu (manual, shortcuts, about), and the debug link.
  import privateDesigns from "virtual:private-designs";

  import { newProject, parseProject, serializeProject } from "../lib/project";
  import { schemaOf } from "../lib/solver";
  import { app } from "../lib/state.svelte";
  import { baseName, confirmDiscard, openText, saveText } from "../lib/storage";
  import Debug from "./Debug.svelte";
  import Menu from "./Menu.svelte";

  /** `ondocs`: opens the manual, at `page` (relative to its root) if given. */
  let {
    tab = $bindable(),
    onhelp,
    ondocs,
  }: { tab: "cabinet" | "stack"; onhelp: () => void; ondocs: (page?: string) => void } = $props();
  let error = $state("");

  const schema = $derived(schemaOf(app.project.enclosure, app.project.sources));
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

  /** Opens private design `i` as an untitled project. */
  async function openPrivate(i: number) {
    const d = privateDesigns[i];
    if (app.dirty && !(await confirmDiscard())) return;
    try {
      app.load(parseProject(d.text), null);
      error = "";
    } catch (err) {
      error = `Cannot open ${d.name}: ${err instanceof Error ? err.message : err}`;
    }
  }
</script>

<header>
  <strong class="brand">drevezak</strong>
  <div class="tabs" role="tablist" aria-label="View">
    <button role="tab" aria-selected={tab === "cabinet"} class:on={tab === "cabinet"} onclick={() => (tab = "cabinet")} title="Design one cabinet: its section, network and charts">Cabinet</button>
    <button role="tab" aria-selected={tab === "stack"} class:on={tab === "stack"} onclick={() => (tab = "stack")} title="Place cabinets together and map their sound field">Stack</button>
  </div>
  <span class="sep"></span>
  <Menu label="File" title="Project files">
    <button role="menuitem" onclick={create}>New <kbd>Ctrl+N</kbd></button>
    <button role="menuitem" onclick={open}>Open… <kbd>Ctrl+O</kbd></button>
    <button role="menuitem" onclick={() => save()}>Save <kbd>Ctrl+S</kbd></button>
    <button role="menuitem" onclick={() => save(true)}>Save as… <kbd>Ctrl+Shift+S</kbd></button>
    {#if privateDesigns.length}
      <hr />
      <p class="heading" title="Project files from your private folder, built into this copy of the app only">Private designs</p>
      {#each privateDesigns as d, i (d.name)}<button role="menuitem" onclick={() => openPrivate(i)}>{d.name}</button>{/each}
    {/if}
  </Menu>
  <button onclick={() => app.undo()} disabled={!app.canUndo} title="Undo (Ctrl+Z)">Undo</button>
  <button onclick={() => app.redo()} disabled={!app.canRedo} title="Redo (Ctrl+Shift+Z)">Redo</button>
  <span class="file muted">{title}</span>
  {#if error}<span class="error">{error}</span>{/if}
  <span class="grow"></span>
  <Menu label="Help" align="end">
    <button role="menuitem" onclick={() => ondocs()}>Manual <kbd>F1</kbd></button>
    <button role="menuitem" onclick={() => ondocs("reference/shortcuts.html")}>Keyboard and mouse</button>
    <hr />
    <button role="menuitem" onclick={onhelp}>About drevezak</button>
  </Menu>
  <Debug />
</header>

<style>
  header { display: flex; align-items: center; gap: 8px; padding: 8px 12px; background: var(--surface); border-bottom: 1px solid var(--border); flex-wrap: wrap; }
  .brand { font-size: 15px; margin-right: 6px; }
  .sep { width: 1px; height: 20px; background: var(--border); margin: 0 4px; }
  .grow { flex: 1; }
  .file { margin-left: 8px; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .error { color: var(--critical); }
  .tabs { display: flex; border: 1px solid var(--border); border-radius: 7px; padding: 2px; gap: 2px; }
  .tabs button { border: none; border-radius: 5px; padding: 2px 12px; }
  .tabs button.on { background: var(--accent); color: #fff; }
</style>
