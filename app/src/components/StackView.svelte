<script lang="ts">
  // The Stack tab: the designs, the selected cabinet and the mics on the left; on the right
  // the front view, where cabinets are placed, above the map of the sound field around them
  // and, once there are mics, what they hear.
  // Keys: Delete removes the selected cabinet, arrows nudge it 10 mm (Shift: 100 mm), R turns
  // it a quarter turn clockwise (Shift+R: anticlockwise), Escape deselects.
  import { debug } from "../lib/debug.svelte";
  import { solverInput } from "../lib/project";
  import { stackCabinets } from "../lib/solver";
  import { designInputs, micro, placements as placementsOf, rotate } from "../lib/stack";
  import { app } from "../lib/state.svelte";
  import FieldMap from "./FieldMap.svelte";
  import MicCharts from "./MicCharts.svelte";
  import StackFront from "./StackFront.svelte";
  import StackPanel from "./StackPanel.svelte";

  let selected = $state<number | null>(null);
  // read only what the designs depend on, so that moving cabinets does not rebuild them
  const current = $derived($state.snapshot(solverInput(app.project)));
  const designs = $derived(designInputs($state.snapshot(app.project.stack.designs), current));
  const shapes = $derived(stackCabinets(designs));
  const placements = $derived(placementsOf(app.project.stack));
  const mics = $derived(app.project.stack.mics.length > 0 || (selected !== null && !debug.noCoupling));

  $effect(() => {
    if (selected !== null && !app.project.stack.cabinets.some((c) => c.id === selected)) selected = null;
  });

  function keys(e: KeyboardEvent) {
    if (document.querySelector("dialog[open]") || e.ctrlKey || e.metaKey || e.altKey) return;
    const t = e.target;
    if (t instanceof HTMLInputElement || t instanceof HTMLSelectElement || t instanceof HTMLTextAreaElement) return;
    const i = app.project.stack.cabinets.findIndex((c) => c.id === selected);
    if (e.key === "Escape") selected = null;
    if (i < 0) return;
    const step = e.shiftKey ? 0.1 : 0.01;
    const moves: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, step], ArrowDown: [0, -step] };
    if (e.key === "Delete" || e.key === "Backspace") {
      e.preventDefault();
      app.change((q) => q.stack.cabinets.splice(i, 1));
    } else if (e.key === "r" || e.key === "R") {
      e.preventDefault();
      const c = app.project.stack.cabinets[i];
      const turned = rotate($state.snapshot(c), shapes[c.design]?.size ?? [0, 0, 0], (c.rotation ?? 0) + (e.shiftKey ? -1 : 1));
      app.change((q) => {
        q.stack.cabinets[i] = turned;
      });
    } else if (e.key === "m" || e.key === "M") {
      e.preventDefault();
      app.change((q) => {
        q.stack.cabinets[i].muted = !q.stack.cabinets[i].muted;
      });
    } else if (moves[e.key]) {
      e.preventDefault();
      const [dx, dy] = moves[e.key];
      app.change((q) => {
        const c = q.stack.cabinets[i];
        c.x = micro(c.x + dx);
        c.y = micro(Math.max(0, c.y + dy));
      });
    }
  }
</script>

<svelte:window onkeydown={keys} />

<aside>
  <StackPanel {shapes} bind:selected />
</aside>
<main class:mics>
  <div class="panel front"><StackFront {shapes} bind:selected /></div>
  <div class="panel map"><FieldMap {designs} {placements} {shapes} bind:selected /></div>
  {#if mics}<div class="heard"><MicCharts {designs} {placements} selected={app.project.stack.cabinets.findIndex((c) => c.id === selected)} /></div>{/if}
</main>

<style>
  aside { overflow-y: auto; padding: 10px; display: flex; flex-direction: column; gap: 14px; border-right: 1px solid var(--border); }
  main { position: relative; display: grid; grid-template: "front front" minmax(180px, 34%) "map map" minmax(0, 1fr) / minmax(0, 1fr) minmax(0, 0.55fr); gap: 8px; padding: 10px; min-height: 0; }
  main.mics { grid-template-areas: "front front" "map heard"; }
  .front { grid-area: front; }
  .map { grid-area: map; }
  .heard { grid-area: heard; min-height: 0; }
  .panel { min-height: 0; display: flex; flex-direction: column; }

  /* Narrow screens: one column that scrolls (see App.svelte). */
  @media (max-width: 900px) {
    aside { display: block; columns: 300px; column-gap: 8px; overflow: visible; border-right: none; border-bottom: 1px solid var(--border); }
    aside > :global(*) { margin-bottom: 8px; }
    main, main.mics { display: flex; flex-direction: column; }
    .front { height: 280px; }
    .map { height: 80vh; min-height: 440px; max-height: 760px; }
    .heard { --chart-columns: 3; --chart-row: 220px; }
  }
  @media (max-width: 560px) {
    .heard { --chart-columns: 1; }
  }
</style>
