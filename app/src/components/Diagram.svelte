<script lang="ts">
  // The acoustic diagram, drawn from the network spec, so it always shows what is simulated
  // and every enclosure type gets one. The driver sits in the middle, its front side
  // branching left and its rear side right; series elements (ducts, Par segments, losses,
  // passive radiators) run along the wires, shunt elements (chambers, leaks, radiators) hang
  // below their node. Every v1 network is a tree from the driver; an element closing a loop
  // is listed under the drawing instead. Elements of part `highlight` are drawn in the accent
  // colour and the others dimmed; hovering an element reports its part to `onhover`, a click
  // to `onpick`.
  import type { Snippet } from "svelte";

  import type { Element, NetworkSpec } from "../lib/solver";

  let {
    network,
    highlight = null,
    onhover,
    onpick,
  }: {
    network: NetworkSpec;
    highlight?: string | null;
    onhover?: (part: string | null) => void;
    onpick?: (part: string) => void;
  } = $props();

  const COL = 150;
  const ROW = 118;
  const SHUNT = 74;
  /** Smallest drawing scale, in px per unit: below it the diagram scrolls instead of shrinking. */
  const MIN_SCALE = 0.9;

  interface TNode {
    name: string;
    shunts: Element[];
    children: { el: Element; node: TNode }[];
    col: number;
    row: number;
    rows: number;
  }

  const ends = (e: Element): [string, string] | null =>
    e.type === "driver" ? [e.front, e.rear] : e.type === "branch" || e.type === "duct" || e.type === "par" ? [e.a, e.b] : null;

  const layout = $derived.by(() => {
    const els = network.elements;
    const driver = els.find((e) => e.type === "driver");
    if (!driver || driver.type !== "driver") return null;
    const used = new Set<Element>([driver]);
    const seen = new Set<string>(["ground", driver.front, driver.rear]);
    const loops: Element[] = [];

    function grow(name: string): TNode {
      const node: TNode = { name, shunts: [], children: [], col: 0, row: 0, rows: 1 };
      for (const e of els) {
        if (used.has(e)) continue;
        const en = ends(e);
        if (!en) {
          if ((e.type === "chamber" || e.type === "radiator") && e.node === name) {
            node.shunts.push(e);
            used.add(e);
          }
          continue;
        }
        if (!en.includes(name)) continue;
        const other = en[0] === name ? en[1] : en[0];
        used.add(e);
        if (other === "ground") node.shunts.push(e);
        else if (seen.has(other)) loops.push(e);
        else {
          seen.add(other);
          node.children.push({ el: e, node: grow(other) });
        }
      }
      return node;
    }

    function place(n: TNode, col: number, row: number): number {
      n.col = col;
      n.row = row;
      let rows = 0;
      for (const c of n.children) rows += place(c.node, col + 1, row + rows);
      n.rows = Math.max(1, rows);
      return n.rows;
    }

    const front = grow(driver.front);
    const rear = grow(driver.rear);
    const rows = Math.max(place(front, 0, 0), place(rear, 0, 0));
    const depth = (n: TNode): number => Math.max(n.col, ...n.children.map((c) => depth(c.node)));
    return { driver, front, rear, rows, left: depth(front) + 1, right: depth(rear) + 1, loops };
  });

  // geometry: the driver's centre at x = 0; the front side's node k at -(k + 0.65) COL
  const nodeX = (n: TNode, side: -1 | 1) => side * (n.col + 0.65) * COL;
  const nodeY = (n: TNode) => n.row * ROW;
  const all = (n: TNode): TNode[] => [n, ...n.children.flatMap((c) => all(c.node))];

  const view = $derived(
    layout ? [-(layout.left + 0.25) * COL, -46, (layout.left + layout.right + 0.5) * COL, layout.rows * ROW + 40] : [0, 0, 1, 1],
  );

  const cm2 = (a: number) => `${(a * 1e4).toFixed(a < 1e-2 ? 1 : 0)} cm²`;
  const cm = (l: number) => `${(l * 100).toFixed(1)} cm`;

  /** Formats `x` with an SI prefix and three significant digits, e.g. "12.3 k". */
  function engineering(x: number): string {
    const k = x === 0 ? 0 : Math.max(-1, Math.min(3, Math.floor(Math.log10(Math.abs(x)) / 3)));
    return `${(x / 10 ** (3 * k)).toPrecision(3)} ${["m", "", "k", "M", "G"][k + 1]}`;
  }

  /** The value line shown under an element. */
  function value(e: Element): string {
    switch (e.type) {
      case "chamber":
        return `${(e.volume * 1e3).toFixed(e.volume < 0.01 ? 1 : 0)} L`;
      case "duct":
        return `${cm2(e.area)} × ${cm(e.length)}`;
      case "par":
        return `${cm2(e.areaA)} → ${cm2(e.areaB)}, ${cm(e.length)}`;
      case "radiator":
        return `${cm2(e.area)}${(e.count ?? 1) > 1 ? ` in ${e.count}` : ""}`;
      case "branch":
        return e.compliance ? `${(e.mass ?? 0).toFixed(1)} kg/m⁴` : `${engineering(e.resistance ?? 0)}Pa·s/m³`;
      case "driver":
        return "";
    }
  }

  /** What an element is, for its tooltip. */
  function describe(e: Element): string {
    switch (e.type) {
      case "chamber":
        return "Chamber: a lumped volume of air (an acoustic compliance). Uniform pressure: no standing waves inside.";
      case "duct":
        return "Duct: a lossless tube, solved exactly (no lumped-mass approximation), so its pipe resonances show. Length includes the inner end correction; the radiator carries the outer one.";
      case "par":
        return "Par segment: a tapered section whose area changes linearly along its length (a 2D wedge), solved exactly with Bessel functions.";
      case "radiator":
        return "Radiator: an opening radiating into half-space, as a flanged piston of the same area. Its flow is what the SPL charts sum.";
      case "branch":
        return e.compliance
          ? "Membrane: mass, compliance and resistance in series (a passive radiator)."
          : "Resistance: an acoustic loss. Leakage (to the outside) or vent loss (in series with a vent), from Small's Ql and Qp.";
      case "driver":
        return "Driver: Thiele-Small electromechanical model, cone volume velocity into the front node. Several drivers in parallel are one element.";
    }
  }

  const label = (e: Element) => e.label ?? e.type;
</script>

<!-- One element: hovering it reports its part, a click picks it. -->
{#snippet element(e: Element, body: Snippet)}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <g
    class="el"
    class:lit={highlight !== null && e.part === highlight}
    class:linked={e.part !== undefined && onpick !== undefined}
    onpointerenter={() => onhover?.(e.part ?? null)}
    onpointerleave={() => onhover?.(null)}
    onclick={() => e.part && onpick?.(e.part)}
  >
    <title>{label(e)}: {describe(e)}</title>
    {@render body()}
  </g>
{/snippet}

{#snippet symbol(e: Element, x: number, y: number, vertical: boolean)}
  <g transform="translate({x},{y}) rotate({vertical ? 90 : 0})">
    {#if e.type === "duct"}
      <rect x="-26" y="-7" width="52" height="14" class="tube" />
    {:else if e.type === "par"}
      {@const big = Math.max(e.areaA, e.areaB)}
      {@const ha = 6 + 18 * Math.sqrt(e.areaA / big)}
      {@const hb = 6 + 18 * Math.sqrt(e.areaB / big)}
      <polygon points="-26,{-ha / 2} 26,{-hb / 2} 26,{hb / 2} -26,{ha / 2}" class="tube" />
    {:else if e.type === "branch" && e.compliance}
      <line x1="-6" y1="-14" x2="-6" y2="14" class="ink" />
      <path d="M -6 -14 Q 10 0 -6 14" class="ink" fill="none" />
    {:else if e.type === "branch"}
      <polyline points="-24,0 -16,0 -12,-7 -6,7 0,-7 6,7 12,-7 16,0 24,0" class="ink" fill="none" />
    {/if}
  </g>
{/snippet}

<!-- What takes the pointer over an element whose strokes cover little: from its symbol to its labels.
     Series elements reach down to their wire + 14, shunts start there: neighbours do not overlap. -->
{#snippet hit(x: number, y: number, width: number, height: number)}
  <rect x={x - width / 2} {y} {width} {height} class="hit" />
{/snippet}

{#snippet shunt(e: Element, x: number, y: number)}
  {#snippet body()}
    {@render hit(x, y + 14, 56, e.type === "chamber" ? 50 : e.type === "radiator" ? 62 : 74)}
    <line x1={x} y1={y + 8} x2={x} y2={y + 16} class="wire" />
    {#if e.type === "chamber"}
      <rect x={x - 22} y={y + 16} width="44" height="28" rx="3" class="box" />
      <text x={x} y={y + 34} class="inside">{value(e)}</text>
      <text x={x} y={y + 58} class="name">{label(e)}</text>
    {:else if e.type === "radiator"}
      <path d="M {x - 12} {y + 16} L {x - 12} {y + 26} M {x + 12} {y + 16} L {x + 12} {y + 26} M {x - 12} {y + 16} L {x + 12} {y + 16}" class="ink" fill="none" />
      <path d="M {x} {y + 30} L {x} {y + 44} M {x - 5} {y + 39} L {x} {y + 45} L {x + 5} {y + 39}" class="arrow" fill="none" />
      <text x={x} y={y + 58} class="name">{label(e)}</text>
      <text x={x} y={y + 71} class="val">{value(e)}</text>
    {:else}
      {@render symbol(e, x, y + 30, true)}
      <line x1={x} y1={y + 44} x2={x} y2={y + 50} class="wire" />
      <path d="M {x - 10} {y + 50} H {x + 10} M {x - 6} {y + 54} H {x + 6} M {x - 2} {y + 58} H {x + 2}" class="ink" />
      <text x={x} y={y + 71} class="name">{label(e)}</text>
      <text x={x} y={y + 84} class="val">{value(e)}</text>
    {/if}
  {/snippet}
  {@render element(e, body)}
{/snippet}

{#snippet tree(n: TNode, side: -1 | 1)}
  {@const x = nodeX(n, side)}
  {@const y = nodeY(n)}
  {#each n.children as c (c.el)}
    {@const cx = nodeX(c.node, side)}
    {@const cy = nodeY(c.node)}
    <path d="M {x} {y} H {x + side * 22} V {cy} H {cx}" class="wire" fill="none" />
    {#snippet body()}
      {@render hit((x + cx) / 2, cy - 38, 60, 52)}
      {@render symbol(c.el, (x + cx) / 2, cy, false)}
      <text x={(x + cx) / 2} y={cy - 26} class="name">{label(c.el)}</text>
      <text x={(x + cx) / 2} y={cy - 13} class="val">{value(c.el)}</text>
    {/snippet}
    {@render element(c.el, body)}
    {@render tree(c.node, side)}
  {/each}
  {#each n.shunts as e, i (e)}
    {@const sx = x + (i - (n.shunts.length - 1) / 2) * SHUNT}
    <path d="M {x} {y} V {y + 8} H {sx}" class="wire" fill="none" />
    {@render shunt(e, sx, y)}
  {/each}
  <circle cx={x} cy={y} r="3" class="node"><title>node {n.name}</title></circle>
{/snippet}

<figure class="panel">
  <figcaption>Acoustic diagram: what is simulated. Front of the drivers on the left, rear on the right.</figcaption>
  {#if layout}
    <div class="scroll">
    <svg
      class:lighting={highlight !== null}
      viewBox={view.join(" ")}
      preserveAspectRatio="xMidYMid meet"
      style:min-width="{view[2] * MIN_SCALE}px"
      style:min-height="{view[3] * MIN_SCALE}px"
      role="img"
      aria-label="Acoustic diagram"
    >
      {@render tree(layout.front, -1)}
      {@render tree(layout.rear, 1)}
      <path d="M {-0.65 * COL} 0 H -26 M 26 0 H {0.65 * COL}" class="wire" />
      {#snippet driverBody()}
        <rect x="-26" y="-20" width="52" height="40" rx="4" class="driver" />
        <path d="M -8 -14 L 8 -6 L 8 6 L -8 14 Z" class="ink" fill="none" />
        <text x="0" y="-28" class="name strong">{label(layout.driver)}</text>
        <text x={-32} y="-6" class="side end">front</text>
        <text x={32} y="-6" class="side start">rear</text>
      {/snippet}
      {@render element(layout.driver, driverBody)}
    </svg>
    </div>
    {#if layout.loops.length}
      <p class="muted">Also connected: {layout.loops.map(label).join(", ")}</p>
    {/if}
  {:else}
    <p class="muted">No driver in the network.</p>
  {/if}
</figure>

<style>
  figure { margin: 0; display: flex; flex-direction: column; height: 100%; min-height: 0; }
  figcaption { font-size: 12px; color: var(--ink-2); margin-bottom: 4px; }
  .scroll { flex: 1; min-height: 0; overflow: auto; display: flex; }
  svg { flex: 1; width: 100%; height: 100%; }
  .wire { stroke: var(--axis); stroke-width: 1.5; }
  .ink { stroke: var(--ink); stroke-width: 1.5; }
  .arrow { stroke: var(--accent); stroke-width: 1.5; }
  .tube { fill: var(--air-port); stroke: var(--ink); stroke-width: 1; }
  .box { fill: var(--air-rear); stroke: var(--ink); stroke-width: 1; }
  .driver { fill: var(--surface-2); stroke: var(--ink); stroke-width: 1.5; }
  .node { fill: var(--ink); }
  text { font-family: var(--font); text-anchor: middle; fill: var(--ink); font-size: 11px; }
  .val, .inside { fill: var(--ink-2); font-variant-numeric: tabular-nums; }
  .inside { fill: var(--ink); font-size: 10.5px; }
  .name { font-size: 11px; }
  .strong { font-weight: 600; }
  .side { fill: var(--ink-2); font-size: 10px; }
  .end { text-anchor: end; }
  .start { text-anchor: start; }
  .el { cursor: help; transition: opacity 0.12s; }
  .hit { fill: transparent; pointer-events: all; }
  .el.linked { cursor: pointer; }
  .lighting .el:not(.lit) { opacity: 0.35; }
  .lit .tube, .lit .box, .lit .driver { stroke: var(--accent); stroke-width: 2.5; }
  .lit .ink { stroke: var(--accent); }
  .lit text { fill: var(--accent); font-weight: 600; }
  p { margin: 4px 0 0; font-size: 12px; }
</style>
