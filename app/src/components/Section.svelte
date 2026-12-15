<script lang="ts">
  // The cabinet section, true to scale (panels are drawn at their real thickness), with drag
  // handles unless `interactive` is false. A drag calls the enclosure type's `drag`, then the
  // app re-evaluates; a whole drag is one undo step. Shapes of part `highlight` are outlined
  // and the others dimmed; hovering a shape reports its part to `onhover`, a click to `onpick`.
  import { solverInput } from "../lib/project";
  import { drag, type Evaluation, type Handle, type Point } from "../lib/solver";
  import { app } from "../lib/state.svelte";

  let {
    ev,
    interactive = true,
    highlight = null,
    onhover,
    onpick,
  }: {
    ev: Evaluation;
    interactive?: boolean;
    highlight?: string | null;
    onhover?: (part: string | null) => void;
    onpick?: (part: string) => void;
  } = $props();

  const s = $derived(ev.section);
  const b = $derived(s.bounds);
  const span = $derived(Math.max(b[2] - b[0], b[3] - b[1]));
  const pts = (p: Point[]) => p.map(([x, y]) => `${x},${y}`).join(" ");
  const ANCHOR_X = ["start", "middle", "end"];
  const shown = (part: string) => part.replaceAll("_", " ");

  let group: SVGGElement;
  let active = $state<Handle | null>(null);
  let next: [number, number] | null = null;
  let frame = 0;

  function toSection(e: PointerEvent): [number, number] {
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(group.getScreenCTM()!.inverse());
    return [p.x, p.y];
  }

  function down(e: PointerEvent, h: Handle) {
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    active = h;
    app.begin();
  }

  function move(e: PointerEvent) {
    if (!active) return;
    next = toSection(e);
    frame ||= requestAnimationFrame(() => {
      frame = 0;
      if (!active || !next) return;
      const [x, y] = next;
      app.setValues(drag(solverInput($state.snapshot(app.project)), active.id, x, active.axis === "horizontal" ? active.at[1] : y));
    });
  }

  function up() {
    active = null;
    app.end();
  }
</script>

<figure class="panel">
  <figcaption>{s.view}</figcaption>
  <svg
    viewBox="{b[0]} {-b[3]} {b[2] - b[0]} {b[3] - b[1]}"
    preserveAspectRatio="xMidYMid meet"
    role="img"
    aria-label={s.view}
    class:lighting={highlight !== null}
    onpointerleave={() => onhover?.(null)}
  >
    <g bind:this={group} transform="scale(1,-1)">
      {#each s.shapes as sh, i (i)}
        {#if !sh.behind}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <g
            class="part"
            class:lit={highlight !== null && sh.part === highlight}
            class:linked={sh.part !== undefined && onpick !== undefined}
            onpointerenter={() => onhover?.(sh.part ?? null)}
            onclick={() => sh.part && onpick?.(sh.part)}
          >
            {#if sh.part}<title>{shown(sh.part)}</title>{/if}
            {#if sh.kind === "panel" || sh.kind === "wall"}
              <polyline class={sh.kind} class:warn={sh.warn} points={pts(sh.points)} stroke-width={s.thickness} />
            {:else}
              <polygon class={sh.kind} points={pts(sh.points)} />
            {/if}
          </g>
        {/if}
      {/each}
      {#each interactive ? ev.handles : [] as h (h.id)}
        <g
          class="handle"
          class:active={active?.id === h.id}
          class:horizontal={h.axis === "horizontal"}
          role="slider"
          tabindex="-1"
          aria-label={h.help}
          aria-valuenow={h.at[0]}
          onpointerenter={() => onhover?.(null)}
          onpointerdown={(e) => down(e, h)}
          onpointermove={move}
          onpointerup={up}
          onpointercancel={up}
        >
          <title>{h.help}</title>
          <circle cx={h.at[0]} cy={h.at[1]} r={span * 0.028} class="hit" />
          <circle cx={h.at[0]} cy={h.at[1]} r={span * 0.011} class="dot" />
        </g>
      {/each}
    </g>
    {#each s.texts as t (t.text)}
      <text
        x={t.at[0]}
        y={-t.at[1]}
        font-size={span * 0.03}
        text-anchor={ANCHOR_X[Math.round(t.anchor[0] * 2)]}
        dominant-baseline={t.anchor[1] < 0.5 ? "hanging" : "auto"}>{t.text}</text
      >
    {/each}
  </svg>
</figure>

<style>
  figure { margin: 0; display: flex; flex-direction: column; min-height: 0; height: 100%; }
  figcaption { font-size: 12px; color: var(--ink-2); margin-bottom: 4px; }
  svg { flex: 1; min-height: 0; width: 100%; touch-action: none; user-select: none; }
  polygon.front { fill: var(--air-front); }
  polygon.rear { fill: var(--air-rear); }
  polygon.port { fill: var(--air-port); }
  polygon.basket { fill: var(--basket); }
  polygon.magnet { fill: var(--magnet); }
  polygon.cone { fill: var(--cone); }
  polyline { fill: none; stroke-linejoin: miter; stroke-linecap: butt; }
  polyline.panel { stroke: var(--panel); }
  polyline.wall { stroke: var(--wall); }
  polyline.warn { stroke: var(--critical); }
  .part { transition: opacity 0.12s; }
  .lighting .part:not(.lit) { opacity: 0.35; }
  .lit polygon { stroke: var(--accent); stroke-width: 2px; vector-effect: non-scaling-stroke; }
  .lit polyline:not(.warn) { stroke: var(--accent); }
  .linked { cursor: pointer; }
  .handle { cursor: move; }
  .handle.horizontal { cursor: ew-resize; }
  .hit { fill: transparent; }
  .dot { fill: color-mix(in srgb, var(--handle) 35%, transparent); stroke: var(--handle); stroke-width: 2px; vector-effect: non-scaling-stroke; }
  .handle:hover .dot, .handle.active .dot { fill: var(--handle); }
  text { fill: var(--ink-2); font-family: var(--font); }
</style>
