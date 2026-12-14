<script lang="ts">
  // Read-outs (volumes, tunings, sizes, drive) and warnings for the current design.
  import type { Evaluation } from "../lib/solver";

  let { ev }: { ev: Evaluation } = $props();
</script>

<section class="panel" aria-live="polite">
  <dl>
    {#each ev.readouts as r (r.label)}
      <div><dt>{r.label}</dt><dd>{r.value}</dd></div>
    {/each}
  </dl>
  {#if ev.warnings.length || ev.error}
    <ul class="warnings">
      {#each ev.warnings as w (w)}<li><span class="icon" aria-label="Warning">!</span>{w}</li>{/each}
      {#if ev.error}<li><span class="icon" aria-label="Error">!</span>Cannot solve: {ev.error}</li>{/if}
    </ul>
  {/if}
</section>

<style>
  dl { display: flex; flex-wrap: wrap; gap: 4px 22px; margin: 0; }
  dl div { display: flex; gap: 6px; align-items: baseline; }
  dt { color: var(--ink-2); }
  dd { margin: 0; font-variant-numeric: tabular-nums; }
  .warnings { list-style: none; margin: 8px 0 0; padding: 0; display: flex; flex-wrap: wrap; gap: 4px 18px; }
  .warnings li { display: flex; gap: 6px; align-items: center; }
  .icon {
    display: inline-grid; place-items: center; width: 16px; height: 16px; border-radius: 50%;
    background: var(--critical); color: #fff; font-weight: 700; font-size: 11px; flex: none;
  }
</style>
