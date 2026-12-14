<script lang="ts">
  // Drive level, cabinet count, frequency range and losses.
  import { DEFAULT_LOSSES } from "../lib/project";
  import { app } from "../lib/state.svelte";
  import ParamRow from "./ParamRow.svelte";

  const p = $derived(app.project);
  const CABINETS = [1, 2, 4, 8, 16];

  function setNumber(fn: (v: number) => void) {
    return (e: Event) => {
      const v = Number((e.target as HTMLInputElement).value);
      if (Number.isFinite(v) && v > 0) app.change(() => fn(v));
    };
  }
</script>

<section class="panel">
  <h2>Drive</h2>
  <div class="grid">
    <label for="mode" title="Volts rms per cabinet, or power into the DC resistance of one cabinet's drivers in parallel.">Level</label>
    <span class="inline">
      <input
        id="level"
        type="number"
        step={p.drive.mode === "volts" ? 0.01 : 1}
        min="0"
        value={p.drive.level}
        onchange={setNumber((v) => (app.project.drive.level = v))}
        aria-label="Drive level"
      />
      <select
        id="mode"
        value={p.drive.mode}
        onchange={(e) => app.change((q) => (q.drive.mode = (e.target as HTMLSelectElement).value as "volts" | "watts"))}
      >
        <option value="volts">V rms</option>
        <option value="watts">W into Re</option>
      </select>
    </span>
    <label for="cabinets" title="Identical cabinets packed together, each driven at this level. Charts show the whole array; impedance is per cabinet.">Cabinets</label>
    <select
      id="cabinets"
      value={p.drive.cabinets}
      onchange={(e) => app.change((q) => (q.drive.cabinets = Number((e.target as HTMLSelectElement).value)))}
    >
      {#each CABINETS as n (n)}<option value={n}>{n}</option>{/each}
    </select>
    <label for="fmin" title="Frequency range of the charts, and how many points per curve.">Range (Hz)</label>
    <span class="inline">
      <input id="fmin" type="number" min="1" step="1" value={p.frequencies.min} onchange={setNumber((v) => (app.project.frequencies.min = v))} aria-label="Lowest frequency" />
      <span class="muted">to</span>
      <input type="number" min="2" step="10" value={p.frequencies.max} onchange={setNumber((v) => (app.project.frequencies.max = v))} aria-label="Highest frequency" />
    </span>
  </div>
  <label class="check" title="Overlays the SPL of 1, 2, 4 and 8 cabinets, in grays, on the SPL chart.">
    <input type="checkbox" checked={p.overlay} onchange={(e) => app.change((q) => (q.overlay = (e.target as HTMLInputElement).checked))} />
    Overlay 1 / 2 / 4 / 8 cabinets on SPL
  </label>
</section>

<section class="panel">
  <h2>Losses</h2>
  {#each [["ql", "Leakage", "Box leakage Ql, Small's definition, at each vented chamber's tuning: a resistance from the chamber to the outside. 7 is typical; higher is tighter. Sealed and distributed chambers get none."], ["qp", "Vent loss", "Vent loss Qp at the chamber's tuning: a resistance in series with each vent. 100 is a good vent; lower is lossier."]] as [key, label, help] (key)}
    {@const k = key as "ql" | "qp"}
    <label class="check" title={help}>
      <input
        type="checkbox"
        checked={p.losses[k] !== null}
        onchange={(e) => app.change((q) => (q.losses[k] = (e.target as HTMLInputElement).checked ? DEFAULT_LOSSES[k] : null))}
      />
      {label}
    </label>
    {#if p.losses[k] !== null}
      <ParamRow label="Q{k.slice(1)}" {help} value={p.losses[k]!} min={k === "ql" ? 1 : 5} max={k === "ql" ? 50 : 500} step={k === "ql" ? 0.5 : 5} onchange={(v) => (app.project.losses[k] = v)} />
    {/if}
  {/each}
</section>

<style>
  .grid { display: grid; grid-template-columns: auto 1fr; gap: 6px 10px; align-items: center; margin-bottom: 8px; }
  .inline { display: flex; gap: 6px; align-items: center; }
  .inline input { width: 72px; }
  .check { display: flex; gap: 6px; align-items: center; margin: 4px 0; }
</style>
