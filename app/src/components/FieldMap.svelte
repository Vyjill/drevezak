<script lang="ts">
  // The sound field seen from above, on the horizontal plane at the chosen height: SPL in
  // 3 dB bands at one frequency, the stack at the top firing down the page. The cabinets are
  // solved together, every opening loading every other one (each alone with the debug option
  // "Disable coupling"), and their openings add as point sources. Maps are computed on a
  // background thread: a coarse one after every change, a fine one 180 ms after the last.
  // Hovering reads the level under the pointer; clicking a footprint selects its cabinet.
  // Mics show as markers: drag one to move it, double-click the map to add one. The 3D tab
  // shows the same field on its plane under the stack (Stack3D), with the same controls.
  import { Lane } from "../lib/background";
  import { debug, record } from "../lib/debug.svelte";
  import { display, setMapView } from "../lib/display.svelte";
  import type { SolverInput } from "../lib/project";
  import type { FieldMap, FieldPlane, Placement, RoomBox, StackCabinet } from "../lib/solver";
  import { BAND_COLOURS, BAND_DB, BANDS, FIELD_LIMITS, SCALE_FREQUENCIES, allMuted, openingsOf, scaleHeights, type ShownMap, box, fromRoom, holds, inRoom, intoRoom, moveRoom, roomCorners, roomOf, surroundings, turnRoom, micName, micro, newMic, scaleTop, sourceCount, tickStep } from "../lib/stack";
  import { app } from "../lib/state.svelte";

  let {
    designs,
    placements,
    shapes,
    selected = $bindable(),
  }: { designs: SolverInput[]; placements: Placement[]; shapes: StackCabinet[]; selected: number | null } = $props();

  /** Source terms × cells computed per map: coarse while things move, fine when they stop. */
  const COARSE = 5e5;
  const FINE = 4e6;

  const stack = $derived(app.project.stack);
  const field = $derived(stack.field);

  let width = $state(600);
  let height = $state(400);

  /** The centre of the cabinets across (m), or 0 with none. */
  const centre = $derived.by(() => {
    const bs = stack.cabinets.map((c) => box(c, shapes[c.design]?.size ?? [0, 0, 0]));
    return bs.length ? (Math.min(...bs.map((b) => b.x0)) + Math.max(...bs.map((b) => b.x1))) / 2 : 0;
  });

  const room = $derived(roomOf(field));

  /**
   * The region shown, in metres. In the open: across, centred on the stack; from a quarter of
   * the range behind it to the range in front. In a room: the room, with a margin.
   */
  const extent = $derived.by(() => {
    if (room) {
      const cs = roomCorners(room);
      const [xs, zs] = [cs.map((c) => c[0]), cs.map((c) => c[1])];
      const pad = 0.03 * Math.max(Math.max(...xs) - Math.min(...xs), Math.max(...zs) - Math.min(...zs));
      let [x0, x1, z0, z1] = [Math.min(...xs) - pad, Math.max(...xs) + pad, Math.min(...zs) - pad, Math.max(...zs) + pad];
      const aspect = width / Math.max(height, 1);
      const extra = (z1 - z0) * aspect - (x1 - x0);
      if (extra > 0) [x0, x1] = [x0 - extra / 2, x1 + extra / 2];
      else [z0, z1] = [z0 + extra / aspect / 2, z1 - extra / aspect / 2];
      return { x: [x0, x1] as [number, number], z: [z0, z1] as [number, number] };
    }
    const z: [number, number] = [-0.25 * field.range, field.range];
    const span = ((z[1] - z[0]) * width) / Math.max(height, 1);
    return { x: [centre - span / 2, centre + span / 2] as [number, number], z };
  });

  /**
   * Returns the plane to compute for `budget` source terms × cells: the region shown, or in a
   * room the room itself, in its own frame.
   */
  function plane(budget: number): FieldPlane {
    const [x, z] = room ? [room.x, room.z] : [extent.x, extent.z];
    const f = $state.snapshot(field);
    return { frequency: f.frequency, height: f.height, ground: surroundings(f), x: [...x], z: [...z], ...grid(x, z, budget, (width * height) / 4), coupled: !debug.noCoupling };
  }

  /**
   * Returns the cell counts of a grid over `x` × `z` (m) for `budget` source terms × cells, at
   * least 1500 cells and at most `most`.
   */
  function grid(x: readonly number[], z: readonly number[], budget: number, most: number): { nx: number; nz: number } {
    // a room's cost per cell is about its x modes, some 4 per metre across
    const terms = room ? 4 * (room.x[1] - room.x[0]) : Math.max(1, sourceCount(placements, shapes)) * (field.ground === "rigid" ? 2 : 1);
    const [xw, zw] = [x[1] - x[0], z[1] - z[0]];
    const cell = Math.sqrt((xw * zw) / Math.min(Math.max(budget / terms, 1500), most));
    return { nx: Math.max(2, Math.round(xw / cell)), nz: Math.max(2, Math.round(zw / cell)) };
  }

  const lane = new Lane("stackField");
  $effect(() => () => lane.stop());
  let shown = $state.raw<ShownMap | null>(null);
  let error = $state("");

  /** Asks for the map on `p`; shows it when it comes, unless a newer one replaced it. `name`: its timing's. */
  async function ask(p: FieldPlane, name: string) {
    const [view, inside] = [$state.snapshot(extent), $state.snapshot(room)];
    const got = await lane.run($state.snapshot(designs), $state.snapshot(placements), p);
    if (!got) return;
    if ("error" in got) error = got.error;
    else {
      record(name, got.ms);
      [shown, error] = [{ plane: p, map: got.ok, view, room: inside }, ""];
    }
  }

  $effect(() => {
    if (!placements.length) {
      shown = null;
      return;
    }
    ask(plane(COARSE), "Map, coarse");
    const t = setTimeout(() => ask(plane(FINE), "Map, fine"), 180);
    return () => clearTimeout(t);
  });
  /**
   * The top of the colour scale (dB): the loudest the stack gets farther than 1 m from every
   * opening, over the map's frequencies (SCALE_FREQUENCIES), on the ground and at the openings'
   * heights. Taken again 300 ms after the stack, its ground or the coupling changes, and not
   * when the frequency or the height does: a colour is then the same level at every frequency
   * and height. Outdoors on a grid 2.5 m around the openings, by 15 cm; in a room, over the
   * room. Null until it comes: each map's own top stands in. Levels above it take its colour.
   */
  const scaleLane = new Lane("stackScale");
  $effect(() => () => scaleLane.stop());
  let scale = $state<number | null>(null);
  $effect(() => {
    const [ds, placed, r] = [$state.snapshot(designs), $state.snapshot(placements), $state.snapshot(room)];
    const ground = field.ground;
    const coupled = !debug.noCoupling;
    if (!placed.length || allMuted(placed)) return;
    const at = openingsOf(placed, shapes);
    if (!at.length) return;
    let [x, z]: [number, number][] = r ? [r.x, r.z] : [[Math.min(...at.map((p) => p[0])), Math.max(...at.map((p) => p[0]))], [Math.min(...at.map((p) => p[2])), Math.max(...at.map((p) => p[2]))]];
    if (!r) [x, z] = [x, z].map(([a, b]): [number, number] => [a - 2.5, b + 2.5]);
    const cells = r ? grid(x, z, 1e5, 1e4) : { nx: Math.ceil((x[1] - x[0]) / 0.15), nz: Math.ceil((z[1] - z[0]) / 0.15) };
    const p: FieldPlane = { frequency: SCALE_FREQUENCIES[0], height: 0, ground: r ?? (ground as "rigid" | "none"), x, z, ...cells, coupled };
    const heights = Float64Array.from(scaleHeights(at, ground));
    const t = setTimeout(async () => {
      const got = await scaleLane.run(ds, placed, p, Float64Array.from(SCALE_FREQUENCIES), heights);
      if (!got || "error" in got) return;
      record("Map scale", got.ms);
      scale = Number.isFinite(got.ok) ? got.ok : null;
    }, 300);
    return () => clearTimeout(t);
  });

  /** Whether the map shown has no sources: every cabinet muted. */
  const silent = $derived(shown !== null && !shown.map.sources.length);
  const top = $derived(shown && !silent ? scaleTop(scale ?? shown.map.top) : 0);

  const colours = BAND_COLOURS;

  /** Returns the level (dB) at (`x`, `z`) m of the stack frame, interpolated between the cells of `s`; NaN outside its room. */
  function level(s: ShownMap, x: number, z: number): number {
    if (s.room) {
      [x, z] = inRoom(s.room, x, z);
      if (x < s.room.x[0] || x > s.room.x[1] || z < s.room.z[0] || z > s.room.z[1]) return NaN;
    }
    const { nx, nz } = s.plane;
    const gx = Math.min(Math.max(((x - s.plane.x[0]) / (s.plane.x[1] - s.plane.x[0])) * nx - 0.5, 0), nx - 1);
    const gz = Math.min(Math.max(((z - s.plane.z[0]) / (s.plane.z[1] - s.plane.z[0])) * nz - 0.5, 0), nz - 1);
    const [i, j] = [Math.min(Math.floor(gx), nx - 2), Math.min(Math.floor(gz), nz - 2)];
    const [u, v] = [gx - i, gz - j];
    const at = (a: number, b: number) => s.map.spl[b * nx + a];
    return (1 - v) * ((1 - u) * at(i, j) + u * at(i + 1, j)) + v * ((1 - u) * at(i, j + 1) + u * at(i + 1, j + 1));
  }

  /** What the area shows: the map from above, or the stack in 3D with the map's plane. */
  const mode = $derived(display.mapView);

  let canvas = $state<HTMLCanvasElement>();
  $effect(() => {
    if (!canvas) return;
    const ctx = canvas.getContext("2d")!;
    const [w, h] = [Math.max(1, Math.round(width)), Math.max(1, Math.round(height))];
    canvas.width = w;
    canvas.height = h;
    if (shown && !silent) ctx.putImageData(paint(shown, w, h, top, colours), 0, 0);
    else ctx.clearRect(0, 0, w, h);
  });

  /**
   * Returns map `s` painted over `w` × `h` pixels: each pixel's level interpolated between the
   * cells, then coloured by its band below `top` (dB) in `colours`, loudest first.
   */
  function paint(s: ShownMap, w: number, h: number, top: number, colours: string[]): ImageData {
    const { nx, nz } = s.plane;
    const spl = s.map.spl;
    // RGBA as one little-endian word per pixel
    const rgba = colours.map((c) => (255 << 24) | (parseInt(c.slice(5, 7), 16) << 16) | (parseInt(c.slice(3, 5), 16) << 8) | parseInt(c.slice(1, 3), 16));
    if (s.room) return paintTurned(s, s.room, w, h, top, rgba);
    // where each pixel column and row falls between cell centres: the cell before, and how far on
    const along = (n: number, pixels: number) => {
      const at = new Int32Array(pixels);
      const frac = new Float32Array(pixels);
      for (let p = 0; p < pixels; p++) {
        const g = Math.min(Math.max(((p + 0.5) / pixels) * n - 0.5, 0), n - 1);
        at[p] = Math.min(Math.floor(g), n - 2);
        frac[p] = g - at[p];
      }
      return [at, frac] as const;
    };
    const [ci, cu] = along(nx, w);
    const [rj, rv] = along(nz, h);
    const img = new ImageData(w, h);
    const out = new Uint32Array(img.data.buffer);
    for (let py = 0; py < h; py++) {
      const [a, b, v] = [rj[py] * nx, (rj[py] + 1) * nx, rv[py]];
      for (let px = 0; px < w; px++) {
        const [i, u] = [ci[px], cu[px]];
        const db = (1 - v) * ((1 - u) * spl[a + i] + u * spl[a + i + 1]) + v * ((1 - u) * spl[b + i] + u * spl[b + i + 1]);
        // NaN outside a room: left clear
        out[py * w + px] = db === db ? rgba[Math.min(Math.max(Math.floor((top - db) / BAND_DB), 0), BANDS)] : 0;
      }
    }
    return img;
  }

  /**
   * Returns map `s` painted as [`paint`] does, its grid being in `room`'s frame: each pixel
   * turned into it, clear outside the room. `rgba`: the band colours as pixels.
   */
  function paintTurned(s: ShownMap, room: RoomBox, w: number, h: number, top: number, rgba: number[]): ImageData {
    const { nx, nz, x, z } = s.plane;
    const spl = s.map.spl;
    const [c, sn] = [Math.cos((room.rotation ?? 0) * (Math.PI / 180)), Math.sin((room.rotation ?? 0) * (Math.PI / 180))];
    // grid coordinates per metre of the room's frame, and where the view's corner falls
    const [gu, gw] = [nx / (x[1] - x[0]), nz / (z[1] - z[0])];
    const [dx, dz] = [(s.view.x[1] - s.view.x[0]) / w, (s.view.z[1] - s.view.z[0]) / h];
    const img = new ImageData(w, h);
    const out = new Uint32Array(img.data.buffer);
    for (let py = 0; py < h; py++) {
      const Z = s.view.z[0] + (py + 0.5) * dz;
      for (let px = 0; px < w; px++) {
        const X = s.view.x[0] + (px + 0.5) * dx;
        const g = (c * X + sn * Z - x[0]) * gu - 0.5;
        const k = (c * Z - sn * X - z[0]) * gw - 0.5;
        if (g < -0.5 || g > nx - 0.5 || k < -0.5 || k > nz - 0.5) continue;
        const gx = Math.min(Math.max(g, 0), nx - 1);
        const gz = Math.min(Math.max(k, 0), nz - 1);
        const [i, j] = [Math.min(Math.floor(gx), nx - 2), Math.min(Math.floor(gz), nz - 2)];
        const [u, v] = [gx - i, gz - j];
        const [a, b] = [j * nx + i, (j + 1) * nx + i];
        const db = (1 - v) * ((1 - u) * spl[a] + u * spl[a + 1]) + v * ((1 - u) * spl[b] + u * spl[b + 1]);
        out[py * w + px] = db === db ? rgba[Math.min(Math.max(Math.floor((top - db) / BAND_DB), 0), BANDS)] : 0;
      }
    }
    return img;
  }

  const xstep = $derived(tickStep(extent.x[1] - extent.x[0], Math.max(2, width / 100)));
  const zstep = $derived(tickStep(extent.z[1] - extent.z[0], Math.max(2, height / 70)));
  const ticks = (lo: number, hi: number, step: number) => {
    const out = [];
    for (let t = Math.ceil(lo / step) * step; t <= hi; t += step) out.push(Number(t.toFixed(6)));
    return out;
  };
  /** Returns the ticks every `step` within `range`, but for those too near its ends to label. */
  const inner = ([lo, hi]: [number, number], step: number) => ticks(lo + 0.03 * (hi - lo), hi - 0.03 * (hi - lo), step);
  const mPerPx = $derived((extent.x[1] - extent.x[0]) / Math.max(width, 1));

  let area: HTMLDivElement;
  let hover = $state<{ x: number; z: number; px: number; py: number } | null>(null);

  /** Returns where pointer event `e` is: pixels in the map, and metres across and forward. */
  function at(e: MouseEvent) {
    const r = area.getBoundingClientRect();
    const [px, py] = [e.clientX - r.left, e.clientY - r.top];
    return { px, py, x: extent.x[0] + (px / r.width) * (extent.x[1] - extent.x[0]), z: extent.z[0] + (py / r.height) * (extent.z[1] - extent.z[0]) };
  }

  /** Adds a mic where the map was double-clicked, unless on a cabinet. */
  function addMic(e: MouseEvent) {
    if (stack.mics.length >= 8 || (e.target as Element).classList.contains("hit")) return;
    const [x, z] = intoRoom(room, at(e).x, at(e).z);
    app.change((q) => q.stack.mics.push({ ...newMic(q.stack, centre), x: micro(Math.round(x * 10) / 10), z: micro(Math.round(z * 10) / 10) }));
  }

  /** Drags the room from `down` by its walls, as one undo step. */
  function dragRoom(down: PointerEvent) {
    const el = down.currentTarget as Element;
    el.setPointerCapture(down.pointerId);
    const [from, start] = [at(down), $state.snapshot(field.room)];
    app.begin();
    const move = (e: PointerEvent) => {
      const { x, z } = at(e);
      app.project.stack.field.room = moveRoom(start, x - from.x, z - from.z);
    };
    el.addEventListener("pointermove", move as EventListener);
    el.addEventListener("lostpointercapture", () => (el.removeEventListener("pointermove", move as EventListener), app.end()), { once: true });
  }

  /** Turns the room about the stack's centre from `down`, as one undo step: by the degree, or 15° with Shift. */
  function spinRoom(down: PointerEvent) {
    const el = down.currentTarget as Element;
    el.setPointerCapture(down.pointerId);
    const start = $state.snapshot(field.room);
    const angle = (e: MouseEvent) => (Math.atan2(at(e).z, at(e).x - centre) * 180) / Math.PI;
    const a0 = angle(down);
    app.begin();
    const move = (e: PointerEvent) => {
      const step = e.shiftKey ? 15 : 1;
      const to = Math.round(((start.rotation ?? 0) + angle(e) - a0) / step) * step;
      app.project.stack.field.room = turnRoom(start, to, centre, 0);
    };
    el.addEventListener("pointermove", move as EventListener);
    el.addEventListener("lostpointercapture", () => (el.removeEventListener("pointermove", move as EventListener), app.end()), { once: true });
  }

  /** Where the room's turning handle is: beyond the middle of its back wall. */
  const handle = $derived.by(() => {
    if (!room) return null;
    const [mx, mz] = fromRoom(room, (room.x[0] + room.x[1]) / 2, room.z[1]);
    const [ox, oz] = fromRoom(room, 0, 14 * mPerPx);
    return [mx + ox, mz + oz];
  });

  /** Drags mic `i` from `down`, as one undo step; positions round to 0.1 m. */
  function dragMic(down: PointerEvent, i: number) {
    const el = down.currentTarget as HTMLElement;
    el.setPointerCapture(down.pointerId);
    app.begin();
    const move = (e: PointerEvent) => {
      const [x, z] = intoRoom(room, at(e).x, at(e).z);
      const m = app.project.stack.mics[i];
      [m.x, m.z] = [micro(Math.round(x * 10) / 10), micro(Math.round(z * 10) / 10)];
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("lostpointercapture", () => (el.removeEventListener("pointermove", move), app.end()), { once: true });
  }

  // frequency on a 1/12-octave slider from 10 Hz
  const [F0, F1] = FIELD_LIMITS.frequency;
  const STEPS = Math.round(12 * Math.log2(F1 / F0));
  const toStep = (f: number) => Math.round(12 * Math.log2(f / F0));
  const fromStep = (s: number) => Number((F0 * 2 ** (s / 12)).toPrecision(3));
  const hz = (f: number) => (f < 100 ? f.toFixed(1) : f.toFixed(0));

  function setField<K extends keyof typeof field>(k: K, v: (typeof field)[K], gesture = false) {
    if (gesture) {
      app.begin();
      app.project.stack.field[k] = v;
    } else app.change((q) => (q.stack.field[k] = v));
  }
  const clamp = (v: number, [lo, hi]: readonly [number, number]) => Math.min(hi, Math.max(lo, v));
  /** The highest plane: the ceiling in a room. */
  const topHeight = $derived(room ? Math.min(room.height, FIELD_LIMITS.height[1]) : FIELD_LIMITS.height[1]);
  function typed(k: "frequency" | "height" | "range", e: Event) {
    const v = Number((e.target as HTMLInputElement).value);
    if (Number.isFinite(v)) setField(k, clamp(v, k === "height" ? [0, topHeight] : FIELD_LIMITS[k]));
    (e.target as HTMLInputElement).value = String(field[k]);
  }
</script>

<figure>
  <div class="controls">
    <label class="frequency" title="The frequency the map shows. The buttons step by a third of an octave.">
      <span>Frequency</span>
      <button onclick={() => setField("frequency", fromStep(Math.max(0, toStep(field.frequency) - 4)))} aria-label="A third of an octave lower">◀</button>
      <input type="range" min="0" max={STEPS} step="1" value={toStep(field.frequency)} oninput={(e) => setField("frequency", fromStep(Number((e.target as HTMLInputElement).value)), true)} onchange={() => app.end()} aria-label="Frequency" />
      <button onclick={() => setField("frequency", fromStep(Math.min(STEPS, toStep(field.frequency) + 4)))} aria-label="A third of an octave higher">▶</button>
      <input type="number" min={F0} max={F1} step="0.1" value={hz(field.frequency)} onchange={(e) => typed("frequency", e)} aria-label="Frequency (Hz)" />
      <span class="muted">Hz</span>
    </label>
    <label title="Height of the map's plane above the ground; drag its line in the front view too">
      <span>Height</span>
      <input type="range" min={FIELD_LIMITS.height[0]} max={topHeight} step="0.05" value={field.height} oninput={(e) => setField("height", Number((e.target as HTMLInputElement).value), true)} onchange={() => app.end()} aria-label="Plane height" />
      <input type="number" min="0" max={topHeight} step="0.05" value={field.height} onchange={(e) => typed("height", e)} aria-label="Plane height (m)" />
      <span class="muted">m</span>
    </label>
    {#if !room}
      <label title="How far in front of the stack the map reaches; it shows a quarter of that behind">
        <span>Range</span>
        <input type="number" min={FIELD_LIMITS.range[0]} max={FIELD_LIMITS.range[1]} step="5" value={field.range} onchange={(e) => typed("range", e)} aria-label="Map range (m)" />
        <span class="muted">m</span>
      </label>
    {/if}
    <label title="Rigid ground: each source gets its mirror image under the ground, as outdoors on hard ground. Free field: nothing reflects. Room: a closed box, set in the left panel.">
      <select value={field.ground} onchange={(e) => setField("ground", (e.target as HTMLSelectElement).value as typeof field.ground)} aria-label="Ground">
        <option value="rigid">Rigid ground</option>
        <option value="none">Free field</option>
        <option value="room">Room (a box)</option>
      </select>
    </label>
    <div class="views" role="tablist">
      <button role="tab" aria-selected={mode === "map"} class:on={mode === "map"} onclick={() => setMapView("map")} title="The field seen from above: drag the mics and the room">Map</button>
      <button role="tab" aria-selected={mode === "3d"} class:on={mode === "3d"} onclick={() => (setMapView("3d"), (hover = null))} title="The stack, the mics and the room in 3D, the map's plane coloured by the field">3D</button>
    </div>
  </div>

  <div class="area" bind:this={area} bind:clientWidth={width} bind:clientHeight={height}>
    {#if mode === "3d"}
      {#await import("./Stack3D.svelte")}
        <span class="muted">Loading 3D…</span>
      {:then { default: Stack3D } }
        <Stack3D {shapes} {shown} top={silent ? NaN : top} bind:selected />
      {:catch error}
        <span class="error">Could not load 3D. {String(error)}</span>
      {/await}
    {:else}
      <canvas bind:this={canvas}></canvas>
      <svg
        viewBox="{extent.x[0]} {extent.z[0]} {extent.x[1] - extent.x[0]} {extent.z[1] - extent.z[0]}"
        preserveAspectRatio="none"
        role="img"
        aria-label="Sound pressure level seen from above, at {hz(field.frequency)} Hz and {field.height} m"
        onpointermove={(e) => (hover = at(e))}
        onpointerleave={() => (hover = null)}
        ondblclick={addMic}
      >
        <line x1={extent.x[0]} x2={extent.x[1]} y1="0" y2="0" class="front" stroke-dasharray="{6 * mPerPx} {4 * mPerPx}" />
        {#if room}
          {@const corners = roomCorners(room).map((c) => c.join(",")).join(" ")}
          <polygon points={corners} class="walls" />
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <polygon points={corners} class="walls-grab" onpointerdown={dragRoom}><title>Drag the walls to move the room</title></polygon>
          {#if handle}
            {@const [mx, mz] = fromRoom(room, (room.x[0] + room.x[1]) / 2, room.z[1])}
            <line x1={mx} y1={mz} x2={handle[0]} y2={handle[1]} class="walls-stem" />
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <circle cx={handle[0]} cy={handle[1]} r={6 * mPerPx} class="turn" onpointerdown={spinRoom}>
              <title>Drag to turn the room about the stack ({room.rotation ?? 0}°); Shift: by 15°</title>
            </circle>
          {/if}
        {/if}
        {#each shown?.map.footprints ?? [] as f, i (i)}
          {@const c = stack.cabinets[i]}
          {#if c}
            <rect
              x={f[0]}
              y={f[1]}
              width={f[2] - f[0]}
              height={f[3] - f[1]}
              class="footprint"
              class:selected={c.id === selected}
              class:muted={c.muted}
              style:--colour="var(--series-{stack.designs[c.design]?.slot ?? 1})" />
          {/if}
        {/each}
        {#each shown?.map.sources ?? [] as s, i (i)}
          <circle cx={s.at[0]} cy={s.at[2]} r={3 * mPerPx} class="source" />
        {/each}
        {#each shown?.map.footprints ?? [] as f, i (i)}
          {@const c = stack.cabinets[i]}
          {#if c}
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
            <rect x={f[0]} y={f[1]} width={f[2] - f[0]} height={f[3] - f[1]} class="hit" onclick={() => (selected = c.id)}>
              <title>{stack.designs[c.design]?.name}{c.muted ? " (muted)" : ""}: click to select</title>
            </rect>
          {/if}
        {/each}
        {#each ticks(extent.x[0], extent.x[1], xstep) as t (t)}
          <line x1={t} x2={t} y1={extent.z[0]} y2={extent.z[0] + 5 * mPerPx} class="tick" />
        {/each}
        {#each ticks(extent.z[0], extent.z[1], zstep) as t (t)}
          <line x1={extent.x[0]} x2={extent.x[0] + 5 * mPerPx} y1={t} y2={t} class="tick" />
        {/each}
        {#if hover}
          <line x1={hover.x} x2={hover.x} y1={extent.z[0]} y2={extent.z[1]} class="cross" />
          <line x1={extent.x[0]} x2={extent.x[1]} y1={hover.z} y2={hover.z} class="cross" />
        {/if}
      </svg>
      <div class="labels" aria-hidden="true">
        {#each inner(extent.x, xstep) as t (t)}
          <span style:left="{((t - extent.x[0]) / (extent.x[1] - extent.x[0])) * 100}%" style:top="7px" class="xl">{t} m</span>
        {/each}
        {#each inner(extent.z, zstep) as t (t)}
          {#if t !== 0}<span style:top="{((t - extent.z[0]) / (extent.z[1] - extent.z[0])) * 100}%" style:left="8px" class="zl">{t} m</span>{/if}
        {/each}
      </div>
      {#each stack.mics as m, i (m.slot)}
        {@const [left, top] = [((m.x - extent.x[0]) / (extent.x[1] - extent.x[0])) * 100, ((m.z - extent.z[0]) / (extent.z[1] - extent.z[0])) * 100]}
        {#if left >= 0 && left <= 100 && top >= 0 && top <= 100}
          <button
            class="mic"
            class:outside={!holds(room, m.x, field.height, m.z)}
            style:left="{left}%"
            style:top="{top}%"
            style:--colour="var(--series-{m.slot})"
            title="{micName(m)}: {m.x.toFixed(2)} m across, {m.z.toFixed(2)} m {m.z < 0 ? 'behind' : 'in front'}. Drag to move."
            onpointerdown={(e) => dragMic(e, i)}
            onpointermove={(e) => (hover = at(e))}
          >
            <span class="dot"></span>{micName(m)}
          </button>
        {/if}
      {/each}
    {/if}
    {#if error}<p class="error-line">The map failed: {error}</p>{/if}
    {#if hover && shown && !silent && Number.isFinite(level(shown, hover.x, hover.z))}
      <div class="tip" style:left="{hover.px + 14}px" style:top="{hover.py + 14}px" class:flip={hover.px > width - 170}>
        <strong>{level(shown, hover.x, hover.z).toFixed(1)} dB</strong>
        <span class="muted">{hover.x.toFixed(1)} m across, {hover.z.toFixed(1)} m {hover.z < 0 ? "behind" : "in front"}</span>
      </div>
    {/if}
    {#if !placements.length}<p class="empty muted">Place cabinets to see their field.</p>{/if}
    {#if allMuted(placements)}<p class="empty muted">Every cabinet is muted.</p>{/if}
  </div>

  <div class="legend">
    <span class="muted">SPL at {field.height.toFixed(2)} m, {hz(field.frequency)} Hz</span>
    <div class="bands" style:flex-basis="{26 * colours.length}px" role="img" aria-label="Colour scale: {BAND_DB} dB per band from {top} dB down">
      {#each colours as c, k (k)}
        <span class="band" style:background={c}><span class="edge">{!silent && k % 2 === 0 && k < BANDS ? top - k * BAND_DB : ""}</span></span>
      {/each}
    </div>
    <span class="muted">dB, {BAND_DB} dB per band, the same at every frequency and height; levels within 1 m of a source are off the scale</span>
  </div>
</figure>

<style>
  figure { margin: 0; display: flex; flex-direction: column; height: 100%; min-height: 0; gap: 6px; }
  .controls { display: flex; flex-wrap: wrap; gap: 6px 16px; align-items: center; }
  .controls label { display: flex; align-items: center; gap: 6px; }
  .controls .frequency { flex: 1; min-width: min(320px, 100%); }
  .frequency input[type="range"] { flex: 1; min-width: 120px; }
  .controls button { padding: 1px 6px; font-size: 10px; }
  .controls input[type="number"] { width: 70px; text-align: right; }
  .views { display: flex; gap: 4px; margin-left: auto; }
  .controls .views button { border-radius: 6px; padding: 2px 10px; font-size: 12px; }
  .views button.on { background: var(--accent); color: #fff; border-color: transparent; }
  .area { flex: 1; min-height: 0; position: relative; border-radius: 6px; overflow: hidden; border: 1px solid var(--border); }
  canvas, svg, .labels { position: absolute; inset: 0; width: 100%; height: 100%; }
  svg { cursor: crosshair; }
  .labels { pointer-events: none; }
  /* drags on a touch screen move these, not the page */
  .mic, .walls-grab, .turn { touch-action: none; }
  .labels span { position: absolute; font-size: 10.5px; color: var(--ink); background: color-mix(in srgb, var(--surface) 75%, transparent); padding: 0 3px; border-radius: 3px; font-variant-numeric: tabular-nums; }
  .xl { transform: translateX(-50%); }
  .zl { transform: translateY(-50%); }
  .front { stroke: var(--ink); stroke-opacity: 0.5; stroke-width: 1px; vector-effect: non-scaling-stroke; }
  .footprint { pointer-events: none; fill: color-mix(in srgb, var(--surface) 70%, transparent); stroke: var(--colour); stroke-width: 1.5px; vector-effect: non-scaling-stroke; }
  .walls { fill: none; stroke: var(--ink); stroke-width: 3px; vector-effect: non-scaling-stroke; pointer-events: none; }
  .walls-grab { fill: none; stroke: transparent; stroke-width: 12px; vector-effect: non-scaling-stroke; pointer-events: stroke; cursor: move; }
  .walls-stem { stroke: var(--ink); stroke-width: 1.5px; vector-effect: non-scaling-stroke; pointer-events: none; }
  .turn { fill: var(--surface); stroke: var(--ink); stroke-width: 2px; vector-effect: non-scaling-stroke; cursor: grab; }
  .footprint.selected { stroke: var(--ink); stroke-width: 2.5px; }
  .footprint.muted { stroke-dasharray: 4 3; fill: none; }
  .hit { fill: transparent; stroke: transparent; stroke-width: 10px; vector-effect: non-scaling-stroke; pointer-events: all; cursor: pointer; }
  .source { pointer-events: none; fill: var(--ink); stroke: var(--surface); stroke-width: 1px; vector-effect: non-scaling-stroke; }
  .tick { stroke: var(--ink); stroke-width: 1px; vector-effect: non-scaling-stroke; }
  .cross { stroke: var(--ink); stroke-opacity: 0.4; stroke-width: 1px; vector-effect: non-scaling-stroke; pointer-events: none; }
  .mic { position: absolute; transform: translate(-6px, -50%); display: flex; align-items: center; gap: 4px; padding: 1px 6px 1px 0; border: 1px solid var(--border); border-radius: 10px; background: var(--surface); color: var(--ink); font-size: 11px; font-weight: 600; cursor: grab; touch-action: none; box-shadow: 0 1px 4px rgba(0, 0, 0, 0.2); }
  .mic.outside { opacity: 0.5; }
  .mic .dot { width: 12px; height: 12px; margin: -1px 0 -1px -1px; border-radius: 50%; background: var(--colour); border: 2px solid var(--surface); box-shadow: 0 0 0 1px var(--colour); }
  .error-line { position: absolute; left: 8px; bottom: 8px; margin: 0; padding: 2px 6px; border-radius: 4px; background: var(--surface); color: var(--critical); font-size: 12px; }
  .tip { position: absolute; pointer-events: none; background: var(--surface); border: 1px solid var(--border); border-radius: 6px; padding: 4px 8px; display: flex; flex-direction: column; font-size: 12px; box-shadow: 0 2px 8px rgba(0, 0, 0, 0.15); white-space: nowrap; font-variant-numeric: tabular-nums; }
  .tip.flip { transform: translateX(calc(-100% - 28px)); }
  .empty { position: absolute; inset: 0; display: grid; place-items: center; margin: 0; }
  .legend { display: flex; align-items: center; gap: 10px; font-size: 11px; flex-wrap: wrap; }
  /* 26 px a band, narrower when the figure is */
  .bands { display: flex; flex-shrink: 1; min-width: 0; height: 12px; }
  .band { flex: 1 1 0; position: relative; }
  .edge { position: absolute; left: 0; top: 13px; transform: translateX(-50%); font-variant-numeric: tabular-nums; color: var(--ink-2); font-size: 10px; }
  .legend { padding-bottom: 12px; }
</style>
