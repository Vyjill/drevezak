<script lang="ts">
  // Small's losses: box leakage Ql and vent loss Qp, each on or off.
  import { DEFAULT_LOSSES } from "../lib/project";
  import { app } from "../lib/state.svelte";
  import Fold from "./Fold.svelte";
  import ParamRow from "./ParamRow.svelte";

  const p = $derived(app.project);
</script>

<Fold id="cabinet.losses" title="Losses">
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
</Fold>

<style>
  .check { display: flex; gap: 6px; align-items: center; margin: 4px 0; }
</style>
