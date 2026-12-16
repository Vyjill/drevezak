<script lang="ts">
  // Driver choice: built-ins, the user's library, or the project's own copy. The project
  // always stores the driver's values, so editing the library never changes a saved design.
  import { onMount } from "svelte";

  import { builtinDrivers, driverInfo, type DriverSpec } from "../lib/solver";
  import { app } from "../lib/state.svelte";
  import { loadLibrary, openText, parseDrivers, saveLibrary } from "../lib/storage";
  import DriverEditor from "./DriverEditor.svelte";
  import Fold from "./Fold.svelte";

  let library = $state<DriverSpec[]>([]);
  let editing = $state<DriverSpec | null>(null);
  let message = $state("");

  onMount(async () => (library = await loadLibrary()));

  const same = (a: DriverSpec, b: DriverSpec) => JSON.stringify({ ...a, note: "" }) === JSON.stringify({ ...b, note: "" });
  const all = $derived([...builtinDrivers().map((d) => ({ d, user: false })), ...library.map((d) => ({ d, user: true }))]);
  const selected = $derived(all.findIndex(({ d }) => same(d, app.project.driver)));
  const qts = $derived(driverInfo(app.project.driver).derived.find((r) => r.label === "Qts")?.value);

  function choose(e: Event) {
    const i = Number((e.target as HTMLSelectElement).value);
    if (i >= 0) app.change((p) => (p.driver = $state.snapshot(all[i].d)));
  }

  async function store(d: DriverSpec) {
    library = [...library.filter((x) => x.name !== d.name), d];
    await saveLibrary($state.snapshot(library));
  }

  async function onSave(d: DriverSpec, toLibrary: boolean) {
    editing = null;
    app.change((p) => (p.driver = d));
    if (toLibrary) await store(d);
  }

  async function remove() {
    const name = app.project.driver.name;
    library = library.filter((x) => x.name !== name);
    await saveLibrary($state.snapshot(library));
  }

  async function importFile() {
    try {
      const got = await openText("Import drivers (drivers.json)");
      if (!got) return;
      const drivers = parseDrivers(got.text);
      const names = new Set(drivers.map((d) => d.name));
      library = [...library.filter((x) => !names.has(x.name)), ...drivers];
      await saveLibrary($state.snapshot(library));
      message = `Imported ${drivers.length} driver${drivers.length === 1 ? "" : "s"}`;
    } catch (e) {
      message = `Import failed: ${e instanceof Error ? e.message : e}`;
    }
  }
</script>

<Fold id="cabinet.driver" title="Driver">
  <select value={selected} onchange={choose} aria-label="Driver" title={app.project.driver.note}>
    {#if selected < 0}<option value={-1}>{app.project.driver.name} (this project)</option>{/if}
    <optgroup label="Built-in">
      {#each all as { d, user }, i (i)}{#if !user}<option value={i}>{d.name}</option>{/if}{/each}
    </optgroup>
    {#if library.length}
      <optgroup label="My drivers">
        {#each all as { d, user }, i (i)}{#if user}<option value={i}>{d.name}</option>{/if}{/each}
      </optgroup>
    {/if}
  </select>
  <p class="summary">
    Fs {app.project.driver.Fs} Hz · Qts {qts} · Vas {app.project.driver.Vas} L ·
    Xmax {app.project.driver.Xmax} mm · {app.project.driver.cutout} mm cutout
  </p>
  <div class="buttons">
    <button onclick={() => (editing = $state.snapshot(app.project.driver))} title="Edit this driver's values">Edit…</button>
    <button onclick={() => (editing = { ...$state.snapshot(app.project.driver), name: "", note: "" })} title="A new driver, starting from this one">New…</button>
    <button onclick={importFile} title="Add drivers from a drivers.json file, such as the prototypes' prototypes/drivers.json">Import…</button>
    {#if selected >= 0 && all[selected].user}<button onclick={remove} title="Remove from my drivers">Remove</button>{/if}
  </div>
  {#if message}<p class="muted">{message}</p>{/if}
</Fold>

{#if editing}
  <DriverEditor driver={editing} onsave={onSave} oncancel={() => (editing = null)} />
{/if}

<style>
  select { width: 100%; }
  .summary { margin: 6px 0; color: var(--ink-2); font-size: 12px; line-height: 1.4; }
  .buttons { display: flex; gap: 6px; flex-wrap: wrap; }
  p.muted { margin: 6px 0 0; font-size: 12px; }
</style>
