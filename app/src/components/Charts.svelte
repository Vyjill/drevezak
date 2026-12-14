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
        range: (lines) => fromTop(50, 8)([{ ...lines[0], values: minLimit(c) }]),
      },
    ];
  }

  /** Formats log-axis ticks: only 1, 2 and 5 × 10ⁿ get a label. */
  function logTicks(_: uPlot, splits: number[]) {
    return splits.map((v) => {
      const m = Math.round(v / 10 ** Math.floor(Math.log10(v) + 1e-9));
      return [1, 2, 5].includes(m) ? (v >= 1000 ? `${v / 1000}k` : `${v}`) : "";
    });
  }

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

  function options(i: number, spec: Spec, el: HTMLDivElement): uPlot.Options {
    const axis = { stroke: colors.ink2, grid: { stroke: colors.grid, width: 1 }, ticks: { stroke: colors.axis, width: 1 }, font: "11px system-ui, sans-serif", size: 34 };
    return {
      width: el.clientWidth,
      height: plotHeight(el),
      cursor: { sync: { key: "drevezak" }, drag: { x: false, y: false }, points: { size: 7 } },
      legend: { live: true },
      scales: {
        x: { distr: 3, log: 10, range: () => [current[i].freqs[0], current[i].freqs[current[i].freqs.length - 1]] },
        y: { range: () => current[i].spec.range(current[i].spec.lines) },
      },
      axes: [
        { ...axis, values: logTicks, size: 24 },
        { ...axis, size: 40 },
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

  /** Sizes chart `i` to its cell, once its legend has been laid out at the cell's width. */
  function fit(i: number) {
    const el = cells[i];
    plots[i]?.setSize({ width: el.clientWidth, height: plotHeight(el) });
  }

  const legendHeight = (el: HTMLDivElement) => el.querySelector<HTMLElement>(".u-legend")?.offsetHeight ?? 20;
  const plotHeight = (el: HTMLDivElement) => Math.max(80, el.clientHeight - legendHeight(el) - 4);

  function update() {
    if (!charts || !cells.length) return;
    const freqs = charts.freqs;
    specs(charts).forEach((spec, i) => {
      current[i] = { spec, freqs };
      const el = cells[i];
      const sig = JSON.stringify([spec.lines.map((l) => [l.label, l.color, l.dash, l.width]), colors]);
      if (plots[i] && signatures[i] === sig) {
        plots[i]!.setData(data(spec, freqs));
        return;
      }
      plots[i]?.destroy();
      const target = el.querySelector<HTMLElement>(".plot")!;
      target.replaceChildren();
      plots[i] = new uPlot(options(i, spec, el), data(spec, freqs), target);
      signatures[i] = sig;
      requestAnimationFrame(() => fit(i));
    });
  }

  $effect(update);

  onMount(() => {
    const media = matchMedia("(prefers-color-scheme: dark)");
    const theme = () => (colors = readColors());
    media.addEventListener("change", theme);
    const ro = new ResizeObserver(() => cells.forEach((_, i) => fit(i)));
    cells.forEach((el) => ro.observe(el));
    return () => {
      media.removeEventListener("change", theme);
      ro.disconnect();
      plots.forEach((p) => p?.destroy());
    };
  });

  const titles = $derived(charts ? specs(charts).map((s) => [s.title, s.help]) : []);
</script>

<div class="grid">
  {#each { length: 8 } as _, i (i)}
    <figure class="panel">
      <figcaption title={titles[i]?.[1]}>{titles[i]?.[0] ?? ""}</figcaption>
      <div class="cell" bind:this={cells[i]}><div class="plot"></div></div>
    </figure>
  {/each}
</div>

<style>
  .grid { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); grid-template-rows: repeat(2, minmax(0, 1fr)); gap: 8px; height: 100%; min-height: 0; }
  figure { margin: 0; padding: 6px 8px 4px; display: flex; flex-direction: column; min-height: 0; min-width: 0; }
  figcaption { font-size: 12px; font-weight: 600; color: var(--ink); margin-bottom: 2px; cursor: help; }
  .cell { flex: 1; min-height: 0; position: relative; }
  .plot { position: absolute; inset: 0; overflow: hidden; }
  .plot :global(.uplot) { width: 100%; }
</style>
