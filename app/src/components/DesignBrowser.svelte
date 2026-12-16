<script module lang="ts">
  import type { Facet } from "../lib/designs.svelte";

  // kept for the session: the browser reopens as it was left
  let lastGrouping: Facet[] = ["type"];
  let lastOpen: string[] | null = null;
  let lastKeep = false;
</script>

<script lang="ts">
  // The design browser: every design, as a tree grouped by facets while the search is empty,
  // as a ranked list (type › name) while it is not. The focus stays in the search field: arrows
  // move through the list, Right and Left open and close groups, Enter opens or adds the design.
  // The preview runs the design with the project's frequencies, against the current design.
  import privateDesigns from "virtual:private-designs";
  import { SvelteSet } from "svelte/reactivity";
  import { untrack } from "svelte";

  import { fromTop, type Colors, type Line, type Spec } from "../lib/charts";
  import {
    GROUPINGS,
    FACETS,
    ORIGINS,
    STACK_DESIGNS,
    addToStack,
    collect,
    currentIndex,
    designInput,
    openDesign,
    projectDesign,
    recent,
    remember,
    search,
    tree,
    type Design,
    type Group,
  } from "../lib/designs.svelte";
  import { library } from "../lib/enclosures.svelte";
  import { parseProject, solverInput } from "../lib/project";
  import { evaluate, schemaOf, stackCabinets } from "../lib/solver";
  import { app } from "../lib/state.svelte";
  import { baseName, openText } from "../lib/storage";
  import Charts from "./Charts.svelte";
  import Readouts from "./Readouts.svelte";
  import Section from "./Section.svelte";

  /** `mode`: "open" makes the chosen design the Cabinet tab's, "add" adds it to the stack. */
  let { mode, onclose }: { mode: "open" | "add"; onclose: () => void } = $props();

  interface Row {
    id: string;
    depth: number;
    /** The group row above it, if any. */
    parent: string | null;
    group?: { id: string; label: string; count: number };
    design?: Design;
    /** Shows the design's type before its name, marking these offsets: in search results and Recent. */
    marks?: { name: number[]; typeName: number[] };
  }

  let dialog: HTMLDialogElement;
  let field: HTMLInputElement;
  let query = $state("");
  let grouping = $state(lastGrouping);
  let keep = $state(lastKeep);
  let error = $state("");
  const project = $derived($state.snapshot(app.project));
  const designs = $derived(collect(project, library.items, privateDesigns, untrack(() => mode) === "add"));
  const full = $derived(mode === "add" && project.stack.designs.length >= STACK_DESIGNS);
  const recents = $derived(
    recent()
      .map((k) => designs.find((d) => d.key === k))
      .filter((d) => d !== undefined),
  );

  // open at first: Recent, and the groups holding the current design
  const here = untrack(() => designs[currentIndex(designs, project)]);
  const expanded = new SvelteSet<string>(
    lastOpen ?? ["recent", ...(here ? groupPath(here, untrack(() => grouping)) : [])],
  );
  let active = $state<string | null>(here ? `d:${here.key}` : null);

  /** Returns the ids of the groups that hold design `d` in a tree grouped by `levels`, outermost first. */
  function groupPath(d: Design, levels: Facet[]): string[] {
    let id = "";
    return levels.map((f) => (id = `${id}/${FACETS[f].of(d)}`));
  }

  const rows = $derived.by((): Row[] => {
    if (query.trim()) return search(designs, query).map((h) => ({ id: `d:${h.design.key}`, depth: 0, parent: null, design: h.design, marks: h.marks }));
    const out: Row[] = [];
    if (recents.length) {
      out.push({ id: "g:recent", depth: 0, parent: null, group: { id: "recent", label: "Recent", count: recents.length } });
      if (expanded.has("recent")) for (const d of recents) out.push({ id: `r:${d.key}`, depth: 1, parent: "g:recent", design: d, marks: { name: [], typeName: [] } });
    }
    const walk = (groups: Group[], depth: number, parent: string | null) => {
      for (const g of groups) {
        const id = `g:${g.id}`;
        out.push({ id, depth, parent, group: g });
        if (!expanded.has(g.id)) continue;
        walk(g.groups, depth + 1, id);
        for (const d of g.designs) out.push({ id: `d:${d.key}`, depth: depth + 1, parent: id, design: d });
      }
    };
    walk(tree(designs, grouping), 0, null);
    return out;
  });
  const index = $derived(Math.max(0, rows.findIndex((r) => r.id === active)));
  const row = $derived<Row | undefined>(rows[index]);
  const picked = $derived(row?.design ?? null);

  /** Outside sizes (mm), by design key; null for a design that does not build. */
  const sizes = $derived.by(() => {
    const got = stackCabinets(designs.map((d) => designInput(d, project, true)));
    return new Map(designs.map((d, i) => [d.key, got[i].error ? null : got[i].size.map((v) => Math.round(v * 1000))]));
  });

  const input = $derived(picked ? designInput(picked, project, keep) : null);
  const ev = $derived(input ? evaluate(input) : null);
  const now = $derived(evaluate(solverInput(project)));
  const spl = (colors: Colors): Spec[] => {
    if (!ev?.charts) return [];
    const lines: Line[] = [{ label: picked!.name, values: ev.charts.spl, color: colors.series[0] }];
    if (now.charts) lines.push({ label: "Current design", values: now.charts.spl, color: colors.ordinal[2], width: 1.5, dash: [6, 4] });
    return [{ title: "SPL at 1 m (dB)", help: "This design against the current one, both at the current drive unless the design brings its own.", lines, range: fromTop(60, 5) }];
  };

  $effect(() => {
    dialog.showModal();
    field.focus();
  });
  $effect(() => {
    document.getElementById(`design-row-${index}`)?.scrollIntoView({ block: "nearest" });
  });

  function close() {
    lastGrouping = grouping;
    lastOpen = [...expanded];
    lastKeep = keep;
    onclose();
  }

  /** Opens design `d` into the Cabinet tab, or adds it to the stack, then closes. */
  function act(d: Design | null = picked) {
    if (!d || full) return;
    remember(d.key);
    if (mode === "open") openDesign(d, keep);
    else addToStack(d, keep);
    close();
  }

  /** Takes the design of a project file chosen by the user. */
  async function fromFile() {
    error = "";
    try {
      const got = await openText("Take the design of a project");
      if (got) act(projectDesign("file", baseName(got.file).replace(/\.drevezak\.json$|\.json$/, ""), parseProject(got.text)));
    } catch (e) {
      error = `Cannot read the project: ${e instanceof Error ? e.message : e}`;
    }
  }

  function toggle(g: string) {
    if (expanded.has(g)) expanded.delete(g);
    else expanded.add(g);
  }

  const move = (i: number) => (active = rows[Math.min(Math.max(i, 0), rows.length - 1)]?.id ?? null);

  function keys(e: KeyboardEvent) {
    const searching = query.trim() !== "";
    const g = row?.group;
    if (e.key === "ArrowDown") move(index + 1);
    else if (e.key === "ArrowUp") move(index - 1);
    else if (e.key === "PageDown") move(index + 10);
    else if (e.key === "PageUp") move(index - 10);
    else if (e.key === "Enter") g ? toggle(g.id) : act();
    else if (e.key === "ArrowRight" && !searching && row) {
      if (g && !expanded.has(g.id)) expanded.add(g.id);
      else if (g) move(index + 1);
    } else if (e.key === "ArrowLeft" && !searching && row) {
      if (g && expanded.has(g.id)) expanded.delete(g.id);
      else if (row.parent) active = row.parent;
    } else return;
    e.preventDefault();
  }

  /** Splits `text` into runs, marked where `at` lists their offsets. */
  function runs(text: string, at: number[] = []): { text: string; mark: boolean }[] {
    const set = new Set(at);
    const out: { text: string; mark: boolean }[] = [];
    [...text].forEach((c, i) => {
      const mark = set.has(i);
      if (out.length && out[out.length - 1].mark === mark) out[out.length - 1].text += c;
      else out.push({ text: c, mark });
    });
    return out;
  }

  const sizeText = (s: number[] | null | undefined) => (s ? s.join(" × ") : s === null ? "does not build" : "");
  const driverName = (d: Design) => (d.own && !keep ? d.own.driver.name : project.driver.name);
</script>

{#snippet marked(text: string, at?: number[])}{#each runs(text, at) as r, i (i)}{#if r.mark}<mark>{r.text}</mark>{:else}{r.text}{/if}{/each}{/snippet}

<dialog bind:this={dialog} oncancel={close} aria-labelledby="browser-title">
  <div class="layout">
    <header>
      <strong id="browser-title">{mode === "open" ? "Open a design" : "Add a design to the stack"}</strong>
      <span class="grow"></span>
      <label>
        <span class="muted">Group by</span>
        <select value={GROUPINGS.findIndex((g) => g.join() === grouping.join())} onchange={(e) => (grouping = GROUPINGS[Number((e.target as HTMLSelectElement).value)])}>
          {#each GROUPINGS as g, i (i)}<option value={i}>{g.map((f) => FACETS[f].label).join(" › ")}</option>{/each}
        </select>
      </label>
      <button onclick={close} title="Close (Esc)">Close</button>
    </header>
    <input
      bind:this={field}
      bind:value={query}
      onkeydown={keys}
      type="search"
      placeholder="Search by name, type, driver or origin"
      role="combobox"
      aria-label="Search designs"
      aria-expanded="true"
      aria-controls="design-list"
      aria-activedescendant={rows.length ? `design-row-${index}` : undefined}
      autocomplete="off"
      spellcheck="false"
    />
    <div class="body">
      <div class="list" id="design-list" role={query.trim() ? "listbox" : "tree"} aria-label="Designs">
        {#each rows as r, i (r.id)}
          <!-- the search field handles the keys; a click only moves the selection -->
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div
            id="design-row-{i}"
            class="row"
            class:active={i === index}
            class:group={r.group}
            role={query.trim() ? "option" : "treeitem"}
            aria-level={query.trim() ? undefined : r.depth + 1}
            aria-expanded={r.group ? expanded.has(r.group.id) : undefined}
            aria-selected={i === index}
            tabindex="-1"
            style:padding-left="{8 + r.depth * 16}px"
            onclick={() => {
              active = r.id;
              if (r.group) toggle(r.group.id);
              field.focus();
            }}
            ondblclick={() => r.design && act(r.design)}
          >
            {#if r.group}
              <span class="chevron" aria-hidden="true">{expanded.has(r.group.id) ? "▾" : "▸"}</span>
              <span class="name">{r.group.label}</span>
              <span class="muted count">{r.group.count}</span>
            {:else if r.design}
              <span class="name">
                {#if r.marks}<span class="muted">{@render marked(r.design.typeName, r.marks.typeName)}{" › "}</span>{/if}{@render marked(r.design.name, r.marks?.name)}
              </span>
              {#if r.design.origin !== "builtin" && (r.marks || !grouping.includes("origin"))}<span class="badge">{ORIGINS[r.design.origin]}</span>{/if}
              <span class="muted size" title="Outside width × height × depth (mm)">{sizeText(sizes.get(r.design.key))}</span>
            {/if}
          </div>
        {:else}
          <p class="muted empty">No design matches.</p>
        {/each}
      </div>
      <div class="preview">
        {#if picked && ev}
          <p class="crumbs"><span class="muted">{picked.typeName} ›</span> <strong>{picked.name}</strong></p>
          <p class="muted small">{ORIGINS[picked.origin]} · {driverName(picked)}{picked.own && !keep ? " (its own)" : " (the current driver)"}</p>
          <p class="small">{schemaOf(picked.type, picked.source ? { [picked.type]: picked.source } : {}).description}</p>
          <div class="drawing"><Section {ev} interactive={false} /></div>
          <Readouts {ev} />
          <div class="chart"><Charts freqs={ev.charts?.freqs ?? null} specs={spl} count={1} columns={1} /></div>
        {:else if row?.group}
          <p class="muted">{row.group.label}: {row.group.count} design{row.group.count === 1 ? "" : "s"}.</p>
        {/if}
      </div>
    </div>
    <footer>
      <button onclick={fromFile} disabled={full} title="The design of a saved project: its enclosure, values, driver and drive">From a project file…</button>
      <label title="Designs that come from a project (private designs, snapshots, files) bring their own driver, drive and losses">
        <input type="checkbox" bind:checked={keep} /> Keep the current driver and drive
      </label>
      {#if error}<span class="problem">{error}</span>{/if}
      {#if full}<span class="muted">The stack has {STACK_DESIGNS} designs: remove one first.</span>{/if}
      <span class="grow"></span>
      <button class="primary" onclick={() => act()} disabled={!picked || full}>{mode === "open" ? "Open" : "Add to stack"}</button>
    </footer>
  </div>
</dialog>

<style>
  dialog {
    width: min(1180px, 96vw); height: min(760px, 92vh); max-width: none; max-height: none; padding: 0;
    border: 1px solid var(--border); border-radius: 10px; background: var(--surface); color: var(--ink);
  }
  dialog::backdrop { background: rgba(0, 0, 0, 0.35); }
  .layout { display: grid; grid-template-rows: auto auto minmax(0, 1fr) auto; height: 100%; }
  header, footer { display: flex; align-items: center; gap: 10px; padding: 8px 12px; flex-wrap: wrap; }
  header { border-bottom: 1px solid var(--border); }
  footer { border-top: 1px solid var(--border); }
  label { display: flex; align-items: center; gap: 6px; }
  .grow { flex: 1; }
  input[type="search"] { margin: 10px 12px 6px; padding: 6px 10px; font-size: 14px; border: 1px solid var(--border); border-radius: 6px; background: var(--surface); }
  .body { display: grid; grid-template-columns: minmax(0, 1fr) minmax(360px, 0.9fr); min-height: 0; }
  .list { overflow-y: auto; padding: 4px 6px 8px; border-right: 1px solid var(--border); }
  .row { display: flex; align-items: baseline; gap: 8px; padding: 3px 8px; border-radius: 5px; cursor: default; user-select: none; }
  .row.group { font-weight: 600; }
  .row.active { background: color-mix(in srgb, var(--accent) 16%, transparent); }
  .chevron { width: 10px; color: var(--ink-2); flex: none; }
  .name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .count, .size { font-variant-numeric: tabular-nums; font-weight: 400; white-space: nowrap; }
  .badge { font-size: 11px; padding: 0 6px; border-radius: 8px; border: 1px solid var(--border); color: var(--ink-2); }
  mark { background: none; color: var(--accent); font-weight: 600; }
  .empty { padding: 8px; }
  .preview { position: relative; overflow-y: auto; padding: 10px 14px; display: flex; flex-direction: column; gap: 6px; }
  .preview p { margin: 0; }
  .crumbs { font-size: 14px; }
  .small { font-size: 12px; line-height: 1.4; }
  .drawing { height: 210px; display: flex; flex-direction: column; flex: none; }
  .drawing :global(figure) { border: none; padding: 0; }
  .preview :global(section.panel) { padding: 6px 8px; }
  .chart { height: 210px; flex: none; }
  .problem { color: var(--critical); }
  @media (max-width: 900px) {
    dialog { height: 92dvh; }
    .body { grid-template-columns: minmax(0, 1fr); grid-template-rows: minmax(0, 1fr) minmax(0, 1.4fr); }
    .list { border-right: none; border-bottom: 1px solid var(--border); }
  }
</style>
