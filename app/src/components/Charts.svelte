<script lang="ts" module>
  import type { Charts } from "../lib/solver";

  export interface Overlay {
    /** SPL of 1, 2, 4 and 8 cabinets. */
    spl: Float64Array[];
  }
  export interface SnapshotCurves {
    name: string;
    /** Categorical slot index (0-based). */
    slot: number;
    charts: Charts;
  }
</script>

<script lang="ts">
  // The eight response charts, 2 rows × 4, one shared crosshair. Series colours follow
  // the categorical slots: 1 the whole cabinet, 2–3 its outlets, 4–8 the snapshots (dashed);
  // the 1/2/4/8 overlay is a gray ordinal ramp.
  // Any chart opens full screen over the main area (the controls stay usable, the chart stays
  // live), with box, wheel and pan zoom. Its zoom lives here, read by its scale ranges, so
  // live updates keep it; it resets each time the chart opens.
  import { onMount } from "svelte";
  import uPlot from "uplot";

  interface Props {
    charts: Charts | null;
    xmax: number;
    overlay: Overlay | null;
    snapshots: SnapshotCurves[];
  }
  let { charts, xmax, overlay, snapshots }: Props = $props();

  const PORT_VELOCITY_LIMIT = 17;
  const OVERLAY_COUNTS = [1, 2, 4, 8];

  interface Line {
    label: string;
    values: ArrayLike<number>;
    color: string;
    width?: number;
    dash?: number[];
  }
  interface Spec {
    title: string;
    help: string;
    lines: Line[];
    range: (lines: Line[]) => [number, number];
    limit?: { value: number; label: string };
  }

  let colors = $state(readColors());
  let cells: HTMLDivElement[] = $state([]);
  let plots: (uPlot | null)[] = [];
  let signatures: string[] = [];
  /** What each chart shows now; its scale ranges read it, so setData rescales to the latest. */
  const current: { spec: Spec; freqs: Float64Array }[] = [];

  /** The chart shown full screen, by index, or null. */
  let focus = $state<number | null>(null);
  let bigCell: HTMLDivElement | null = $state(null);
  let big: uPlot | null = null;
  let bigSignature = "";
  /** What the full-screen chart shows now. */
  let shown: { spec: Spec; freqs: Float64Array } | null = null;
  /** The full-screen chart's zoom: frequencies in Hz, levels in the chart's unit. Null: everything. */
  const zoom: { x: [number, number] | null; y: [number, number] | null } = { x: null, y: null };

  function readColors() {
    const css = getComputedStyle(document.documentElement);
    const v = (name: string) => css.getPropertyValue(name).trim();
    return {
      series: [1, 2, 3, 4, 5, 6, 7, 8].map((i) => v(`--series-${i}`)),
      ordinal: [1, 2, 3, 4].map((i) => v(`--ordinal-${i}`)),
      ink: v("--ink"),
      ink2: v("--ink-2"),
      grid: v("--grid"),
      axis: v("--axis"),
      critical: v("--critical"),
      surface: v("--surface"),
    };
  }

  const finite = (a: ArrayLike<number>) => Array.from(a).filter(Number.isFinite);

  /** Returns [lo, hi] spanning `span` below the highest point, rounded up to 5. */
  const fromTop = (span: number, pad: number) => (lines: Line[]): [number, number] => {
    const top = Math.max(...lines.flatMap((l) => finite(l.values)), -Infinity);
    const hi = Number.isFinite(top) ? Math.ceil((top + pad) / 5) * 5 : 100;
    return [hi - span, hi];
  };

  /** Returns a range covering the 2nd–98th percentiles, padded: ignores spikes at nulls. */
  const robust = (floor0: boolean) => (lines: Line[]): [number, number] => {
    const all = lines.flatMap((l) => finite(l.values)).sort((a, b) => a - b);
    if (!all.length) return [0, 1];
    const lo = all[Math.floor(all.length * 0.02)];
    const hi = all[Math.ceil(all.length * 0.98) - 1];
    const pad = 0.1 * (hi - lo || Math.abs(hi) || 1);
    return [floor0 ? Math.min(0, lo - pad) : lo - pad, hi + pad];
  };

  const upTo = (minTop: number) => (lines: Line[]): [number, number] => {
    const top = Math.max(...lines.flatMap((l) => finite(l.values)), 0);
    return [0, Math.max(minTop, top * 1.08)];
  };

  function specs(c: Charts): Spec[] {
    const s = colors.series;
    const outlets = c.outlets.length > 1 ? c.outlets : [];
    const vents = c.outlets.filter((o) => o.name !== "cone");
    const snap = (_: string, pick: (c: Charts) => ArrayLike<number>): Line[] =>
      snapshots.map((x) => ({ label: `${x.name}`, values: pick(x.charts), color: s[x.slot], width: 1.5, dash: [6, 4] }));
    const minLimit = (c: Charts) => c.xmaxLimit.map((v, i) => Math.min(v, c.thermalLimit[i]));
    return [
      {
        title: "SPL at 1 m (dB)",
        help: "Sound pressure at 1 m in half-space, all outlets summed as if at one point.",
        lines: [
          { label: "combined", values: c.spl, color: s[0] },
          ...outlets.map((o, i) => ({ label: o.name, values: o.spl, color: s[i + 1], width: 1.5 })),
          ...(overlay?.spl.map((v, i) => ({ label: `${OVERLAY_COUNTS[i]} cab.`, values: v, color: colors.ordinal[i], width: 1.25 })) ?? []),
          ...snap("spl", (x) => x.spl),
        ],
        range: fromTop(60, 5),
      },
      {
        title: "Acoustic power (dB, as SPL at 1 m)",
        help: "Power radiated by each outlet, as the SPL it would give at 1 m in half-space.",
        lines: [
          { label: "combined", values: c.power, color: s[0] },
          ...outlets.map((o, i) => ({ label: o.name, values: o.power, color: s[i + 1], width: 1.5 })),
          ...snap("power", (x) => x.power),
        ],
        range: fromTop(60, 5),
      },
      {
        title: "Phase (°)",
        help: "Phase of the combined pressure.",
        lines: [{ label: "phase", values: c.phase, color: s[0] }, ...snap("phase", (x) => x.phase)],
        range: () => [-180, 180],
      },
      {
        title: "Group delay (ms)",
        help: "Group delay of the combined pressure. Spikes at deep nulls are clipped.",
        lines: [{ label: "group delay", values: c.groupDelay, color: s[0] }, ...snap("gd", (x) => x.groupDelay)],
        range: robust(true),
      },
      {
        title: "Impedance per channel (Ω)",
        help: "Electrical impedance one cabinet's amplifier channel sees.",
        lines: [{ label: "|Z|", values: c.impedance, color: s[0] }, ...snap("z", (x) => x.impedance)],
        range: upTo(10),
      },
      {
        title: "Cone excursion (mm peak)",
        help: "Peak cone excursion of one driver. The red line is Xmax.",
        lines: [{ label: "excursion", values: c.excursion[0], color: s[0] }, ...snap("x", (x) => x.excursion[0])],
        range: () => [0, Math.max(12, 2 * xmax)],
        limit: { value: xmax, label: "Xmax" },
      },
      {
        title: "Air velocity in the vents (m/s rms)",
        help: "Mean air velocity in each vent. Above about 17 m/s, port noise and compression set in.",
        lines: vents.map((o) => ({ label: o.name, values: o.airVelocity, color: s[outlets.length ? c.outlets.indexOf(o) + 1 : 0] })),
        range: upTo(25),
        limit: { value: PORT_VELOCITY_LIMIT, label: `${PORT_VELOCITY_LIMIT} m/s` },
      },
      {
        title: "Max SPL (dB)",
        help: "SPL at the excursion limit (Xmax) and at rated power (thermal). The lower one is the real limit.",
        lines: [
          { label: "Xmax limit", values: c.xmaxLimit, color: s[0] },
          { label: "Thermal limit", values: c.thermalLimit, color: colors.ordinal[2], width: 1.5 },
          ...snap("max", minLimit),
        ],
        range: ([xm, th]) => fromTop(50, 8)([{ ...xm, values: Array.from(xm.values, (v, k) => Math.min(v, th.values[k])) }]),
      },
    ];
  }

  /** Returns the frequency ticks from `min` to `max`: 1–9 × 10ⁿ, or round steps once zoomed in too far for 4 of those. */
  function logSplits(_: uPlot, _axis: number, min: number, max: number): number[] {
    const out: number[] = [];
    for (let e = Math.floor(Math.log10(min)); 10 ** e <= max; e++)
      for (let m = 1; m < 10; m++) if (m * 10 ** e >= min * (1 - 1e-9) && m * 10 ** e <= max * (1 + 1e-9)) out.push(m * 10 ** e);
    if (out.length >= 4) return out;
    const raw = (max - min) / 8;
    const step = [1, 2, 5, 10].map((k) => k * 10 ** Math.floor(Math.log10(raw))).find((s) => s >= raw)!;
    const fine: number[] = [];
    for (let v = Math.ceil(min / step) * step; v <= max * (1 + 1e-9); v += step) fine.push(Number(v.toPrecision(12)));
    return fine;
  }

  /** Labels the frequency ticks that fit, 32 px apart: 1 × 10ⁿ first, then 2 and 5 × 10ⁿ, then the others. */
  function logTicks(u: uPlot, splits: number[]) {
    const pos = splits.map((v) => u.valToPos(v, "x"));
    const rank = (v: number) => {
      const m = Math.round((v / 10 ** Math.floor(Math.log10(v) + 1e-9)) * 1e6) / 1e6;
      return m === 1 ? 0 : m === 2 || m === 5 ? 1 : 2;
    };
    const shown: number[] = [];
    for (const r of [0, 1, 2])
      splits.forEach((v, i) => rank(v) === r && shown.every((j) => Math.abs(pos[i] - pos[j]) >= 32) && shown.push(i));
    return splits.map((v, i) => (shown.includes(i) ? (v >= 1000 ? `${v / 1000}k` : `${v}`) : ""));
  }

  /** Sizes the level axis to its longest label. */
  const levelAxisSize = (_: uPlot, values: string[] | null) => 18 + 6.5 * Math.max(3, ...(values ?? []).map((v) => String(v).length));

  /** Draws `limit` as a dashed horizontal line with its label. */
  function limitPlugin(limit: Spec["limit"]): uPlot.Plugin {
    return {
      hooks: {
        draw: (u) => {
          if (!limit) return;
          const y = u.valToPos(limit.value, "y", true);
          if (y < u.bbox.top || y > u.bbox.top + u.bbox.height) return;
          const ctx = u.ctx;
          const dpr = devicePixelRatio;
          ctx.save();
          ctx.strokeStyle = colors.critical;
          ctx.lineWidth = 1.25 * dpr;
          ctx.setLineDash([5 * dpr, 4 * dpr]);
          ctx.beginPath();
          ctx.moveTo(u.bbox.left, y);
          ctx.lineTo(u.bbox.left + u.bbox.width, y);
          ctx.stroke();
          ctx.fillStyle = colors.ink2;
          ctx.font = `${11 * dpr}px system-ui, sans-serif`;
          ctx.textAlign = "right";
          ctx.fillText(limit.label, u.bbox.left + u.bbox.width - 4 * dpr, y - 4 * dpr);
          ctx.restore();
        },
      },
    };
  }

  const whole = (freqs: Float64Array): [number, number] => [freqs[0], freqs[freqs.length - 1]];

  /** Returns `lines` cut to the frequencies within `x`, so a zoomed chart fits its levels to what shows. */
  function within(lines: Line[], freqs: Float64Array, x: [number, number]): Line[] {
    const keep = (_: number, k: number) => freqs[k] >= x[0] && freqs[k] <= x[1];
    return lines.map((l) => ({ ...l, values: Array.from(l.values).filter(keep) }));
  }

  /** Returns `x` slid inside `range` on the log axis, at least 1/100 decade wide; null if it spans all of `range`. */
  function clampX(x: [number, number], range: [number, number]): [number, number] | null {
    const span = Math.max(Math.log10(x[1] / x[0]), 0.01);
    if (span >= Math.log10(range[1] / range[0])) return null;
    const lo = Math.min(Math.max(x[0], range[0]), range[1] / 10 ** span);
    return [lo, lo * 10 ** span];
  }

  /** Builds the options of a chart drawing `spec` in `el`, its scales ranged by `x` and `y`. */
  function options(spec: Spec, el: HTMLDivElement, x: () => [number, number], y: () => [number, number]): uPlot.Options {
    const axis = { stroke: colors.ink2, grid: { stroke: colors.grid, width: 1 }, ticks: { stroke: colors.axis, width: 1 }, font: "11px system-ui, sans-serif", size: 34 };
    return {
      width: el.clientWidth,
      height: plotHeight(el),
      cursor: { sync: { key: "drevezak" }, drag: { x: false, y: false }, points: { size: 7 } },
      legend: { live: true },
      scales: { x: { distr: 3, log: 10, range: x }, y: { range: y } },
      axes: [
        { ...axis, splits: logSplits, filter: (_: uPlot, splits: number[]) => splits, values: logTicks, size: 24 },
        { ...axis, size: levelAxisSize },
      ],
      series: [
        { label: "Hz", value: (_, v) => (v == null ? "–" : `${v.toFixed(v < 100 ? 1 : 0)} Hz`) },
        ...spec.lines.map((l) => ({
          label: l.label,
          stroke: l.color,
          width: l.width ?? 2,
          dash: l.dash,
          points: { show: false },
          value: (_: uPlot, v: number | null) => (v == null ? "–" : v.toFixed(Math.abs(v) < 10 ? 2 : 1)),
        })),
      ],
      plugins: [limitPlugin(spec.limit)],
    };
  }

  function data(spec: Spec, freqs: Float64Array): uPlot.AlignedData {
    const clean = (a: ArrayLike<number>) => Array.from(a, (v) => (Number.isFinite(v) ? v : null));
    return [Array.from(freqs), ...spec.lines.map((l) => clean(l.values))] as uPlot.AlignedData;
  }

  const legendHeight = (el: HTMLDivElement) => el.querySelector<HTMLElement>(".u-legend")?.offsetHeight ?? 20;
  const plotHeight = (el: HTMLDivElement) => Math.max(80, el.clientHeight - legendHeight(el) - 4);
  const signature = (spec: Spec) => JSON.stringify([spec.title, spec.lines.map((l) => [l.label, l.color, l.dash, l.width]), colors]);

  /** Sizes `u` to `el`, once its legend has been laid out at the cell's width. */
  const fit = (u: uPlot | null | undefined, el: HTMLDivElement | null) => el && u?.setSize({ width: el.clientWidth, height: plotHeight(el) });

  /** Draws a new chart into the plot box of `el`. */
  function create(opts: uPlot.Options, d: uPlot.AlignedData, el: HTMLDivElement): uPlot {
    const target = el.querySelector<HTMLElement>(".plot")!;
    target.replaceChildren();
    return new uPlot(opts, d, target);
  }

  function update() {
    if (!charts || !cells.length) return;
    const freqs = charts.freqs;
    specs(charts).forEach((spec, i) => {
      current[i] = { spec, freqs };
      const sig = signature(spec);
      if (plots[i] && signatures[i] === sig) return plots[i]!.setData(data(spec, freqs));
      plots[i]?.destroy();
      const range = () => current[i].spec.range(current[i].spec.lines);
      const u = (plots[i] = create(options(spec, cells[i], () => whole(current[i].freqs), range), data(spec, freqs), cells[i]));
      u.over.addEventListener("dblclick", () => open(i));
      signatures[i] = sig;
      requestAnimationFrame(() => fit(plots[i], cells[i]));
    });
  }

  /** The full-screen chart's frequency range: the zoom, kept inside the current frequency range. */
  function bigX(): [number, number] {
    const all = whole(shown!.freqs);
    return (zoom.x && clampX(zoom.x, all)) ?? all;
  }

  /** Its level range: the zoom, or the chart's own range over the frequencies on screen. */
  const bigY = (): [number, number] => zoom.y ?? shown!.spec.range(within(shown!.spec.lines, shown!.freqs, bigX()));

  /** Draws the full-screen chart: anew when it opens or its lines change, else with the new data. */
  function updateBig() {
    if (focus === null || !bigCell || !charts) return;
    const spec = specs(charts)[focus];
    shown = { spec, freqs: charts.freqs };
    const sig = signature(spec);
    if (big && bigSignature === sig) return big.setData(data(spec, shown.freqs));
    big?.destroy();
    const opts: uPlot.Options = {
      ...options(spec, bigCell, bigX, bigY),
      cursor: { drag: { x: true, y: true, uni: 30, dist: 5, setScale: false }, points: { size: 7 } },
      hooks: { setSelect: [boxZoom] },
    };
    const u = (big = create(opts, data(spec, shown.freqs), bigCell));
    u.over.addEventListener("wheel", (e) => wheelZoom(u, e), { passive: false });
    u.over.addEventListener("pointerdown", (e) => pan(u, e));
    u.over.addEventListener("contextmenu", (e) => e.preventDefault());
    u.over.addEventListener("dblclick", fitAll);
    bigSignature = sig;
    requestAnimationFrame(() => fit(big, bigCell));
  }

  /** Redraws the full-screen chart at the zoom: setting x re-ranges both scales through `bigX` and `bigY`. */
  function apply() {
    if (!big) return;
    const [min, max] = bigX();
    big.setScale("x", { min, max });
  }

  function fitAll() {
    zoom.x = zoom.y = null;
    apply();
  }

  /** Zooms to the box dragged in `u`; a drag along one axis zooms that axis only. */
  function boxZoom(u: uPlot) {
    const { left, top, width, height } = u.select;
    u.setSelect({ left: 0, top: 0, width: 0, height: 0 }, false);
    if (left > 0 || width < u.over.clientWidth - 1)
      zoom.x = clampX([u.posToVal(left, "x"), u.posToVal(left + width, "x")], whole(shown!.freqs));
    if (top > 0 || height < u.over.clientHeight - 1) zoom.y = [u.posToVal(top + height, "y"), u.posToVal(top, "y")];
    apply();
  }

  /** Zooms `u` around the pointer: the frequency axis, or the level axis with Shift. */
  function wheelZoom(u: uPlot, e: WheelEvent) {
    e.preventDefault();
    const px = (e.deltaY || e.deltaX) * (e.deltaMode === 1 ? 33 : e.deltaMode === 2 ? 400 : 1);
    const k = Math.exp(Math.max(-300, Math.min(300, px)) * 0.0015);
    const box = u.over.getBoundingClientRect();
    if (e.shiftKey) {
      const [lo, hi] = [u.scales.y.min!, u.scales.y.max!];
      const c = u.posToVal(e.clientY - box.top, "y");
      zoom.y = [c - (c - lo) * k, c + (hi - c) * k];
    } else {
      const [lo, hi] = bigX().map(Math.log10);
      const c = Math.log10(u.posToVal(e.clientX - box.left, "x"));
      zoom.x = clampX([10 ** (c - (c - lo) * k), 10 ** (c + (hi - c) * k)], whole(shown!.freqs));
    }
    apply();
  }

  /** Pans `u` while the right button is held, along each axis that is zoomed. */
  function pan(u: uPlot, down: PointerEvent) {
    if (down.button !== 2) return;
    const x0 = bigX();
    const y0 = [u.scales.y.min!, u.scales.y.max!];
    const { clientWidth: w, clientHeight: h } = u.over;
    const move = (e: PointerEvent) => {
      const f = 10 ** ((-(e.clientX - down.clientX) / w) * Math.log10(x0[1] / x0[0]));
      const dy = ((e.clientY - down.clientY) / h) * (y0[1] - y0[0]);
      if (zoom.x) zoom.x = clampX([x0[0] * f, x0[1] * f], whole(shown!.freqs));
      if (zoom.y) zoom.y = [y0[0] + dy, y0[1] + dy];
      apply();
    };
    u.over.setPointerCapture(down.pointerId);
    u.over.addEventListener("pointermove", move);
    u.over.addEventListener("lostpointercapture", () => u.over.removeEventListener("pointermove", move), { once: true });
  }

  function open(i: number) {
    zoom.x = zoom.y = null;
    focus = i;
  }

  function closeOnEscape(e: KeyboardEvent) {
    if (e.key === "Escape" && focus !== null && !document.querySelector("dialog[open]")) focus = null;
  }

  $effect(update);
  $effect(updateBig);

  /** Keeps the full-screen chart sized to its cell, and drops it when it closes. */
  $effect(() => {
    const el = bigCell;
    if (!el) return;
    const ro = new ResizeObserver(() => fit(big, el));
    ro.observe(el);
    return () => {
      ro.disconnect();
      big?.destroy();
      big = null;
    };
  });

  onMount(() => {
    const media = matchMedia("(prefers-color-scheme: dark)");
    const theme = () => (colors = readColors());
    media.addEventListener("change", theme);
    const ro = new ResizeObserver(() => cells.forEach((el, i) => fit(plots[i], el)));
    cells.forEach((el) => ro.observe(el));
    return () => {
      media.removeEventListener("change", theme);
      ro.disconnect();
      plots.forEach((p) => p?.destroy());
    };
  });

  const titles = $derived(charts ? specs(charts).map((s) => [s.title, s.help]) : []);
</script>

<svelte:window onkeydown={closeOnEscape} />

<div class="grid">
  {#each { length: 8 } as _, i (i)}
    <figure class="panel">
      <figcaption>
        <span class="title" title={titles[i]?.[1]}>{titles[i]?.[0] ?? ""}</span>
        <button class="icon" onclick={() => open(i)} title="Full screen, to zoom and pan (or double-click the chart)" aria-label="Full screen">
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 6V2h4M10 2h4v4M14 10v4h-4M6 14H2v-4" /></svg>
        </button>
      </figcaption>
      <div class="cell" bind:this={cells[i]}><div class="plot"></div></div>
    </figure>
  {/each}
</div>

{#if focus !== null}
  <figure class="panel full">
    <figcaption>
      <span class="title" title={titles[focus]?.[1]}>{titles[focus]?.[0] ?? ""}</span>
      <span class="hint">Drag: zoom to a box · Wheel: zoom the frequency · Shift+wheel: zoom the level · Right-drag: pan · Double-click: fit</span>
      <button onclick={fitAll} title="Show everything (double-click)">Fit</button>
      <button onclick={() => (focus = null)} title="Back to all charts (Esc)">Close</button>
    </figcaption>
    <div class="cell" bind:this={bigCell}><div class="plot"></div></div>
  </figure>
{/if}

<style>
  .grid { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); grid-template-rows: repeat(2, minmax(0, 1fr)); gap: 8px; height: 100%; min-height: 0; }
  figure { margin: 0; padding: 6px 8px 4px; display: flex; flex-direction: column; min-height: 0; min-width: 0; }
  figcaption { display: flex; align-items: center; gap: 8px; font-size: 12px; font-weight: 600; color: var(--ink); margin-bottom: 2px; }
  .title { cursor: help; }
  .icon { margin: -2px -4px -2px auto; padding: 2px; border-color: transparent; background: none; color: var(--ink-2); display: grid; }
  .icon svg { width: 13px; height: 13px; fill: none; stroke: currentColor; stroke-width: 1.5; }
  .full { position: absolute; inset: 10px; z-index: 10; padding: 10px 12px; background: var(--surface); box-shadow: 0 4px 24px rgba(0, 0, 0, 0.18); }
  .full figcaption { font-size: 13px; margin-bottom: 6px; }
  .hint { margin-left: auto; font-size: 11px; font-weight: 400; color: var(--ink-2); }
  .cell { flex: 1; min-height: 0; position: relative; }
  .plot { position: absolute; inset: 0; overflow: hidden; }
  .plot :global(.uplot) { width: 100%; }
</style>
