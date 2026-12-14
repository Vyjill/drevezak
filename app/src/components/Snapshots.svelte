<script lang="ts">
  // Named snapshots of the design, overlaid dashed on the charts. Each keeps one colour slot
  // (4–8) for its whole life, so hiding or deleting another never repaints it.
  import { schemaOf } from "../lib/solver";
  import { solverInput } from "../lib/project";
  import { app } from "../lib/state.svelte";

  const SLOTS = [3, 4, 5, 6, 7];
  const snaps = $derived(app.project.snapshots);
  const free = $derived(SLOTS.filter((s) => !snaps.some((x) => x.slot === s)));

  function add() {
    const p = app.project;
    const n = snaps.length + 1;
    app.change((q) =>
      q.snapshots.push({
        name: `${n}: ${schemaOf(p.enclosure, p.sources).name.split(" (")[0]}, ${p.driver.name}`,
        slot: free[0],
        visible: true,
        project: $state.snapshot(solverInput(p)),
      }),
    );
  }

  function restore(i: number) {
    const s = $state.snapshot(snaps[i].project);
    app.change((q) => {
      q.enclosure = s.enclosure;
      if (s.source !== undefined) q.sources[s.enclosure] = s.source;
      q.params[s.enclosure] = s.values;
      q.driver = s.driver;
      q.drive = s.drive;
      q.losses = s.losses;
    });
  }
</script>

<section class="panel">
  <h2>Comparison</h2>
  <button onclick={add} disabled={!free.length} title="Keeps the current design's curves on the charts, dashed">Add snapshot</button>
  <ul>
    {#each snaps as s, i (s.slot)}
      <li>
        <input type="checkbox" checked={s.visible} onchange={(e) => app.change((q) => (q.snapshots[i].visible = (e.target as HTMLInputElement).checked))} aria-label="Show {s.name}" />
        <span class="key" style:border-color="var(--series-{s.slot + 1})"></span>
        <input
          type="text"
          value={s.name}
          onchange={(e) => app.change((q) => (q.snapshots[i].name = (e.target as HTMLInputElement).value))}
          aria-label="Snapshot name"
        />
        <button onclick={() => restore(i)} title="Make this the current design">Restore</button>
        <button onclick={() => app.change((q) => q.snapshots.splice(i, 1))} title="Delete" aria-label="Delete {s.name}">✕</button>
      </li>
    {/each}
  </ul>
  {#if !snaps.length}<p class="muted">Snapshots keep a design's curves on the charts while you change it.</p>{/if}
</section>

<style>
  ul { list-style: none; margin: 8px 0 0; padding: 0; display: grid; gap: 4px; }
  li { display: flex; gap: 6px; align-items: center; }
  li input[type="text"] { flex: 1; min-width: 0; }
  .key { width: 16px; border-top: 2px dashed; flex: none; }
  p { margin: 6px 0 0; font-size: 12px; }
</style>
