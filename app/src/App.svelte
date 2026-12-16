<script lang="ts">
  // The window: toolbar, then one of two tabs. Cabinet: controls on the left; section, diagram
  // or 3D, read-outs and charts on the right, all from one `evaluate` call. Stack: cabinets
  // placed together and their sound field (StackView). Everything derives from `app.project`.
  import Charts from "./components/Charts.svelte";
  import DesignBrowser from "./components/DesignBrowser.svelte";
  import Diagram from "./components/Diagram.svelte";
  import Documentation from "./components/Documentation.svelte";
  import DrivePanel from "./components/DrivePanel.svelte";
  import DriverPanel from "./components/DriverPanel.svelte";
  import EnclosureEditor from "./components/EnclosureEditor.svelte";
  import EnclosurePanel from "./components/EnclosurePanel.svelte";
  import Fold from "./components/Fold.svelte";
  import Help from "./components/Help.svelte";
  import LossesPanel from "./components/LossesPanel.svelte";
  import ParamControls from "./components/ParamControls.svelte";
  import Readouts from "./components/Readouts.svelte";
  import Section from "./components/Section.svelte";
  import Snapshots from "./components/Snapshots.svelte";
  import StackView from "./components/StackView.svelte";
  import Toolbar from "./components/Toolbar.svelte";
  import { cabinetSpecs, type Overlay, type SnapshotCurves } from "./lib/charts";
  import { browser } from "./lib/designs.svelte";
  import { display, smoother } from "./lib/display.svelte";
  import { currentValues, presetIndex, solverInput } from "./lib/project";
  import { evaluate, schemaOf, type Values } from "./lib/solver";
  import { timed } from "./lib/debug.svelte";
  import { savePng } from "./lib/image";
  import { app } from "./lib/state.svelte";

  let toolbar: Toolbar;
  let help = $state(false);
  /** The manual: closed (false), open where it was (true), or open at a page. */
  let docs = $state<boolean | string>(false);
  /** The enclosure editor: closed (null), on a user type (`id`), or on a new type (`id` null), maybe from a copy. */
  let editing = $state<{ id: string | null; copy?: { source: string; values: Values } } | null>(null);
  let view = $state<"diagram" | "3d">("diagram");
  let tab = $state<"cabinet" | "stack">("cabinet");
  /** The view shown full screen over the main area: the section, or the diagram or 3D panel. */
  let full = $state<"section" | "right" | null>(null);
  let panels: Record<"section" | "right", HTMLDivElement | undefined> = $state({ section: undefined, right: undefined });
  let saveError = $state("");

  /** Saves the full-screen view as a PNG: its caption over its drawing. */
  async function savePicture() {
    const panel = full && panels[full];
    const picture = panel?.querySelector<SVGSVGElement | HTMLCanvasElement>("figure svg[role='img'], figure canvas");
    if (!panel || !picture) return;
    const caption = panel.querySelector("figcaption")?.textContent?.split(":")[0]?.trim() ?? "View";
    try {
      saveError = "";
      await savePng(caption, picture);
    } catch (err) {
      saveError = `The image failed: ${err instanceof Error ? err.message : err}`;
    }
  }

  /** The part of the cabinet under the pointer, in the section or the diagram: both show it. */
  let hovered = $state<string | null>(null);
  const hover = (part: string | null) => (hovered = part);

  const input = $derived(solverInput($state.snapshot(app.project)));
  const ev = $derived(timed("Cabinet", () => evaluate(input)));

  const overlay = $derived.by((): Overlay | null => {
    if (!app.project.overlay) return null;
    const spl = [1, 2, 4, 8].map((n) => evaluate({ ...input, drive: { ...input.drive, cabinets: n } }).charts?.spl);
    return spl.every((s) => s) ? { spl: spl as Float64Array[] } : null;
  });

  const cache = new Map<string, SnapshotCurves["charts"] | null>();
  /** What the side panel's groups hold, shown while they are folded. */
  const notes = $derived.by(() => {
    const p = app.project;
    const schema = schemaOf(p.enclosure, p.sources);
    const preset = presetIndex(schema, currentValues(p));
    const level = `${p.drive.level} ${p.drive.mode === "volts" ? "V" : "W"}${p.drive.cabinets > 1 ? ` × ${p.drive.cabinets}` : ""}`;
    const n = p.snapshots.length;
    return {
      general: `${schema.name.split(" (")[0]} · ${p.driver.name} · ${level}`,
      parameters: preset < 0 ? "custom values" : schema.presets[preset].name,
      comparison: n ? `${n} snapshot${n > 1 ? "s" : ""}` : "none",
    };
  });

  const snapshots = $derived.by((): SnapshotCurves[] => {
    const freqs = $state.snapshot(app.project.frequencies);
    const out: SnapshotCurves[] = [];
    for (const s of $state.snapshot(app.project.snapshots)) {
      if (!s.visible) continue;
      const p = { ...s.project, frequencies: freqs };
      const key = JSON.stringify(p);
      if (!cache.has(key)) cache.set(key, evaluate(p).charts);
      const charts = cache.get(key);
      if (charts) out.push({ name: s.name, slot: s.slot, charts });
    }
    return out;
  });

  function keys(e: KeyboardEvent) {
    // a dialog (help, the documentation, the enclosure editor) handles its own keys
    if (document.querySelector("dialog[open]")) return;
    if (e.key === "Escape" && full) {
      full = null;
      return;
    }
    if (e.key === "F1") {
      e.preventDefault();
      docs = true;
      return;
    }
    const typing = e.target instanceof HTMLInputElement && e.target.type !== "range" && e.target.type !== "checkbox";
    if (!(e.ctrlKey || e.metaKey)) return;
    const k = e.key.toLowerCase();
    const act = (fn: () => void) => {
      e.preventDefault();
      fn();
    };
    if (k === "z" && !typing) act(() => (e.shiftKey ? app.redo() : app.undo()));
    else if (k === "y" && !typing) act(() => app.redo());
    else if (k === "s") act(() => toolbar.save(e.shiftKey));
    else if (k === "o") act(() => toolbar.open());
    else if (k === "n") act(() => toolbar.create());
    else if (k === "p") act(() => (browser.mode = tab === "stack" ? "add" : "open"));
  }
</script>

<svelte:window onkeydown={keys} onbeforeunload={(e) => app.dirty && e.preventDefault()} />

<!-- A view's corner: its full-screen button, or once full screen, Save PNG and Close. -->
{#snippet corner(which: "section" | "right")}
  <div class="corner">
    {#if full === which}
      {#if saveError}<span class="error">{saveError}</span>{/if}
      <button onclick={savePicture} title="Save this view as a PNG image">Save PNG</button>
      <button onclick={() => (full = null)} title="Back (Esc)">Close</button>
    {:else}
      <button class="icon" onclick={() => (full = which)} title="Full screen, and PNG export" aria-label="Full screen">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 6V2h4M10 2h4v4M14 10v4h-4M6 14H2v-4" /></svg>
      </button>
    {/if}
  </div>
{/snippet}

<div class="shell">
  <Toolbar bind:this={toolbar} bind:tab onhelp={() => (help = true)} ondocs={(page) => (docs = page ?? true)} />
  {#if tab === "stack"}
    <StackView />
  {:else}
    <aside>
      <Fold id="cabinet.general" title="General" group note={notes.general}>
        <EnclosurePanel onedit={(id, copy) => (editing = { id, copy })} />
        <DriverPanel />
        <DrivePanel />
      </Fold>
      <Fold id="cabinet.parameters" title="Parameters" group note={notes.parameters}>
        <ParamControls />
        <LossesPanel />
      </Fold>
      <Fold id="cabinet.comparison" title="Comparison" group note={notes.comparison}>
        <Snapshots />
      </Fold>
    </aside>
    <main>
      <div class="views">
        <div class="panel section" class:full={full === "section"} bind:this={panels.section}>
          {@render corner("section")}
          <Section {ev} highlight={hovered} onhover={hover} />
        </div>
        <div class="panel right" class:full={full === "right"} bind:this={panels.right}>
          <div class="tabs" role="tablist">
            <button role="tab" aria-selected={view === "diagram"} class:on={view === "diagram"} onclick={() => (view = "diagram")}>Acoustic diagram</button>
            <button role="tab" aria-selected={view === "3d"} class:on={view === "3d"} onclick={() => (view = "3d")}>3D</button>
            {@render corner("right")}
          </div>
          <div class="tab">
            {#if view === "diagram"}
              <Diagram network={ev.network} highlight={hovered} onhover={hover} />
            {:else}
              {#await import("./components/View3D.svelte")}
                <span class="muted">Loading 3D…</span>
              {:then { default: View3D } }
                <View3D section={ev.section} kind={app.project.enclosure} highlight={hovered} />
              {:catch error}
                <span class="error">Could not load 3D. {String(error)}</span>
              {/await}
            {/if}
          </div>
        </div>
      </div>
      <Readouts {ev} />
      <div class="charts">
        <Charts freqs={ev.charts?.freqs ?? null} specs={cabinetSpecs(ev.charts, app.project.driver.Xmax, overlay, snapshots, smoother(ev.charts?.freqs, display.smoothing))} count={8} columns={4} />
      </div>
    </main>
  {/if}
</div>

{#if help}<Help onclose={() => (help = false)} />{/if}
{#if docs !== false}<Documentation at={typeof docs === "string" ? docs : undefined} onclose={() => (docs = false)} />{/if}
{#if browser.mode}<DesignBrowser mode={browser.mode} onclose={() => (browser.mode = null)} />{/if}
{#if editing}<EnclosureEditor id={editing.id} copy={editing.copy} onclose={() => (editing = null)} />{/if}

<style>
  .shell {
    display: grid; height: 100vh; height: 100dvh;
    grid-template-columns: 330px minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr);
  }
  .shell > :global(header) { grid-column: 1 / -1; }
  aside { overflow-y: auto; padding: 10px; display: flex; flex-direction: column; gap: 14px; border-right: 1px solid var(--border); }
  /* Positioned: a chart opened full screen covers it. */
  main { position: relative; display: grid; grid-template-rows: minmax(220px, 36%) auto minmax(0, 1fr); gap: 8px; padding: 10px; min-height: 0; }
  .views { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.25fr); gap: 8px; min-height: 0; }
  .views > .panel { min-height: 0; display: flex; flex-direction: column; position: relative; }
  .views > .panel.full { position: absolute; inset: 10px; z-index: 10; box-shadow: 0 4px 24px rgba(0, 0, 0, 0.18); }
  .corner { display: flex; align-items: center; gap: 6px; margin-left: auto; }
  .section > .corner { position: absolute; top: 6px; right: 8px; z-index: 1; }
  .section :global(figcaption) { padding-right: 24px; }
  .section.full :global(figcaption) { padding-right: 160px; }
  .corner .icon { padding: 2px; border-color: transparent; background: none; color: var(--ink-2); display: grid; }
  .corner .icon svg { width: 13px; height: 13px; fill: none; stroke: currentColor; stroke-width: 1.5; }
  .corner .error { color: var(--critical); font-size: 12px; }
  .section :global(figure), .tab :global(figure) { border: none; padding: 0; }
  .tabs { display: flex; gap: 4px; margin-bottom: 6px; }
  .tabs button { border-radius: 6px; padding: 2px 10px; }
  .tabs button.on { background: var(--accent); color: #fff; border-color: transparent; }
  .tab { flex: 1; min-height: 0; }
  .charts { min-height: 0; }
  :global(figure.panel) { background: transparent; }

  /* Narrow screens (900 px, as in StackView and Charts): one column that scrolls, the panels in
     as many columns as fit, then the views, the read-outs and the charts at fixed heights. */
  @media (max-width: 900px) {
    .shell { height: auto; min-height: 100dvh; grid-template-columns: minmax(0, 1fr); grid-template-rows: auto; }
    aside { display: block; columns: 300px; column-gap: 8px; overflow: visible; border-right: none; border-bottom: 1px solid var(--border); }
    aside > :global(*) { margin-bottom: 8px; }
    main { display: flex; flex-direction: column; }
    .views { grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); }
    .views > .panel { height: 320px; }
    .views > .panel.full { position: fixed; inset: 8px; height: auto; z-index: 30; }
    .charts { --chart-columns: 2; --chart-row: 230px; }
  }
  @media (max-width: 420px) {
    .charts { --chart-columns: 1; }
  }
</style>
