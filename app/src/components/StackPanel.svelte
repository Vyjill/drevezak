<script lang="ts">
  // The stack's designs, the selected cabinet and the mics. A design is the current cabinet
  // (live: it follows the Cabinet tab) or a copy of one: of the current design, a preset of a
  // built-in or user type (with the current driver, drive and losses), a snapshot, a private
  // design or a project file. "Place" puts a cabinet of it on the ground, right of the others.
  import privateDesigns from "virtual:private-designs";

  import { library, userTypes } from "../lib/enclosures.svelte";
  import { parseProject, solverInput, type SolverInput } from "../lib/project";
  import { enclosureTypes, roomAcoustics, schemaOf, sourceSchema, type RoomBox, type Schema, type StackCabinet } from "../lib/solver";
  import {
    FILTERS,
    FILTER_START,
    ROOM_SIDES,
    inRoom,
    turnRoom,
    box,
    collide,
    filterName,
    freeSlot,
    gaps,
    micName,
    micro,
    newMic,
    nextOnGround,
    rotate,
    type Mic,
    type StackItem,
  } from "../lib/stack";
  import { app } from "../lib/state.svelte";
  import { baseName, openText } from "../lib/storage";

  let { shapes, selected = $bindable() }: { shapes: StackCabinet[]; selected: number | null } = $props();
  let error = $state("");

  const stack = $derived(app.project.stack);
  const sizeOf = (c: StackItem) => shapes[c.design]?.size ?? [0, 0, 0];
  const boxes = $derived(stack.cabinets.map((c) => box(c, sizeOf(c))));
  const index = $derived(stack.cabinets.findIndex((c) => c.id === selected));
  const sel = $derived(index >= 0 ? stack.cabinets[index] : null);
  const others = $derived(boxes.filter((_, i) => i !== index));
  const around = $derived(sel ? gaps(boxes[index], others) : null);
  const overlaps = $derived(sel !== null && others.some((o) => collide(boxes[index], o)));

  /** Returns a short name for solver input `p`: its enclosure type and driver. */
  const describe = (p: SolverInput) => `${schemaOf(p.enclosure, p.source ? { [p.enclosure]: p.source } : {}).name.split(" (")[0]}, ${p.driver.name}`;
  const current = $derived(describe(solverInput(app.project)));
  const counts = $derived(stack.designs.map((_, d) => stack.cabinets.filter((c) => c.design === d).length));
  const muted = $derived(stack.cabinets.filter((c) => c.muted).length);

  type Wall = "left" | "right" | "front" | "back" | "height";
  const WALLS: [Wall, string, string][] = [
    ["left", "Left wall", "Across, along the room's own axis: the stack's X when the room is not turned"],
    ["right", "Right wall", "Across, along the room's own axis: the stack's X when the room is not turned"],
    ["front", "Front wall", "The wall behind the stack: negative, from its front line (Z = 0) along the room's own axis"],
    ["back", "Back wall", "The far wall, in front of the stack, from its front line along the room's own axis"],
    ["height", "Height", "Floor to ceiling"],
  ];
  const wallAt = (r: RoomBox, w: Wall): number => ({ left: r.x[0], right: r.x[1], front: r.z[0], back: r.z[1], height: r.height })[w];
  type Surface = keyof RoomBox["absorption"];
  const SURFACES: [Surface, string][] = [
    ["floor", "Floor"],
    ["ceiling", "Ceiling"],
    ["front", "Front wall"],
    ["back", "Back wall"],
    ["left", "Left wall"],
    ["right", "Right wall"],
  ];

  /** Moves wall `w` of the room to the typed value (m), unless a side would leave ROOM_SIDES. The map's plane stays under the ceiling. */
  function setWall(w: Wall, e: Event) {
    const input = e.target as HTMLInputElement;
    const v = Number(input.value);
    const r = $state.snapshot(stack.field.room);
    const next: RoomBox = { ...r, x: [...r.x], z: [...r.z] };
    if (w === "left") next.x[0] = v;
    else if (w === "right") next.x[1] = v;
    else if (w === "front") next.z[0] = v;
    else if (w === "back") next.z[1] = v;
    else next.height = v;
    const sides = [next.x[1] - next.x[0], next.z[1] - next.z[0], next.height];
    if (!Number.isFinite(v) || sides.some((s) => s < ROOM_SIDES[0] || s > ROOM_SIDES[1])) {
      input.value = String(wallAt(r, w));
      return;
    }
    app.change((q) => {
      q.stack.field.room = next;
      q.stack.field.height = Math.min(q.stack.field.height, next.height);
    });
  }

  /** Sets the absorption of `surface` to the typed coefficient, unless outside 0 to 1. */
  function setAbsorption(surface: Surface, e: Event) {
    const input = e.target as HTMLInputElement;
    const v = Number(input.value);
    if (!(v >= 0 && v <= 1)) {
      input.value = String(stack.field.room.absorption[surface]);
      return;
    }
    app.change((q) => {
      q.stack.field.room.absorption[surface] = v;
    });
  }

  /** Moves the side walls so that the stack is halfway between them, to the centimetre. */
  function centreRoom() {
    const [x0, x1] = stack.field.room.x;
    const left = Math.round((inRoom(stack.field.room, centre, 0)[0] - (x1 - x0) / 2) * 100) / 100;
    app.change((q) => {
      q.stack.field.room.x = [micro(left), micro(left + x1 - x0)];
    });
  }

  /** Turns the room to the typed angle (°) about the stack's centre, which keeps its place in the room. */
  function setRotation(e: Event) {
    const input = e.target as HTMLInputElement;
    const v = Number(input.value);
    if (!Number.isFinite(v)) {
      input.value = String(stack.field.room.rotation ?? 0);
      return;
    }
    const turned = turnRoom($state.snapshot(stack.field.room), v, centre, 0);
    app.change((q) => {
      q.stack.field.room = turned;
    });
  }

  const acoustics = $derived.by(() => {
    if (stack.field.ground !== "room") return null;
    try {
      return roomAcoustics($state.snapshot(stack.field.room));
    } catch {
      return null;
    }
  });
  const soft = $derived(Object.values(stack.field.room.absorption).some((a) => a > 0.3));

  /** Returns the menu entries of the presets of `schema`, valued `kind:id:preset index`. */
  const presets = (kind: string, schema: Schema) =>
    schema.presets.map((p, k) => {
      const type = schema.name.split(" (")[0];
      return { value: `${kind}:${schema.id}:${k}`, id: schema.id, values: p.values, label: p.name === "Default" ? type : `${type}: ${p.name}` };
    });
  const builtins = enclosureTypes().flatMap((t) => presets("builtin", t));
  /** The user's types, with their sources (the project's copy first); those with errors left out. */
  const mine = $derived(
    userTypes(app.project).flatMap(({ id }) => {
      const source = app.project.sources[id] ?? library.source(id);
      const schema = source === undefined ? null : sourceSchema(source);
      return schema && source ? presets("user", { ...schema, id }).map((e) => ({ ...e, source })) : [];
    }),
  );

  /** Returns a copy of the current design as type `id` with values `values`, from `source` for a user type. */
  const asType = (id: string, values: SolverInput["values"], source?: string): SolverInput => ({
    ...solverInput($state.snapshot(app.project)),
    enclosure: id,
    source,
    values: $state.snapshot(values),
  });

  function addDesign(name: string, input: SolverInput) {
    app.change((q) => q.stack.designs.push({ name, slot: freeSlot(q.stack.designs), input: $state.snapshot(input) }));
  }

  async function chooseSource(e: Event) {
    const select = e.target as HTMLSelectElement;
    const v = select.value;
    select.value = "";
    error = "";
    try {
      if (v === "current") addDesign(current, solverInput($state.snapshot(app.project)));
      else if (v.startsWith("builtin:") || v.startsWith("user:")) {
        const m = mine.find((x) => x.value === v);
        const e = (m ?? builtins.find((x) => x.value === v))!;
        addDesign(e.label, asType(e.id, e.values, m?.source));
      } else if (v.startsWith("snap:")) {
        const s = app.project.snapshots[Number(v.slice(5))];
        addDesign(s.name, s.project);
      } else if (v.startsWith("private:")) {
        const d = privateDesigns[Number(v.slice(8))];
        addDesign(d.name, solverInput(parseProject(d.text)));
      } else if (v === "file") {
        const got = await openText("Add a design from a project");
        if (got) addDesign(baseName(got.file).replace(/\.drevezak\.json$|\.json$/, ""), solverInput(parseProject(got.text)));
      }
    } catch (err) {
      error = `Cannot add the design: ${err instanceof Error ? err.message : err}`;
    }
  }

  /** Removes design `d` and its cabinets; later designs move down one index. */
  function removeDesign(d: number) {
    app.change((q) => {
      q.stack.designs.splice(d, 1);
      q.stack.cabinets = q.stack.cabinets.filter((c) => c.design !== d).map((c) => (c.design > d ? { ...c, design: c.design - 1 } : c));
    });
  }

  const nextId = () => Math.max(0, ...stack.cabinets.map((c) => c.id)) + 1;

  /** Adds a cabinet of design `d`, or a copy of `like`, at (`x`, `y`), and selects it. */
  function add(d: number, x: number, y: number, like?: StackItem) {
    const id = nextId();
    app.change((q) => q.stack.cabinets.push({ setback: 0, reversed: false, rotation: 0, ...like, design: d, id, x: micro(x), y: micro(y) }));
    selected = id;
  }

  function set(field: "x" | "y" | "setback", e: Event) {
    const v = Number((e.target as HTMLInputElement).value) / 1000;
    if (!Number.isFinite(v)) return;
    app.change((q) => (q.stack.cabinets[index][field] = micro(field === "y" ? Math.max(0, v) : v)));
  }

  type Side = "highpass" | "lowpass";
  const SIDES: [Side, string][] = [
    ["highpass", "High-pass"],
    ["lowpass", "Low-pass"],
  ];

  /** Sets the selected cabinet's filter `side` to the slope named `name` (LR24…), or off for "". Its corner stays. */
  function setFilter(side: Side, name: string) {
    const slope = FILTERS.find((f) => filterName(f) === name);
    const frequency = sel?.[side]?.frequency ?? FILTER_START[side];
    app.change((q) => {
      q.stack.cabinets[index][side] = slope ? { ...slope, frequency } : null;
    });
  }

  /** Sets the corner of the selected cabinet's filter `side` to the typed value (Hz). */
  function setCorner(side: Side, e: Event) {
    const v = Number((e.target as HTMLInputElement).value);
    if (!(v > 0 && v <= 20000)) return;
    app.change((q) => {
      const f = q.stack.cabinets[index][side];
      if (f) f.frequency = v;
    });
  }

  /** Gives every cabinet of the selected one's design its filters. */
  function sameFilters() {
    const { design, highpass, lowpass } = $state.snapshot(sel!);
    app.change((q) => {
      for (const c of q.stack.cabinets.filter((c) => c.design === design)) {
        c.highpass = highpass ? { ...highpass } : null;
        c.lowpass = lowpass ? { ...lowpass } : null;
      }
    });
  }

  /** Turns the selected cabinet to `rotation` quarter turns. */
  function turn(rotation: number) {
    const c = rotate($state.snapshot(stack.cabinets[index]), sizeOf(stack.cabinets[index]), rotation);
    app.change((q) => {
      q.stack.cabinets[index] = c;
    });
  }

  /** Sets the gap on side `side` of the selected cabinet to the typed value, moving it. */
  function setGap(side: "left" | "right" | "below", e: Event) {
    const v = Number((e.target as HTMLInputElement).value) / 1000;
    if (!Number.isFinite(v) || !around || v < 0) return;
    const d = v - (around[side] ?? 0);
    app.change((q) => {
      const c = q.stack.cabinets[index];
      if (side === "left") c.x = micro(c.x + d);
      else if (side === "right") c.x = micro(c.x - d);
      else c.y = micro(Math.max(0, c.y + d));
    });
  }

  const centre = $derived(boxes.length ? (Math.min(...boxes.map((b) => b.x0)) + Math.max(...boxes.map((b) => b.x1))) / 2 : 0);

  /** Sets coordinate `k` of mic `i` to the typed value, in metres; a height stays at or above 0. */
  function setMic(i: number, k: "x" | "z" | "height", e: Event) {
    const v = Number((e.target as HTMLInputElement).value);
    if (Number.isFinite(v)) app.change((q) => (q.stack.mics[i][k] = micro(k === "height" ? Math.max(0, v) : v)));
  }
  const MIC_FIELDS: [keyof Mic & ("x" | "z" | "height"), string][] = [
    ["x", "across"],
    ["z", "in front"],
    ["height", "height"],
  ];

  const shownMm = (v: number | null) => (v === null ? "" : String(Math.round(v * 1000)));
</script>

<section class="panel">
  <h2>Designs</h2>
  <ul class="designs">
    {#each stack.designs as d, i (d.slot)}
      {@const shape = shapes[i]}
      <li>
        <span class="swatch" style:background="var(--series-{d.slot})"></span>
        <div class="name">
          <input type="text" value={d.name} onchange={(e) => app.change((q) => (q.stack.designs[i].name = (e.target as HTMLInputElement).value))} aria-label="Design name" />
          <span class="muted small">
            {d.input ? describe(d.input) : `Live: ${current}`}{counts[i] ? ` · ${counts[i]} placed` : ""}
          </span>
          {#if shape?.error}<span class="problem small">Does not build: {shape.error}</span>{/if}
          {#if shape && shape.openings.some((o) => !o.placed)}
            <span class="problem small" title="Give its open ends an `at` in the enclosure source">Some openings have no position: put at the front's centre</span>
          {/if}
        </div>
        <button class="primary" onclick={() => add(i, nextOnGround(boxes), 0)} disabled={!!shape?.error} title="Put a cabinet of this design on the ground, right of the others">Place</button>
        <button onclick={() => removeDesign(i)} disabled={stack.designs.length === 1} title="Remove the design and its cabinets" aria-label="Remove {d.name}">✕</button>
      </li>
    {/each}
  </ul>
  <select onchange={chooseSource} value="" aria-label="Add a design" disabled={stack.designs.length >= 8}>
    <option value="" disabled>Add a design…</option>
    <option value="current">Copy of the current design</option>
    <optgroup label="Built-in types, with the current driver">
      {#each builtins as b (b.value)}<option value={b.value}>{b.label}</option>{/each}
    </optgroup>
    {#if mine.length}
      <optgroup label="Your enclosures, with the current driver">
        {#each mine as m (m.value)}<option value={m.value}>{m.label}</option>{/each}
      </optgroup>
    {/if}
    {#if app.project.snapshots.length}
      <optgroup label="Snapshots">
        {#each app.project.snapshots as s, i (s.slot)}<option value="snap:{i}">{s.name}</option>{/each}
      </optgroup>
    {/if}
    {#if privateDesigns.length}
      <optgroup label="Private designs">
        {#each privateDesigns as d, i (d.name)}<option value="private:{i}">{d.name}</option>{/each}
      </optgroup>
    {/if}
    <option value="file">From a project file…</option>
  </select>
  {#if error}<p class="problem small">{error}</p>{/if}
</section>

<section class="panel">
  <h2>Cabinet</h2>
  {#if sel && around}
    <div class="grid">
      <label for="design">Design</label>
      <select id="design" value={sel.design} onchange={(e) => app.change((q) => (q.stack.cabinets[index].design = Number((e.target as HTMLSelectElement).value)))}>
        {#each stack.designs as d, i (d.slot)}<option value={i}>{d.name}</option>{/each}
      </select>
      <label for="facing" title="A cabinet turned round faces backwards, as the rear cabinet of a cardioid array">Facing</label>
      <select id="facing" value={sel.reversed ? "back" : "front"} onchange={(e) => app.change((q) => (q.stack.cabinets[index].reversed = (e.target as HTMLSelectElement).value === "back"))}>
        <option value="front">Forward</option>
        <option value="back">Backward</option>
      </select>
      <label for="rotation" title="Quarter turns clockwise as seen from the front (R, Shift+R). The cabinet keeps its centre and stays on what it stands on.">Rotation</label>
      <select id="rotation" value={sel.rotation ?? 0} onchange={(e) => turn(Number((e.target as HTMLSelectElement).value))}>
        <option value={0}>Upright</option>
        <option value={1}>90°: on its right side</option>
        <option value={2}>180°: upside down</option>
        <option value={3}>270°: on its left side</option>
      </select>
      <label for="muted" title="A muted cabinet stays in place but is not heard (M)">Muted</label>
      <input id="muted" type="checkbox" class="check" checked={sel.muted ?? false} onchange={(e) => app.change((q) => (q.stack.cabinets[index].muted = (e.target as HTMLInputElement).checked))} />
      <label for="x" title="Left edge, seen from the front">Left edge (mm)</label>
      <input id="x" type="number" step="1" value={shownMm(sel.x)} onchange={(e) => set("x", e)} />
      <label for="y" title="Bottom, above the ground">Bottom (mm)</label>
      <input id="y" type="number" step="1" min="0" value={shownMm(sel.y)} onchange={(e) => set("y", e)} />
      <label for="setback" title="How far its frontmost face sits behind the stack's front line (Z = 0); for a cabinet turned round, its back panel">Setback (mm)</label>
      <input id="setback" type="number" step="1" value={shownMm(sel.setback)} onchange={(e) => set("setback", e)} />
    </div>
    <h3>Gaps <span class="muted small">to the neighbours; type one to move the cabinet</span></h3>
    <div class="grid">
      {#each [["left", "Left"], ["right", "Right"], ["below", "Below"]] as const as [side, label] (side)}
        <label for="gap-{side}">{label} (mm)</label>
        <input id="gap-{side}" type="number" step="1" min="0" value={shownMm(around[side])} disabled={around[side] === null} placeholder="—" onchange={(e) => setGap(side, e)} />
      {/each}
    </div>
    <h3>Filters <span class="muted small">before this cabinet's amplifier</span></h3>
    <div class="grid">
      {#each SIDES as [side, label] (side)}
        {@const f = sel[side]}
        <label for={side}>{label}</label>
        <div class="filter">
          <select id={side} value={f ? filterName(f) : ""} onchange={(e) => setFilter(side, (e.target as HTMLSelectElement).value)}>
            <option value="">Off</option>
            <optgroup label="Linkwitz–Riley">
              {#each FILTERS.filter((x) => x.kind === "linkwitz-riley") as x (x.order)}<option value={filterName(x)}>LR {6 * x.order} dB/oct</option>{/each}
            </optgroup>
            <optgroup label="Butterworth">
              {#each FILTERS.filter((x) => x.kind === "butterworth") as x (x.order)}<option value={filterName(x)}>BW {6 * x.order} dB/oct</option>{/each}
            </optgroup>
          </select>
          <input type="number" min="1" max="20000" step="1" value={f?.frequency ?? ""} disabled={!f} placeholder="—" onchange={(e) => setCorner(side, e)} aria-label="{label} frequency (Hz)" />
          <span class="muted">Hz</span>
        </div>
      {/each}
    </div>
    {#if counts[sel.design] > 1}
      <button class="wide" onclick={sameFilters} title="Copy these filters to the other cabinets of this design">Same filters on all {counts[sel.design]} {stack.designs[sel.design]?.name} cabinets</button>
    {/if}
    {#if overlaps}<p class="problem small">Overlaps another cabinet.</p>{/if}
    <div class="actions">
      <button onclick={() => add(sel.design, boxes[index].x1, sel.y, $state.snapshot(sel))} title="A copy flush against its right side">Add beside</button>
      <button onclick={() => add(sel.design, sel.x, boxes[index].y1, $state.snapshot(sel))} title="A copy on top of it">Add on top</button>
      <button onclick={() => app.change((q) => q.stack.cabinets.splice(index, 1))} title="Delete (Del)">Delete</button>
    </div>
  {:else if stack.cabinets.length}
    <p class="muted small">Click a cabinet in the front view to place it exactly. Drag to move: faces snap together and to the ground. Arrows nudge by 10 mm, Shift+arrows by 100 mm; R turns it a quarter turn, M mutes it.</p>
  {:else}
    <p class="muted small">Place cabinets of a design above. The map shows their sound field from above: each cabinet is solved alone and its openings add as point sources.</p>
  {/if}
  {#if muted}
    <div class="actions">
      <span class="muted small">{muted} of {stack.cabinets.length} cabinets muted</span>
      <button onclick={() => app.change((q) => q.stack.cabinets.forEach((c) => (c.muted = false)))}>Unmute all</button>
    </div>
  {/if}
</section>

<section class="panel">
  <h2>Mics</h2>
  {#if stack.mics.length}
    <table class="mics">
      <thead><tr><th></th><th>Across</th><th>In front</th><th>Height</th><th></th></tr></thead>
      <tbody>
        {#each stack.mics as m, i (m.slot)}
          <tr>
            <th><span class="swatch" style:background="var(--series-{m.slot})"></span>{micName(m)}</th>
            {#each MIC_FIELDS as [k, label] (k)}
              <td><input type="number" step="0.1" min={k === "height" ? 0 : undefined} value={m[k]} onchange={(e) => setMic(i, k, e)} aria-label="{micName(m)} {label} (m)" /></td>
            {/each}
            <td><button onclick={() => app.change((q) => q.stack.mics.splice(i, 1))} aria-label="Remove {micName(m)}" title="Remove {micName(m)}">✕</button></td>
          </tr>
        {/each}
      </tbody>
    </table>
    <p class="muted small">Metres, from the centre of the stack's front line. Drag a mic on the map to move it.</p>
  {:else}
    <p class="muted small">A mic shows the SPL, phase and group delay at its spot, over the whole frequency range. Double-click the map to put one there.</p>
  {/if}
  <div class="actions">
    <button onclick={() => app.change((q) => q.stack.mics.push(newMic(q.stack, centre)))} disabled={stack.mics.length >= 8} title="One more mic, 10 m from the stack: M1 on axis, each next one 30° further round">Add a mic</button>
  </div>
</section>

{#if stack.field.ground === "room"}
  {@const room = stack.field.room}
  <section class="panel">
    <h2>Room</h2>
    <div class="grid">
      {#each WALLS as [w, label, title] (w)}
        <label for="room-{w}" {title}>{label} (m)</label>
        <input id="room-{w}" type="number" step="0.1" value={wallAt(room, w)} onchange={(e) => setWall(w, e)} />
      {/each}
      <label for="room-rotation" title="Turns the room about the stack's centre, clockwise seen from above: the stack keeps its place in the room and faces another way. Drag the handle by the back wall on the map too; drag the walls to move the room.">Rotation (°)</label>
      <input id="room-rotation" type="number" step="1" value={room.rotation ?? 0} onchange={setRotation} />
    </div>
    <h3>Absorption <span class="muted small">coefficient, 0 to 1, at bass frequencies</span></h3>
    <div class="grid pairs">
      {#each SURFACES as [k, label] (k)}
        <label for="alpha-{k}">{label}</label>
        <input id="alpha-{k}" type="number" step="0.01" min="0" max="1" value={room.absorption[k]} onchange={(e) => setAbsorption(k, e)} />
      {/each}
    </div>
    {#if acoustics}
      <p class="muted small">
        {Math.round(acoustics.volume)} m³; reverberation time {Number.isFinite(acoustics.reverberation) ? `${acoustics.reverberation.toFixed(1)} s` : "infinite"} (Sabine);
        single modes dominate below about {Math.round(acoustics.schroeder)} Hz (Schroeder).
      </p>
    {/if}
    {#if soft}<p class="problem small">Above 0.3, the model's damping gets approximate: it holds for fairly hard surfaces.</p>{/if}
    <div class="actions">
      <button onclick={centreRoom} disabled={!stack.cabinets.length} title="Move the side walls so that the stack is halfway between them">Centre on the stack</button>
    </div>
  </section>
{/if}

<style>
  ul { list-style: none; margin: 0 0 8px; padding: 0; display: grid; gap: 8px; }
  li { display: flex; gap: 6px; align-items: flex-start; }
  .swatch { width: 12px; height: 12px; border-radius: 3px; flex: none; margin-top: 6px; }
  .name { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .name input { width: 100%; }
  .small { font-size: 11px; line-height: 1.35; }
  .problem { color: var(--critical); }
  select { width: 100%; }
  .grid { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 4px 8px; align-items: center; }
  .grid input { width: 100%; text-align: right; }
  .grid.pairs { grid-template-columns: auto minmax(0, 1fr) auto minmax(0, 1fr); }
  h3 { font-size: 12px; font-weight: 600; margin: 10px 0 4px; }
  .check { justify-self: start; margin: 0; }
  .filter { display: flex; gap: 4px; align-items: center; min-width: 0; }
  .filter select { flex: 1; min-width: 0; }
  .filter input { width: 64px; flex: none; }
  .wide { width: 100%; margin-top: 6px; }
  .actions { display: flex; gap: 6px; margin-top: 10px; flex-wrap: wrap; }
  p { margin: 6px 0 0; }
  .mics { width: 100%; border-collapse: collapse; font-size: 12px; }
  .mics th { font-weight: 600; text-align: left; white-space: nowrap; padding: 0 4px 2px 0; }
  .mics thead th { font-weight: 400; color: var(--ink-2); font-size: 11px; }
  .mics td { padding: 1px 2px; }
  .mics input { width: 100%; text-align: right; }
  .mics .swatch { display: inline-block; margin: 0 5px 0 0; vertical-align: -1px; }
</style>
