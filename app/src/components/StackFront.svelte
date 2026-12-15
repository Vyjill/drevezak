<script lang="ts">
  // The stack seen from the front, true to scale: the ground, each cabinet's outline in its
  // design's colour with its openings (hollow: on a face turned away), and the map's plane.
  // Cabinets are drawn back to front; the outlines of those hidden behind show dashed.
  // Drag a cabinet to move it: its faces snap flush against the others' and to the ground,
  // within 10 px. Drag the plane's handle to change the map's height. A drag is one undo step.
  import type { StackCabinet } from "../lib/solver";
  import { FIELD_LIMITS, box, collide, filtersNote, frontLine, gaps, micro, passband, place, roomOf, snap, tickStep, type Box } from "../lib/stack";
  import { app } from "../lib/state.svelte";

  let { shapes, selected = $bindable() }: { shapes: StackCabinet[]; selected: number | null } = $props();

  const stack = $derived(app.project.stack);
  const size = (design: number) => shapes[design]?.size ?? [0, 0, 0];
  const boxes = $derived(stack.cabinets.map((c) => box(c, size(c.design))));

  let svg: SVGSVGElement;
  let width = $state(600);
  let height = $state(240);

  type Region = Pick<Box, "x0" | "y0" | "x1" | "y1">;

  /** The region shown, in metres: everything placed, the origin and the plane, with margins. */
  function fit(bs: Region[], plane: number): Region {
    const all = [...bs, { x0: 0, y0: 0, x1: 0, y1: plane }];
    let b = {
      x0: Math.min(...all.map((x) => x.x0)),
      y0: 0,
      x1: Math.max(...all.map((x) => x.x1)),
      y1: Math.max(...all.map((x) => x.y1)),
    };
    const cx = (b.x0 + b.x1) / 2;
    const w = Math.max(b.x1 - b.x0, 2.5) * 1.15;
    const h = Math.max(b.y1, 1.2) * 1.2;
    // room under the ground for the axis
    b = { x0: cx - w / 2, x1: cx + w / 2, y0: -0.12 * h, y1: h };
    // the panel's aspect: widen or heighten so that nothing is cut
    const aspect = width / Math.max(height, 1);
    const [bw, bh] = [b.x1 - b.x0, b.y1 - b.y0];
    if (bw / bh < aspect) {
      const grow = (bh * aspect - bw) / 2;
      return { ...b, x0: b.x0 - grow, x1: b.x1 + grow };
    }
    return { ...b, y1: b.y0 + bw / aspect };
  }

  let frozen = $state<Region | null>(null);
  const view = $derived(frozen ?? fit(boxes, stack.field.height));
  const scale = $derived(width / (view.x1 - view.x0));
  const px = (n: number) => n / scale;
  const step = $derived(tickStep(view.x1 - view.x0, Math.max(2, width / 90)));
  const ticks = $derived.by(() => {
    const out = [];
    for (let x = Math.ceil(view.x0 / step) * step; x <= view.x1; x += step) out.push(Number(x.toFixed(6)));
    return out;
  });

  type Drag = { kind: "cabinet"; i: number; from: [number, number]; at: [number, number] } | { kind: "plane" };
  let dragging: Drag | null = null;

  function world(e: PointerEvent): [number, number] {
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(svg.getScreenCTM()!.inverse());
    return [p.x, -p.y];
  }

  function grab(e: PointerEvent, d: Drag) {
    e.stopPropagation();
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    frozen = view;
    dragging = d;
    app.begin();
  }

  function move(e: PointerEvent) {
    if (!dragging) return;
    const [x, y] = world(e);
    if (dragging.kind === "plane") {
      const [lo, hi] = FIELD_LIMITS.height;
      app.project.stack.field.height = Math.round(Math.min(hi, Math.max(lo, y)) * 100) / 100;
      return;
    }
    const { i, from, at } = dragging;
    const c = stack.cabinets[i];
    const raw = { x: at[0] + x - from[0], y: Math.max(0, at[1] + y - from[1]) };
    const [dx, dy] = snap(box({ ...c, ...raw }, size(c.design)), boxes.filter((_, k) => k !== i), px(10));
    app.project.stack.cabinets[i].x = micro(raw.x + dx);
    app.project.stack.cabinets[i].y = micro(Math.max(0, raw.y + dy));
  }

  function drop() {
    if (!dragging) return;
    dragging = null;
    frozen = null;
    app.end();
  }

  /** Returns the front-view position of opening `at` of cabinet `c`, and whether it is nearer its back than its front. */
  function opening(c: (typeof stack.cabinets)[number], at: number[]): { x: number; y: number; away: boolean } {
    const [x, y, z] = place(c, size(c.design), at);
    return { x, y, away: z < -c.setback - size(c.design)[2] / 2 };
  }

  const ROTATION = ["", "on its right side", "upside down", "on its left side"];
  /** Returns how cabinet `c` is placed, in words: turned round, rotated, set back. */
  const note = (c: (typeof stack.cabinets)[number]) =>
    [c.muted ? "muted" : "", c.reversed ? "turned round" : "", ROTATION[c.rotation ?? 0], c.setback ? `${Math.round(c.setback * 1000)} mm back` : ""].filter(Boolean).join(", ");

  /** Cabinets back to front, so that the frontmost is drawn on top; the selected one last. */
  const order = $derived(
    stack.cabinets
      .map((c, i) => ({ i, key: c.id === selected ? -Infinity : c.setback }))
      .sort((a, b) => b.key - a.key)
      .map((x) => x.i),
  );
  const sel = $derived(stack.cabinets.findIndex((c) => c.id === selected));
  /** Returns whether `text` at `size` px fits across box `b`, by an average glyph width. */
  const fits = (text: string, size: number, b: Box) => text.length * size * 0.58 + 8 < (b.x1 - b.x0) * scale;
  const around = $derived(sel >= 0 ? gaps(boxes[sel], boxes.filter((_, k) => k !== sel)) : null);
  const clashing = $derived(new Set(boxes.flatMap((b, i) => (boxes.some((o, k) => k !== i && collide(b, o)) ? [i] : []))));
</script>

<figure>
  <figcaption>Front view: drag cabinets to place them; their faces snap together. The dashed line is the map's plane.</figcaption>
  <div class="area" bind:clientWidth={width} bind:clientHeight={height}>
    <svg
      bind:this={svg}
      viewBox="{view.x0} {-view.y1} {view.x1 - view.x0} {view.y1 - view.y0}"
      preserveAspectRatio="xMidYMid meet"
      role="application"
      aria-label="Front view of the stack"
      onpointerdown={() => (selected = null)}
      onpointermove={move}
      onpointerup={drop}
      onpointercancel={drop}
    >
      <defs>
        <pattern id="ground-hatch" width={px(8)} height={px(8)} patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
          <line x1="0" y1="0" x2="0" y2={px(8)} class="hatch" stroke-width={px(1)} />
        </pattern>
      </defs>
      <rect x={view.x0} y="0" width={view.x1 - view.x0} height={-view.y0} fill="url(#ground-hatch)" />
      <line x1={view.x0} x2={view.x1} y1="0" y2="0" class="ground" />
      {#if roomOf(stack.field)}
        {@const r = roomOf(stack.field)!}
        {@const span = frontLine(r)}
        {#if span}
          <polyline points="{span[0]},0 {span[0]},{-r.height} {span[1]},{-r.height} {span[1]},0" class="walls">
            <title>The room's walls and ceiling where they cross the stack's front line</title>
          </polyline>
        {/if}
      {/if}
      {#each ticks as t (t)}
        <line x1={t} x2={t} y1="0" y2={px(5)} class="ground" />
        <text x={t} y={px(18)} font-size={px(11)} text-anchor="middle" class="tick">{t} m</text>
      {/each}

      {#each order as i (stack.cabinets[i].id)}
        {@const c = stack.cabinets[i]}
        {@const b = boxes[i]}
        {@const d = stack.designs[c.design]}
        {@const shape = shapes[c.design]}
        {@const how = note(c)}
        {@const dsp = filtersNote(c)}
        {@const band = passband(c)}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <g
          class="cabinet"
          class:selected={c.id === selected}
          class:clash={clashing.has(i)}
          class:muted={c.muted}
          style:--colour="var(--series-{d?.slot ?? 1})"
          onpointerdown={(e) => {
            selected = c.id;
            grab(e, { kind: "cabinet", i, from: world(e), at: [c.x, c.y] });
          }}
        >
          <title>{d?.name}{how ? `, ${how}` : ""}: {Math.round((b.x1 - b.x0) * 1000)} × {Math.round((b.y1 - b.y0) * 1000)} mm{dsp ? `\n${dsp}` : ""}</title>
          <rect x={b.x0} y={-b.y1} width={b.x1 - b.x0} height={b.y1 - b.y0} />
          {#if fits(d?.name ?? "", 11, b)}
            <text x={(b.x0 + b.x1) / 2} y={-b.y1 + px(14)} font-size={px(11)} text-anchor="middle" class="label">{d?.name}</text>
            {#if how && fits(how, 10, b)}
              <text x={(b.x0 + b.x1) / 2} y={-b.y1 + px(27)} font-size={px(10)} text-anchor="middle" class="label muted">{how}</text>
            {/if}
            {@const shown = dsp && fits(dsp, 10, b) ? dsp : band && fits(band, 10, b) ? band : ""}
            {#if shown}
              <text x={(b.x0 + b.x1) / 2} y={-b.y1 + px(how && fits(how, 10, b) ? 40 : 27)} font-size={px(10)} text-anchor="middle" class="label dsp">{shown}</text>
            {/if}
          {/if}
          {#each shape?.openings ?? [] as o, k (k)}
            {@const p = opening(c, o.at)}
            <circle cx={p.x} cy={-p.y} r={px(4)} class="opening" class:away={p.away}><title>{o.name}{p.away ? " (facing away)" : ""}</title></circle>
          {/each}
        </g>
      {/each}

      {#each boxes as b, i (stack.cabinets[i].id)}
        <rect x={b.x0} y={-b.y1} width={b.x1 - b.x0} height={b.y1 - b.y0} class="hidden-line" stroke-dasharray="{px(4)} {px(3)}" />
      {/each}

      {#if around && sel >= 0}
        {@const b = boxes[sel]}
        {#if around.left !== null && around.left >= 5e-4}<text x={b.x0 - around.left / 2} y={-(b.y0 + b.y1) / 2} font-size={px(10)} text-anchor="middle" class="gap">{Math.round(around.left * 1000)}</text>{/if}
        {#if around.right !== null && around.right >= 5e-4}<text x={b.x1 + around.right / 2} y={-(b.y0 + b.y1) / 2} font-size={px(10)} text-anchor="middle" class="gap">{Math.round(around.right * 1000)}</text>{/if}
        {#if around.below >= 5e-4}<text x={(b.x0 + b.x1) / 2} y={-(b.y0 - around.below / 2)} font-size={px(10)} text-anchor="middle" dominant-baseline="middle" class="gap">{Math.round(around.below * 1000)}</text>{/if}
      {/if}

      <line x1={view.x0} x2={view.x1} y1={-stack.field.height} y2={-stack.field.height} class="plane" stroke-dasharray="{px(6)} {px(4)}" />
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <g class="plane-handle" onpointerdown={(e) => grab(e, { kind: "plane" })}>
        <title>Height of the map's plane: drag it</title>
        <rect x={view.x1 - px(118)} y={-stack.field.height - px(20)} width={px(112)} height={px(16)} rx={px(4)} />
        <text x={view.x1 - px(62)} y={-stack.field.height - px(8)} font-size={px(10.5)} text-anchor="middle">map plane {stack.field.height.toFixed(2)} m</text>
      </g>

      {#if !stack.cabinets.length}
        <text x={(view.x0 + view.x1) / 2} y={-view.y1 / 2} font-size={px(13)} text-anchor="middle" class="tick">Place a design from the list on the left</text>
      {/if}
    </svg>
  </div>
</figure>

<style>
  figure { margin: 0; display: flex; flex-direction: column; height: 100%; min-height: 0; }
  figcaption { font-size: 12px; color: var(--ink-2); margin-bottom: 4px; }
  .area { flex: 1; min-height: 0; position: relative; }
  svg { position: absolute; inset: 0; width: 100%; height: 100%; touch-action: none; user-select: none; }
  .ground { stroke: var(--axis); stroke-width: 1.5px; vector-effect: non-scaling-stroke; }
  .hatch { stroke: var(--grid); }
  .tick { fill: var(--ink-2); font-family: var(--font); }
  .cabinet { cursor: grab; }
  .cabinet rect { fill: color-mix(in srgb, var(--colour) 16%, var(--surface)); stroke: var(--colour); stroke-width: 1.5px; vector-effect: non-scaling-stroke; }
  .cabinet.selected rect { fill: color-mix(in srgb, var(--colour) 30%, var(--surface)); stroke-width: 3px; }
  .cabinet.clash rect { stroke: var(--critical); stroke-dasharray: 5 3; }
  .cabinet.muted rect { fill: var(--surface); stroke: color-mix(in srgb, var(--colour) 45%, var(--surface)); }
  .cabinet.muted .opening { fill: var(--surface); stroke: var(--ink-2); }
  .walls { fill: none; stroke: var(--ink); stroke-width: 3px; vector-effect: non-scaling-stroke; pointer-events: none; }
  .hidden-line { fill: none; stroke: var(--ink-2); stroke-width: 1px; vector-effect: non-scaling-stroke; pointer-events: none; opacity: 0.6; }
  .label { fill: var(--ink); font-family: var(--font); pointer-events: none; }
  .label.muted { fill: var(--ink-2); }
  .label.dsp { fill: var(--ink-2); font-variant-numeric: tabular-nums; }
  .opening { fill: var(--colour); stroke: var(--surface); stroke-width: 1.5px; vector-effect: non-scaling-stroke; }
  .opening.away { fill: var(--surface); stroke: var(--colour); }
  .gap { fill: var(--ink); font-family: var(--font); font-variant-numeric: tabular-nums; pointer-events: none; }
  .plane { stroke: var(--accent); stroke-width: 1.5px; vector-effect: non-scaling-stroke; pointer-events: none; }
  .plane-handle { cursor: ns-resize; }
  .plane-handle rect { fill: var(--surface); stroke: var(--accent); stroke-width: 1px; vector-effect: non-scaling-stroke; }
  .plane-handle text { fill: var(--accent); font-family: var(--font); pointer-events: none; }
</style>
