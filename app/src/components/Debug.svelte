<script lang="ts">
  // The "debug" link at the toolbar's right end and the options it opens, each off and its box
  // unchecked in normal use; and, when an option asks for them, the solver's run times under the
  // link: the last and the median of each computation, and a bar for each of its recent ones,
  // the newest at the right. The options stay open while you use the app: Esc or the link closes them.
  import { HISTORY, debug, history, setDebug, type DebugOptions } from "../lib/debug.svelte";

  let open = $state(false);
  let root: HTMLDivElement;

  const OPTIONS: { key: keyof DebugOptions; label: string; title: string }[] = [
    { key: "times", label: "Show generation times", title: "The solver's last and median run times for the Cabinet tab, the map and the mics" },
    { key: "graphs", label: "Show timing history", title: `A bar for each of a computation's last ${HISTORY} run times` },
    { key: "noCoupling", label: "Disable coupling", title: "Solve each stack cabinet alone under the Cabinet tab's loads, its openings summed, instead of every opening loading every other one" },
  ];

  const runs = $derived(debug.times || debug.graphs ? history() : []);

  const median = (h: number[]) => {
    const s = [...h].sort((a, b) => a - b);
    return s.length % 2 ? s[(s.length - 1) / 2] : (s[s.length / 2 - 1] + s[s.length / 2]) / 2;
  };
  const ms = (t: number) => (t < 10 ? t.toFixed(1) : t.toFixed(0));

  const [W, H] = [120, 22];
  /** Returns the bars of run times `h`, `W` × `H` px, the newest at the right, scaled to the largest. */
  function bars(h: number[]): { x: number; y: number }[] {
    const top = Math.max(...h, 1e-9);
    return h.map((t, i) => ({ x: W - ((h.length - i) * W) / HISTORY, y: H - Math.max(1, (t / top) * H) }));
  }
</script>

<svelte:window
  onpointerdown={(e) => open && !root.contains(e.target as Node) && (open = false)}
  onkeydown={(e) => open && e.key === "Escape" && !document.querySelector("dialog[open]") && (open = false)}
/>

<div class="debug" bind:this={root}>
  <button class="link" aria-expanded={open} onclick={() => (open = !open)} title="Options to look under the hood">debug</button>
  <div class="drop">
    {#if open}
      <div class="options" role="group" aria-label="Debug options">
        {#each OPTIONS as o (o.key)}
          <label title={o.title}><input type="checkbox" checked={debug[o.key]} onchange={(e) => setDebug(o.key, (e.target as HTMLInputElement).checked)} />{o.label}</label>
        {/each}
        <p class="muted">Kept in this browser or app, not in projects.</p>
      </div>
    {/if}
    {#if runs.length}
      <aside class="times" aria-label="Run times">
        {#each runs as [name, h] (name)}
          <span class="name">{name}</span>
          {#if debug.times}<span class="ms" title="Last run, then the median of the last {h.length}">{ms(h.at(-1)!)} ms <span class="muted">· {ms(median(h))}</span></span>{/if}
          {#if debug.graphs}
            <svg width={W} height={H} viewBox="0 0 {W} {H}" role="img" aria-label="{name}: last {h.length} run times, longest {ms(Math.max(...h))} ms">
              {#each bars(h) as b, i (i)}<rect x={b.x} y={b.y} width={W / HISTORY - 0.4} height={H - b.y} />{/each}
            </svg>
            <span class="muted" title="The bars' scale: the longest run shown (ms)">{ms(Math.max(...h))}</span>
          {/if}
        {/each}
      </aside>
    {/if}
  </div>
</div>

<style>
  .debug { position: relative; }
  .link { border: none; background: none; padding: 2px 4px; font-size: 11px; color: var(--ink-2); text-decoration: underline dotted; }
  .link:hover, .link[aria-expanded="true"] { color: var(--ink); }
  .drop { position: absolute; top: calc(100% + 4px); right: 0; z-index: 20; display: flex; flex-direction: column; align-items: flex-end; gap: 4px; }
  .options, .times { background: var(--surface); border: 1px solid var(--border); border-radius: 8px; box-shadow: 0 6px 20px rgba(0, 0, 0, 0.18); }
  .options { min-width: 220px; display: flex; flex-direction: column; gap: 4px; padding: 8px 10px; }
  .options label { display: flex; gap: 6px; align-items: center; white-space: nowrap; }
  .options p { margin: 4px 0 0; font-size: 11px; }
  /* display only: clicks go through to the views under it */
  .times {
    pointer-events: none; padding: 6px 8px; font-size: 11px; font-variant-numeric: tabular-nums; white-space: nowrap;
    display: grid; grid-template-columns: repeat(4, auto); column-gap: 8px; row-gap: 3px; align-items: center;
  }
  .times:not(:has(svg)) { grid-template-columns: repeat(2, auto); }
  .times:not(:has(.ms)) { grid-template-columns: repeat(3, auto); }
  .ms { text-align: right; }
  rect { fill: var(--accent); }
</style>
