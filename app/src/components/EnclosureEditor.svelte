<script lang="ts">
  // The enclosure editor: the description language on the left, a live preview on the right
  // (section, 3D, acoustic diagram) built with the project's driver, drive and losses. The
  // preview keeps the last good build while the source has errors. Saving adds the type to the
  // user's library and to the project, and switches the project to it; the dialog stays open.
  // The declaration under the cursor and the part under the pointer in the preview are linked:
  // the part shows in every view and its declaration is marked; a click in the preview jumps
  // to the declaration. The editor's completions, parameter hints and hover docs come from the
  // WASM build.
  import { onMount, untrack } from "svelte";

  import type { Assist, CodeEditor } from "../lib/editor";
  import { library } from "../lib/enclosures.svelte";
  import { solverInput } from "../lib/project";
  import {
    analyze,
    complete,
    enclosureTemplates,
    evaluate,
    hoverDoc,
    isBuiltin,
    signatureHelp,
    type Analysis,
    type Evaluation,
    type Project,
    type Values,
  } from "../lib/solver";
  import { app } from "../lib/state.svelte";
  import { confirmDiscard } from "../lib/storage";
  import Diagram from "./Diagram.svelte";
  import Readouts from "./Readouts.svelte";
  import Section from "./Section.svelte";

  /**
   * `id`: the user type to edit, or null for a new one. A new one starts from the first template,
   * or from `copy`: a source, and the values it starts with until the project has its own.
   */
  let { id, copy, onclose }: { id: string | null; copy?: { source: string; values: Values }; onclose: () => void } = $props();

  const templates = enclosureTemplates();
  // read once: the dialog opens on one type, then keeps its own state
  const opened = untrack(() => id);
  const seed = untrack(() => copy);
  const start = (opened && (app.project.sources[opened] ?? library.source(opened))) || seed?.source || templates[0].source;
  /** The type as last saved, null before the first save. */
  let current = $state(opened);
  let text = $state(start);
  /** The text as last loaded or saved, to tell whether it changed. */
  let clean = $state(start);
  let analysis = $state<Analysis>(analyze(start));
  let preview = $state<Evaluation | null>(null);
  let stale = $state(false);
  let message = $state("");
  let editor = $state.raw<CodeEditor | null>(null);
  /** The cursor's offset in the text. */
  let cursor = $state(0);
  /** The part under the pointer in the preview. */
  let hovered = $state<string | null>(null);
  let host: HTMLDivElement;
  let dialog: HTMLDialogElement;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const errors = $derived(analysis.diagnostics.filter((d) => d.severity === "error"));
  const schema = $derived(errors.length ? null : analysis.schema);
  const builtinId = $derived(schema !== null && isBuiltin(schema.id));
  const replaces = $derived(schema !== null && schema.id !== current && library.source(schema.id) !== undefined);

  /** The part whose declaration spans the cursor's line. */
  const cursorPart = $derived.by(() => {
    const ed = editor;
    if (!ed) return null;
    const line = ed.lineCol(cursor)[0];
    return analysis.parts.find((p) => ed.lineCol(p.from)[0] <= line && line <= ed.lineCol(p.to)[0])?.name ?? null;
  });
  const highlight = $derived(hovered ?? cursorPart);

  $effect(() => {
    const p = analysis.parts.find((x) => x.name === highlight);
    editor?.mark(p ? { from: p.from, to: p.to } : null);
  });

  /** Puts the cursor on the declaration of part `name`. */
  function pick(name: string) {
    const p = analysis.parts.find((x) => x.name === name);
    if (p) editor?.jump(p.from);
  }

  // The last parameter values and id the source evaluated with: the editor's completions and
  // hover docs show values from them while the text has errors.
  let values: Values = {};
  let enclosure = "";

  /** Returns the project, running source `src` with the last good values. */
  const input = (src: string): Project => ({
    ...solverInput($state.snapshot(app.project)),
    enclosure,
    source: src,
    values,
  });

  const assist: Assist = {
    complete: (src, pos) => complete(input(src), pos),
    signature: signatureHelp,
    hover: (src, pos) => hoverDoc(input(src), pos),
  };

  /** Returns the copy's starting values of parameters `params`. */
  const seeded = (params: { key: string }[]): Values =>
    Object.fromEntries(params.filter(({ key }) => seed?.values[key] !== undefined).map(({ key }) => [key, seed!.values[key]]));

  /** Analyses `src`, shows its diagnostics, and rebuilds the preview if it has no errors. */
  function refresh(src: string) {
    analysis = analyze(src);
    editor?.diagnose(analysis.diagnostics);
    const s = analysis.schema;
    if (!s || analysis.diagnostics.some((d) => d.severity === "error")) {
      stale = preview !== null;
      return;
    }
    values = { ...s.presets[0].values, ...seeded(s.params), ...app.project.params[s.id] };
    enclosure = s.id;
    const ev = evaluate(input(src));
    if (ev.section.shapes.length === 0 && ev.error) {
      stale = preview !== null;
      message = ev.error;
      return;
    }
    preview = ev;
    stale = false;
    message = "";
  }

  function edited(t: string) {
    text = t;
    clearTimeout(timer);
    timer = setTimeout(() => refresh(t), 150);
  }

  async function save() {
    clearTimeout(timer);
    refresh(text);
    if (!schema || builtinId) {
      message = builtinId ? "Choose an id that no built-in type uses" : "Fix the errors before saving";
      return;
    }
    try {
      const entry = await library.save(text);
      const src = text;
      const start = schema ? seeded(schema.params) : {};
      app.change((p) => {
        p.sources[entry.id] = src;
        p.enclosure = entry.id;
        if (p.params[entry.id] === undefined && Object.keys(start).length) p.params[entry.id] = start;
      });
      current = entry.id;
      clean = src;
      message = `Saved "${entry.name}"`;
    } catch (e) {
      message = `Cannot save: ${e instanceof Error ? e.message : e}`;
    }
  }

  async function close() {
    if (text !== clean && !(await confirmDiscard("Discard your changes to this enclosure?"))) return;
    onclose();
  }

  async function useTemplate(e: Event) {
    const select = e.target as HTMLSelectElement;
    const t = templates[Number(select.value)];
    select.value = "";
    if (!t || (text !== clean && !(await confirmDiscard("Replace your text with this template?")))) return;
    editor?.replace(t.source);
    clean = t.source;
  }

  onMount(() => {
    dialog.showModal();
    let alive = true;
    refresh(text);
    import("../lib/editor").then(({ createEditor }) => {
      if (!alive) return;
      editor = createEditor(host, text, { onchange: edited, oncursor: (pos) => (cursor = pos), onsave: save, assist });
      editor.diagnose(analysis.diagnostics);
      editor.jump(0);
    });
    return () => {
      alive = false;
      clearTimeout(timer);
      editor?.destroy();
    };
  });
</script>

<dialog
  bind:this={dialog}
  aria-label="Enclosure editor"
  oncancel={(e) => {
    e.preventDefault();
    close();
  }}
>
  <div class="layout">
    <header>
      <strong>{current ? `Edit ${schema?.name ?? current}` : "New enclosure"}</strong>
      {#if !current}
        <select onchange={useTemplate} value="" aria-label="Start from a template">
          <option value="" disabled>Start from…</option>
          {#each templates as t, i (t.name)}<option value={i}>{t.name}</option>{/each}
        </select>
      {/if}
      <span class="grow"></span>
      {#if builtinId}
        <span class="bad">"{schema?.id}" is a built-in type's id: rename it in the enclosure line</span>
      {:else if replaces}
        <span class="muted">Saving replaces your enclosure "{schema?.id}"</span>
      {/if}
      {#if message}<span class="muted">{message}</span>{/if}
      <button class="primary" onclick={save} disabled={!schema || builtinId} title="Save to your enclosures and use it (Ctrl+S)">Save</button>
      <button onclick={close} title="Close (Esc)">Close</button>
    </header>
    <div class="body">
      <div class="left">
        <div class="code" bind:this={host}></div>
        <section class="panel status" aria-live="polite">
          {#if errors.length}
            <h2>{errors.length} error{errors.length === 1 ? "" : "s"}</h2>
            <ul>
              {#each errors as d, i (i)}
                {@const [line, col] = editor?.lineCol(d.from) ?? [0, 0]}
                <li><button class="link" onclick={() => editor?.jump(d.from)}>{line}:{col}</button> {d.message}</li>
              {/each}
            </ul>
          {:else}
            <h2>No errors</h2>
          {/if}
          {#each analysis.diagnostics.filter((d) => d.severity === "warning") as d, i (i)}
            <p class="muted">Warning, <button class="link" onclick={() => editor?.jump(d.from)}>{editor?.lineCol(d.from).join(":")}</button>: {d.message}</p>
          {/each}
        </section>
      </div>
      <div class="right" class:stale>
        {#if preview}
          <div class="panel">
            <Section ev={preview} interactive={false} {highlight} onhover={(p) => (hovered = p)} onpick={pick} />
          </div>
          <div class="panel">
            {#await import("./View3D.svelte")}
              <span class="muted">Loading 3D…</span>
            {:then { default: View3D } }
              <View3D section={preview.section} kind={schema?.id ?? current ?? ""} {highlight} />
            {:catch error}
              <span class="error">Could not load 3D. {String(error)}</span>
            {/await}
          </div>
          <div class="panel"><Diagram network={preview.network} {highlight} onhover={(p) => (hovered = p)} onpick={pick} /></div>
          <Readouts ev={preview} />
        {:else}
          <p class="muted empty">Nothing to show yet: fix the errors on the left.</p>
        {/if}
      </div>
    </div>
  </div>
</dialog>

<style>
  dialog {
    width: 96vw; height: 94vh; max-width: none; max-height: none; padding: 0;
    border: 1px solid var(--border); border-radius: 10px; background: var(--page); color: var(--ink);
  }
  dialog::backdrop { background: rgba(0, 0, 0, 0.35); }
  .layout { display: grid; grid-template: auto minmax(0, 1fr) / minmax(0, 1fr); height: 100%; }
  header select { min-width: 0; max-width: 100%; }
  header { display: flex; align-items: center; gap: 8px; padding: 8px 12px; background: var(--surface); border-bottom: 1px solid var(--border); flex-wrap: wrap; }
  .grow { flex: 1; }
  .bad { color: var(--critical); }
  .body { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 8px; padding: 8px; min-height: 0; }
  .left { display: grid; grid-template-rows: minmax(0, 1fr) auto; gap: 8px; min-height: 0; }
  .code { min-height: 0; border: 1px solid var(--border); border-radius: 8px; overflow: hidden; background: var(--surface); }
  .code :global(.cm-editor) { height: 100%; }
  .status { max-height: 26vh; overflow: auto; }
  .status ul { margin: 0; padding-left: 0; list-style: none; }
  .status li { margin: 2px 0; }
  .status p { margin: 4px 0 0; }
  .link { border: none; background: none; padding: 0; color: var(--accent); font-variant-numeric: tabular-nums; }
  .right { display: grid; grid-template-rows: minmax(0, 1.1fr) minmax(0, 1fr) minmax(0, 0.9fr) auto; gap: 8px; min-height: 0; }
  .right > .panel { min-height: 0; display: flex; flex-direction: column; }
  .right :global(figure) { border: none; padding: 0; }
  .right.stale > .panel { opacity: 0.5; }
  .empty { align-self: center; justify-self: center; }
  @media (max-width: 900px) {
    .body { display: flex; flex-direction: column; overflow-y: auto; }
    .left { height: 70dvh; flex: none; }
    .right { grid-template-rows: 280px 280px 280px auto; flex: none; }
  }
</style>
