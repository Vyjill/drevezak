// What the response charts show: one `Spec` per chart, its lines, level range and markers.
// The Cabinet tab's eight charts and the Stack tab's mic charts; `Charts.svelte` draws them.
import type { Charts, StackResponse } from "./solver";

/** The theme's chart colours, read from the CSS tokens. */
export interface Colors {
  series: string[];
  ordinal: string[];
  ink: string;
  ink2: string;
  grid: string;
  axis: string;
  critical: string;
  surface: string;
}

export interface Line {
  label: string;
  values: ArrayLike<number>;
  color: string;
  width?: number;
  dash?: number[];
}

export interface Spec {
  title: string;
  help: string;
  lines: Line[];
  range: (lines: Line[]) => [number, number];
  /** A level drawn as a dashed horizontal line. */
  limit?: { value: number; label: string };
  /** A frequency drawn as a dashed vertical line. */
  mark?: { value: number; label: string };
  /** Whether the display's smoothing applies to its lines: levels, phases, group delays. */
  smoothable?: boolean;
}

/** What smooths curves over the chart's frequencies (`smoother` in lib/display). */
export interface Smoother {
  /** Returns level `db` smoothed. */
  level(db: ArrayLike<number>): ArrayLike<number>;
  /** Returns phase `phase` smoothed, and its group delay: `delay`, unsmoothed. */
  phase(phase: ArrayLike<number>, delay: ArrayLike<number>, unwrapped?: ArrayLike<number>): { phase: ArrayLike<number>; groupDelay: ArrayLike<number> };
}

/** The smoother that changes nothing. */
export const unchanged: Smoother = { level: (db) => db, phase: (phase, groupDelay) => ({ phase, groupDelay }) };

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

const PORT_VELOCITY_LIMIT = 17;
const OVERLAY_COUNTS = [1, 2, 4, 8];

export const finite = (a: ArrayLike<number>): number[] => Array.from(a).filter(Number.isFinite);

/** Returns [lo, hi] spanning `span` below the highest point, rounded up to 5. */
export const fromTop = (span: number, pad: number) => (lines: Line[]): [number, number] => {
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

/**
 * Returns the Cabinet tab's eight charts of `c`, none if null. Series colours follow the
 * categorical slots: 1 the whole cabinet, 2–3 its outlets, 4–8 the `snapshots` (dashed); the
 * 1/2/4/8-cabinet `overlay` is a gray ordinal ramp. `xmax` (mm) marks the excursion chart.
 * `smoothed` applies to every line of the SPL, power, phase and group delay charts.
 */
export const cabinetSpecs =
  (c: Charts | null, xmax: number, overlay: Overlay | null, snapshots: SnapshotCurves[], smoothed: Smoother = unchanged) =>
  (colors: Colors): Spec[] => {
    if (!c) return [];
    const s = colors.series;
    const outlets = c.outlets.length > 1 ? c.outlets : [];
    const vents = c.outlets.filter((o) => o.name !== "cone");
    const snap = (pick: (c: Charts, k: number) => ArrayLike<number>): Line[] =>
      snapshots.map((x, k) => ({ label: `${x.name}`, values: pick(x.charts, k), color: s[x.slot], width: 1.5, dash: [6, 4] }));
    const phase = smoothed.phase(c.phase, c.groupDelay);
    const snapPhases = snapshots.map(({ charts: x }) => smoothed.phase(x.phase, x.groupDelay));
    const minLimit = (c: Charts) => c.xmaxLimit.map((v, i) => Math.min(v, c.thermalLimit[i]));
    return [
      {
        title: "SPL at 1 m (dB)",
        help: "Coupled array on rigid ground. The centred ground mic 10 m ahead is normalized to 1 m (+20 dB).",
        lines: [
          { label: "combined", values: smoothed.level(c.spl), color: s[0] },
          ...outlets.map((o, i) => ({ label: o.name, values: smoothed.level(o.spl), color: s[i + 1], width: 1.5 })),
          ...(overlay?.spl.map((v, i) => ({ label: `${OVERLAY_COUNTS[i]} cab.`, values: smoothed.level(v), color: colors.ordinal[i], width: 1.25 })) ?? []),
          ...snap((x) => smoothed.level(x.spl)),
        ],
        range: fromTop(60, 5),
        smoothable: true,
      },
      {
        title: "Acoustic power (dB, as SPL at 1 m)",
        help: "Power radiated by each outlet, as the SPL it would give at 1 m in half-space.",
        lines: [
          { label: "combined", values: smoothed.level(c.power), color: s[0] },
          ...outlets.map((o, i) => ({ label: o.name, values: smoothed.level(o.power), color: s[i + 1], width: 1.5 })),
          ...snap((x) => smoothed.level(x.power)),
        ],
        range: fromTop(60, 5),
        smoothable: true,
      },
      {
        title: "Phase (°)",
        help: "Phase of the combined pressure.",
        lines: [{ label: "phase", values: phase.phase, color: s[0] }, ...snap((_, k) => snapPhases[k].phase)],
        range: () => [-180, 180],
        smoothable: true,
      },
      {
        title: "Group delay (ms)",
        help: "Group delay of the combined pressure. Spikes at deep nulls are clipped.",
        lines: [{ label: "group delay", values: phase.groupDelay, color: s[0] }, ...snap((_, k) => snapPhases[k].groupDelay)],
        range: robust(true),
        smoothable: true,
      },
      {
        title: "First cabinet impedance (Ω)",
        help: "Load seen by the first cabinet’s amplifier. Other cabinets can differ under coupling.",
        lines: [{ label: "|Z|", values: c.impedance, color: s[0] }, ...snap((x) => x.impedance)],
        range: upTo(10),
      },
      {
        title: "Cone excursion (mm peak)",
        help: "Largest excursion across the packed cabinets. The red line is Xmax.",
        lines: [{ label: "excursion", values: c.excursion[0], color: s[0] }, ...snap((x) => x.excursion[0])],
        range: () => [0, Math.max(12, 2 * xmax)],
        limit: { value: xmax, label: "Xmax" },
      },
      {
        title: "Air velocity in the vents (m/s rms)",
        help: "Highest mean velocity for each vent across the array. Above about 17 m/s, port noise and compression set in.",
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
          ...snap(minLimit),
        ],
        range: ([xm, th]) => fromTop(50, 8)([{ ...xm, values: Array.from(xm.values, (v, k) => Math.min(v, th.values[k])) }]),
      },
    ];
  };

/**
 * Returns the Stack tab's three charts of response `r`, one line per mic of `mics`, in the
 * mic's colour slot (1–8); none if null. `mark` (Hz) is the map's frequency, marked on each.
 * `smoothed` applies to every chart.
 */
export const micSpecs =
  (r: StackResponse | null, mics: { name: string; slot: number }[], mark: number, smoothed: Smoother = unchanged) =>
  (colors: Colors): Spec[] => {
    if (!r || r.points.length !== mics.length) return [];
    const lines = (pick: (k: number) => ArrayLike<number>): Line[] =>
      mics.map((m, k) => ({ label: m.name, values: pick(k), color: colors.series[m.slot - 1] }));
    const at = { value: mark, label: "map" };
    const phases = r.points.map((p) => smoothed.phase(p.phase, p.groupDelay, p.unwrapped));
    return [
      {
        title: "SPL at the mics (dB)",
        help: "Sound pressure at each mic: every opening of every cabinet as a point source, with the map's ground.",
        lines: lines((k) => smoothed.level(r.points[k].spl)),
        range: fromTop(60, 5),
        mark: at,
        smoothable: true,
      },
      {
        title: "Phase (°)",
        help: "Phase of the pressure at each mic, less the time sound takes from the nearest opening, as a measurement's delay compensation does.",
        lines: lines((k) => phases[k].phase),
        range: () => [-180, 180],
        mark: at,
        smoothable: true,
      },
      {
        title: "Group delay (ms)",
        help: "Group delay at each mic, less the time sound takes from the nearest opening. Spikes at deep nulls are clipped.",
        lines: lines((k) => phases[k].groupDelay),
        range: robust(true),
        mark: at,
        smoothable: true,
      },
    ];
  };


/** Loaded curves of the selected placement. A muted cabinet has no drive impedance. */
export const loadSpecs = (cabinet: StackResponse["cabinets"][number]) => (colors: Colors): Spec[] => {
  const specs: Spec[] = [{
    title: "Cone excursion (mm peak)",
    help: "Each driver element in this cabinet, including motion induced by neighbouring cabinets.",
    lines: cabinet.excursion.map((values, i) => ({ label: `Driver ${i + 1}`, values, color: colors.series[i % colors.series.length] })),
    range: upTo(12),
  }];
  if (cabinet.impedance) specs.push({
    title: "Impedance (Ω)",
    help: "Drive voltage divided by total voice-coil current in this cabinet, including mutual loading.",
    lines: [{ label: "|Z|", values: cabinet.impedance, color: colors.series[0] }],
    range: upTo(10),
  });
  return specs;
};
