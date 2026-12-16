<script lang="ts">
  // Datasheet editor with live derived values: Mms, Bl, Cms… to check against the datasheet.
  import { untrack } from "svelte";

  import { driverInfo, type DriverSpec } from "../lib/solver";

  interface Props {
    driver: DriverSpec;
    onsave: (d: DriverSpec, toLibrary: boolean) => void;
    oncancel: () => void;
  }
  let { driver, onsave, oncancel }: Props = $props();
  let d = $state(untrack(() => $state.snapshot(driver)));

  const FIELDS: [keyof DriverSpec, string, string, string][] = [
    ["Fs", "Fs", "Hz", "Free-air resonance"],
    ["Re", "Re", "Ω", "Voice-coil DC resistance"],
    ["Le", "Le", "mH", "Voice-coil inductance"],
    ["Qes", "Qes", "", "Electrical Q at Fs"],
    ["Qms", "Qms", "", "Mechanical Q at Fs"],
    ["Vas", "Vas", "L", "Air volume with the compliance of the suspension"],
    ["Sd", "Sd", "cm²", "Effective cone area"],
    ["Xmax", "Xmax", "mm", "Linear excursion, one way"],
    ["Pe", "Pe", "W", "Rated power (AES or nominal)"],
    ["cutout", "Cutout", "mm", "Front-mount cutout diameter"],
    ["depth", "Depth", "mm", "Mounting depth behind the baffle"],
    ["displacement", "Displacement", "L", "Volume the driver takes behind the baffle"],
  ];

  const info = $derived(driverInfo($state.snapshot(d)));
  let dialog: HTMLDialogElement;
  $effect(() => dialog.showModal());
</script>

<dialog bind:this={dialog} oncancel={oncancel} aria-label="Driver">
  <h2>Driver</h2>
  <label class="name">Name <input type="text" bind:value={d.name} /></label>
  <div class="fields">
    {#each FIELDS as [key, label, unit, help] (key)}
      <label title={help}>
        <span>{label}</span>
        <input type="number" step="any" bind:value={d[key] as number} />
        <span class="muted">{unit}</span>
      </label>
    {/each}
  </div>
  <label class="name">Note <input type="text" bind:value={d.note} placeholder="Source, estimated values…" /></label>
  {#if info.problems.length}
    <ul class="problems">{#each info.problems as p (p)}<li>{p}</li>{/each}</ul>
  {:else}
    <p class="derived">
      {#each info.derived as r (r.label)}<span><span class="muted">{r.label}</span> {r.value}</span>{/each}
    </p>
  {/if}
  <div class="buttons">
    <button onclick={oncancel}>Cancel</button>
    <button disabled={info.problems.length > 0} onclick={() => onsave($state.snapshot(d), false)} title="Use in this project only">Use</button>
    <button class="primary" disabled={info.problems.length > 0} onclick={() => onsave($state.snapshot(d), true)} title="Use, and save to my drivers (replaces a driver of the same name)">Use and save</button>
  </div>
</dialog>

<style>
  dialog { border: 1px solid var(--border); border-radius: 10px; background: var(--surface); color: var(--ink); width: min(520px, 96vw); }
  dialog::backdrop { background: rgba(0, 0, 0, 0.35); }
  h2 { margin: 0 0 10px; font-size: 15px; }
  .name { display: grid; grid-template-columns: 60px 1fr; align-items: center; margin-bottom: 8px; }
  .fields { display: grid; grid-template-columns: 1fr 1fr; gap: 6px 18px; margin-bottom: 10px; }
  .fields label { display: grid; grid-template-columns: 90px 1fr 30px; align-items: center; gap: 6px; }
  .fields input { width: 100%; }
  .derived { display: flex; flex-wrap: wrap; gap: 4px 14px; font-variant-numeric: tabular-nums; }
  .problems { color: var(--critical); margin: 0 0 8px; padding-left: 18px; }
  .buttons { display: flex; justify-content: flex-end; gap: 8px; }
  @media (max-width: 560px) {
    .fields { grid-template-columns: 1fr; }
  }
</style>
