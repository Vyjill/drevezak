<script lang="ts">
  // What the mics hear: SPL, phase and group delay at each, over the project's frequency
  // range, with the map's ground; the map's frequency is marked. Computed on a background
  // thread after every change; the last result stays on screen until the next one comes.
  import { Lane } from "../lib/background";
  import { loadSpecs, micSpecs } from "../lib/charts";
  import { debug, record } from "../lib/debug.svelte";
  import { display, smoother } from "../lib/display.svelte";
  import type { SolverInput } from "../lib/project";
  import type { Placement, StackResponse } from "../lib/solver";
  import { allMuted, holds, micName, roomOf, surroundings } from "../lib/stack";
  import { app } from "../lib/state.svelte";
  import Charts from "./Charts.svelte";

  let { designs, placements, selected }: { selected: number; designs: SolverInput[]; placements: Placement[] } = $props();

  const lane = new Lane("stackResponse");
  $effect(() => () => lane.stop());

  /** The last response, with the mics it is for. */
  let shown = $state.raw<{ r: StackResponse; mics: { name: string; slot: number }[] } | null>(null);
  let error = $state("");
  let loads = $state(false);
  let busy = $state(false);
  const hasMics = $derived(app.project.stack.mics.length > 0);
  const showLoad = $derived(!debug.noCoupling && selected >= 0 && (loads || !hasMics));
  const cabinet = $derived(shown?.r.cabinets.find((c) => c.placement === selected));

  /** The mics outside the room, which nothing is computed for. */
  const outside = $derived.by(() => {
    const room = roomOf(app.project.stack.field);
    return app.project.stack.mics.filter((m) => !holds(room, m.x, app.project.stack.field.height, m.z)).map(micName);
  });

  $effect(() => {
    const field = app.project.stack.field;
    const mics = $state.snapshot(app.project.stack.mics).filter((m) => holds(roomOf(field), m.x, field.height, m.z));
    const ground = $state.snapshot(surroundings(field));
    const args = [$state.snapshot(designs), $state.snapshot(placements), $state.snapshot(app.project.frequencies)] as const;
    if ((!mics.length && debug.noCoupling) || !placements.length || allMuted(placements)) {
      busy = false;
      shown = null;
      return;
    }
    const names = mics.map((m) => ({ name: micName(m), slot: m.slot }));
    busy = true;
    let current = true;
    lane.run(args[0], args[1], mics.map((m) => [m.x, field.height, m.z]), ground, args[2], !debug.noCoupling).then((got) => {
      if (!got || !current) return;
      busy = false;
      if ("error" in got) [shown, error] = [null, got.error];
      else {
        record("Mics", got.ms);
        [shown, error] = [{ r: got.ok, mics: names }, ""];
      }
    });
    return () => { current = false; };
  });
</script>

<div class="mics" aria-busy={busy}>
  {#if !placements.length}
    <p class="muted">Place cabinets to hear them at the mics.</p>
  {:else if allMuted(placements)}
    <p class="muted">Every cabinet is muted.</p>
  {:else}
    {#if error}<p class="problem">Response failed: {error}</p>{/if}
    {#if selected >= 0 && !debug.noCoupling}
      <div class="views">
        {#if hasMics}<button aria-pressed={!loads} onclick={() => loads = false}>Mics</button>{/if}
        <button aria-pressed={showLoad} onclick={() => loads = true}>Cabinet {selected + 1}</button>
      </div>
    {/if}
    {#if showLoad}
      {#if cabinet && shown}
        {#if !cabinet.impedance}<p class="muted">Muted. No drive impedance.</p>{/if}
        <Charts freqs={shown.r.freqs} specs={loadSpecs(cabinet)} count={cabinet.impedance ? 2 : 1} columns={1} />
      {:else if !error}
        <p class="muted">No cabinet response yet.</p>
      {/if}
    {:else}
      {#if outside.length}<p class="problem">{outside.join(", ")} {outside.length > 1 ? "are" : "is"} outside the room: move {outside.length > 1 ? "them" : "it"} in to hear the stack there.</p>{/if}
      <Charts freqs={shown?.r.freqs ?? null} specs={micSpecs(shown?.r ?? null, shown?.mics ?? [], app.project.stack.field.frequency, smoother(shown?.r.freqs, display.smoothing))} count={3} columns={1} />
    {/if}
  {/if}
</div>

<style>
  .views { display: flex; gap: 4px; margin-bottom: 4px; }
  button[aria-pressed="true"] { background: var(--accent); color: white; }
  .mics { height: 100%; min-height: 0; display: flex; flex-direction: column; }
  .mics[aria-busy="true"] > :global(.grid) { opacity: 0.6; }
  .mics > :global(.grid) { flex: 1; }
  p { margin: 8px; font-size: 12px; }
  .problem { color: var(--critical); }
</style>
