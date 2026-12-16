// The stack: cabinets of one or more designs, placed side by side and on top of each other,
// and the settings of the sound field around them. Saved in the project. Geometry here is
// layout only (snapping, gaps); every acoustic number comes from the solver.
import type { SolverInput } from "./project";
import type { FieldMap, FieldPlane, Filter, Ground, Placement, RoomBox, StackCabinet } from "./solver";

/** A design the stack places: a copy of a cabinet project, or (no `input`) the current one. */
export interface StackDesign {
  name: string;
  /** Categorical colour slot (1–8), fixed for the design's life. */
  slot: number;
  input?: SolverInput;
}

/** A placed cabinet; `id` keeps the selection across undo and reordering. */
export interface StackItem extends Placement {
  id: number;
}

/**
 * The map: frequency (Hz), plane height (m), and where the stack plays: over a rigid ground,
 * in free field, or in `room`. In the open, the map reaches `range` (m) in front.
 */
export interface FieldSettings {
  frequency: number;
  height: number;
  ground: "rigid" | "none" | "room";
  range: number;
  room: RoomBox;
}

/** A hall around a stack at the origin: hard floor, fairly hard walls and ceiling. */
export const newRoom = (): RoomBox => ({
  x: [-8, 8],
  z: [-2, 18],
  height: 6,
  rotation: 0,
  absorption: { floor: 0.02, ceiling: 0.15, left: 0.15, right: 0.15, front: 0.15, back: 0.15 },
});

/** The smallest and largest room sides (m) the panel takes. */
export const ROOM_SIDES = [1, 300] as const;

/** Returns where field settings `f` have the stack play, as the solver takes it. */
export const surroundings = (f: FieldSettings): Ground => (f.ground === "room" ? f.room : f.ground);

/** Returns the room of field settings `f`, or null in the open. */
export const roomOf = (f: FieldSettings): RoomBox | null => (f.ground === "room" ? f.room : null);

/** Returns the cosine and sine of `room`'s rotation. */
const turn = (room: RoomBox): [number, number] => {
  const a = ((room.rotation ?? 0) * Math.PI) / 180;
  return [Math.cos(a), Math.sin(a)];
};

/** Returns point (`x`, `z`) of the stack frame in `room`'s own frame. */
export function inRoom(room: RoomBox, x: number, z: number): [number, number] {
  const [c, s] = turn(room);
  return [c * x + s * z, c * z - s * x];
}

/** Returns point (`u`, `w`) of `room`'s own frame in the stack frame. */
export function fromRoom(room: RoomBox, u: number, w: number): [number, number] {
  const [c, s] = turn(room);
  return [c * u - s * w, s * u + c * w];
}

/** Returns the corners of `room` seen from above, in the stack frame: front left, then clockwise. */
export const roomCorners = (room: RoomBox): [number, number][] =>
  [
    [room.x[0], room.z[0]],
    [room.x[1], room.z[0]],
    [room.x[1], room.z[1]],
    [room.x[0], room.z[1]],
  ].map(([u, w]) => fromRoom(room, u, w));

/** Returns whether point (`x`, `y`, `z`) of the stack frame is in `room`, walls included; always without a room. */
export function holds(room: RoomBox | null, x: number, y: number, z: number): boolean {
  if (!room) return true;
  const [u, w] = inRoom(room, x, z);
  const e = 1e-6;
  return u >= room.x[0] - e && u <= room.x[1] + e && w >= room.z[0] - e && w <= room.z[1] + e && y >= -e && y <= room.height + e;
}

/** Returns (`x`, `z`) moved inside `room`, at least `margin` (m) from its walls; unchanged without a room. */
export function intoRoom(room: RoomBox | null, x: number, z: number, margin = 0.3): [number, number] {
  if (!room) return [x, z];
  const fit = (v: number, [lo, hi]: [number, number]) => Math.min(Math.max(v, lo + margin), hi - margin);
  const [u, w] = inRoom(room, x, z);
  return fromRoom(room, fit(u, room.x), fit(w, room.z));
}

/** Returns `room` moved by (`dx`, `dz`) in the stack frame, walls rounded to the millimetre. */
export function moveRoom(room: RoomBox, dx: number, dz: number): RoomBox {
  const [du, dw] = inRoom(room, dx, dz);
  const mm = (v: number) => Math.round(v * 1000) / 1000;
  return { ...room, x: [mm(room.x[0] + du), mm(room.x[1] + du)], z: [mm(room.z[0] + dw), mm(room.z[1] + dw)] };
}

/**
 * Returns `room` turned to `rotation` (°, clockwise seen from above) about point (`px`, `pz`)
 * of the stack frame, which keeps its place in the room: the stack turns, not moves.
 */
export function turnRoom(room: RoomBox, rotation: number, px: number, pz: number): RoomBox {
  const [u0, w0] = inRoom(room, px, pz);
  const within = (((rotation % 360) + 540) % 360) - 180;
  const turned = { ...room, rotation: Math.round(within * 10) / 10 };
  const [u1, w1] = inRoom(turned, px, pz);
  return moveRoom(turned, ...fromRoom(turned, u1 - u0, w1 - w0));
}

/** Returns where `room` crosses the stack's front line (Z = 0): from X0 to X1, or null if it does not. */
export function frontLine(room: RoomBox): [number, number] | null {
  // X·(c, −s) must lie within the walls: one interval per axis
  const [c, s] = turn(room);
  let [lo, hi] = [-Infinity, Infinity];
  for (const [k, [a, b]] of [
    [c, room.x],
    [-s, room.z],
  ] as const) {
    if (Math.abs(k) < 1e-12) {
      if (a > 0 || b < 0) return null;
      continue;
    }
    const [p, q] = [a / k, b / k].sort((m, n) => m - n);
    [lo, hi] = [Math.max(lo, p), Math.min(hi, q)];
  }
  return lo < hi ? [lo, hi] : null;
}

/**
 * A measuring point, in the stack's frame (m): `x` across, `z` forward of the front line, at
 * the map's plane height. `slot` (1–8) is its colour and its name, M1 to M8.
 */
export interface Mic {
  slot: number;
  x: number;
  z: number;
}

export interface Stack {
  designs: StackDesign[];
  cabinets: StackItem[];
  field: FieldSettings;
  mics: Mic[];
}

export const FIELD_LIMITS = {
  frequency: [10, 1000],
  height: [0, 10],
  range: [5, 200],
} as const;

export function newStack(): Stack {
  return {
    designs: [{ name: "Current design", slot: 1 }],
    cabinets: [],
    field: { frequency: 63, height: 1.2, ground: "rigid", range: 30, room: newRoom() },
    mics: [],
  };
}

/** Returns where the cabinets of `s` are, as the solver takes them. */
export const placements = (s: Stack): Placement[] =>
  s.cabinets.map(({ design, x, y, setback, reversed, rotation, highpass, lowpass, muted }) => ({ design, x, y, setback, reversed, rotation, highpass, lowpass, muted: muted ?? false }));

/** The filter slopes the panel offers: Linkwitz–Riley first, the usual crossover. */
export const FILTERS: Pick<Filter, "kind" | "order">[] = [
  ...[2, 4, 6, 8].map((order) => ({ kind: "linkwitz-riley" as const, order })),
  ...[1, 2, 3, 4, 6, 8].map((order) => ({ kind: "butterworth" as const, order })),
];

/** Returns the short name of filter `f`'s family and slope: LR24, BW12. */
export const filterName = (f: Pick<Filter, "kind" | "order">): string => `${f.kind === "butterworth" ? "BW" : "LR"}${6 * f.order}`;

/** The corner (Hz) a cabinet's high- and low-pass start at when switched on. */
export const FILTER_START = { highpass: 30, lowpass: 100 };

/**
 * Returns what cabinet `c` passes, short: "30–100 Hz", "HP 30 Hz" or "LP 100 Hz"; "" without
 * filters.
 */
export function passband(c: Placement): string {
  const [hp, lp] = [c.highpass?.frequency, c.lowpass?.frequency];
  return hp && lp ? `${hp}–${lp} Hz` : hp ? `HP ${hp} Hz` : lp ? `LP ${lp} Hz` : "";
}

/** Returns cabinet `c`'s filters in words, as "HP LR24 30 Hz · LP BW12 100 Hz"; "" without any. */
export const filtersNote = (c: Placement): string =>
  [c.highpass && `HP ${filterName(c.highpass)} ${c.highpass.frequency} Hz`, c.lowpass && `LP ${filterName(c.lowpass)} ${c.lowpass.frequency} Hz`]
    .filter(Boolean)
    .join(" · ");

/** Returns the name of mic `m`. */
export const micName = (m: Mic): string => `M${m.slot}`;

/**
 * Returns a new mic for stack `s`, around the centre `cx` (m) of the cabinets: 10 m away (less
 * if the map's range is short), 30° further round for each colour slot, so M1 is on axis and
 * M7 behind.
 */
export function newMic(s: Stack, cx: number): Mic {
  const slot = freeSlot(s.mics);
  const room = roomOf(s.field);
  const r = Math.min(10, room ? (room.z[1] - room.z[0]) / 2 : s.field.range / 2);
  const a = ((slot - 1) * Math.PI) / 6;
  const [x, z] = intoRoom(room, cx + r * Math.sin(a), r * Math.cos(a), 0.5);
  return { slot, x: micro(Math.round(x * 10) / 10), z: micro(Math.round(z * 10) / 10) };
}

/** Returns the solver input of each of `designs`, the live one taken from `current`. */
export const designInputs = (designs: StackDesign[], current: SolverInput): SolverInput[] =>
  designs.map((d) => d.input ?? current);

/** Returns the first colour slot none of `items` uses, or 8 when all are taken. */
export const freeSlot = (items: { slot: number }[]): number =>
  [1, 2, 3, 4, 5, 6, 7, 8].find((k) => !items.some((d) => d.slot === k)) ?? 8;

/** A cabinet's outer box in the stack's frame, in metres: X across, Y up, Z forward. */
export interface Box {
  x0: number;
  y0: number;
  z0: number;
  x1: number;
  y1: number;
  z1: number;
}

/** Returns the quarter turns of `c`, 0 to 3. */
const quarters = (c: Placement): number => (((c.rotation ?? 0) % 4) + 4) % 4;

/** Returns the outer size of cabinet `c` of outer size `size` as placed: on its side, width and height swap. */
export const turned = (c: Placement, size: number[]): number[] => (quarters(c) % 2 ? [size[1], size[0], size[2]] : size);

/** Returns the box of cabinet `c` of outer size `size`. */
export function box(c: Placement, size: number[]): Box {
  const [w, h, d] = turned(c, size);
  return { x0: c.x, y0: c.y, z0: -c.setback - d, x1: c.x + w, y1: c.y + h, z1: -c.setback };
}

/**
 * Returns cabinet-frame point `p` of cabinet `c`, of outer size `size`, in the stack frame:
 * turned round if reversed, then rotated clockwise as seen from the front. Mirrors
 * `Placement::place` in drevezak-cabinets, which the map uses.
 */
export function place(c: Placement, size: number[], p: number[]): [number, number, number] {
  const [w, h, d] = size;
  let [u, v, z] = c.reversed ? [w - p[0], p[1], -d - p[2]] : p;
  [u, v] = [[u, v], [v, w - u], [w - u, h - v], [h - v, u]][quarters(c)];
  return [c.x + u, c.y + v, -c.setback + z];
}

/**
 * Returns cabinet `c`, of outer size `size`, turned to `rotation` quarter turns: its centre
 * across and its bottom stay where they were, so it stays on what it stands on.
 */
export function rotate<C extends Placement>(c: C, size: number[], rotation: number): C {
  const r = ((rotation % 4) + 4) % 4;
  const centre = c.x + turned(c, size)[0] / 2;
  return { ...c, rotation: r, x: micro(centre - turned({ ...c, rotation: r }, size)[0] / 2) };
}

const overlap = (a0: number, a1: number, b0: number, b1: number) => Math.min(a1, b1) - Math.max(a0, b0) > 1e-6;
/** Returns whether `a` and `b` share some depth: one is not wholly behind the other. */
const level = (a: Box, b: Box) => overlap(a.z0, a.z1, b.z0, b.z1);

/** Returns whether `a` and `b` overlap by more than a micrometre each way. */
export const collide = (a: Box, b: Box): boolean =>
  overlap(a.x0, a.x1, b.x0, b.x1) && overlap(a.y0, a.y1, b.y0, b.y1) && level(a, b);

/**
 * Returns the move (dx, dy) that snaps `b` to the ground, or flush against or aligned with an
 * edge of `others` as seen from the front, whatever their depth, each axis independently, if
 * an edge is within `reach` (m). The nearest edge wins; an axis with none in reach does not
 * move.
 */
export function snap(b: Box, others: Box[], reach: number): [number, number] {
  const nearest = (moves: number[]) =>
    moves.filter((m) => Math.abs(m) <= reach).reduce<number | null>((best, m) => (best === null || Math.abs(m) < Math.abs(best) ? m : best), null) ?? 0;
  const xs: number[] = [];
  const ys: number[] = [-b.y0];
  for (const o of others) {
    xs.push(o.x1 - b.x0, o.x0 - b.x1, o.x0 - b.x0, o.x1 - b.x1);
    ys.push(o.y1 - b.y0, o.y0 - b.y1, o.y0 - b.y0, o.y1 - b.y1);
  }
  return [nearest(xs), nearest(ys)];
}

/** The free space around a cabinet, in metres; null where nothing is on that side. */
export interface Gaps {
  left: number | null;
  right: number | null;
  /** Down to the cabinet below, or to the ground. */
  below: number;
}

/** Returns the gaps between `b` and the nearest of `others` on each side, at the same depth. */
export function gaps(b: Box, others: Box[]): Gaps {
  const near = others.filter((o) => level(o, b));
  const beside = near.filter((o) => overlap(o.y0, o.y1, b.y0, b.y1));
  const left = beside.filter((o) => o.x1 <= b.x0 + 1e-6).map((o) => b.x0 - o.x1);
  const right = beside.filter((o) => o.x0 >= b.x1 - 1e-6).map((o) => o.x0 - b.x1);
  const under = near.filter((o) => overlap(o.x0, o.x1, b.x0, b.x1) && o.y1 <= b.y0 + 1e-6).map((o) => b.y0 - o.y1);
  const min = (v: number[]) => (v.length ? Math.max(0, Math.min(...v)) : null);
  return { left: min(left), right: min(right), below: min(under) ?? b.y0 };
}

/** Returns where the next cabinet goes on the ground: right of those on it, or at 0. */
export const nextOnGround = (boxes: Box[]): number => Math.max(0, ...boxes.filter((b) => b.y0 < 1e-6).map((b) => b.x1));

/** Rounds `v` (m) to the micrometre: flush faces stay flush (see `collide`), files stay tidy. */
export const micro = (v: number): number => Math.round(v * 1e6) / 1e6;

/** A map as the Stack tab shows it: the plane it was computed on, the result, and the view (stack frame, m) and room it was asked for. */
export interface ShownMap {
  plane: FieldPlane;
  map: FieldMap;
  view: { x: [number, number]; z: [number, number] };
  room: RoomBox | null;
}

/**
 * The map's colours, by 3 dB band from the loudest, then the colour below the last band:
 * Moreland's cool-warm map, red for loud through light gray to blue for quiet, sampled at
 * equal perceptual steps (OKLab ΔE ≈ 8 between bands). Both ends are dark, so it suits light
 * and dark pages alike.
 */
export const BAND_COLOURS = ["#b40426", "#ca3c37", "#dd5f4c", "#ed8165", "#f6a384", "#f5c3ac", "#ddddde", "#b7cffa", "#96b8ff", "#7b9ef8", "#6282ea", "#4d67d7", "#3b4cc0"];
export const BAND_DB = 3;
export const BANDS = BAND_COLOURS.length - 1;

/** The frequencies the map's colour scale holds over: the map's range, by sixths of an octave. */
export const SCALE_FREQUENCIES: number[] = (() => {
  const [lo, hi] = FIELD_LIMITS.frequency;
  return Array.from({ length: Math.ceil(6 * Math.log2(hi / lo)) + 1 }, (_, k) => Math.min(hi, lo * 2 ** (k / 6)));
})();

/**
 * Returns the openings of cabinets `placed` of `shapes`, in the stack frame (m). Muted
 * cabinets' too: coupled, they still move.
 */
export const openingsOf = (placed: Placement[], shapes: StackCabinet[]): [number, number, number][] =>
  placed.flatMap((c) => shapes[c.design]?.openings.map((o) => place(c, shapes[c.design].size, o.at)) ?? []);

/**
 * Returns the heights (m) the map's colour scale is sampled at, for openings `at`: each
 * opening's, by 5 cm, and the ground's unless `ground` is free field. At most `most`, spread
 * from the lowest to the highest.
 */
export function scaleHeights(at: [number, number, number][], ground: FieldSettings["ground"], most = 6): number[] {
  const hs = [...new Set([...at.map((p) => Math.round(p[1] * 20) / 20), ...(ground === "none" ? [] : [0])])].sort((a, b) => a - b);
  if (hs.length <= most) return hs;
  return Array.from({ length: most }, (_, k) => hs[Math.round((k * (hs.length - 1)) / (most - 1))]);
}

/** Returns the top of the colour scale for a map whose loudest far level is `top` dB. */
export const scaleTop = (top: number): number => Math.ceil(top / BAND_DB) * BAND_DB;

/** Returns a round step (1, 2 or 5 × 10ⁿ) that gives about `count` ticks over `span`. */
export function tickStep(span: number, count: number): number {
  const raw = span / Math.max(count, 1);
  const p = 10 ** Math.floor(Math.log10(raw));
  return [1, 2, 5, 10].map((m) => m * p).find((s) => s >= raw) ?? 10 * p;
}

/** Returns the opening count of the cabinets `placed`, given each design's `shapes`. */
export const sourceCount = (placed: Placement[], shapes: StackCabinet[]): number =>
  placed.reduce((n, c) => n + (c.muted ? 0 : (shapes[c.design]?.openings.length ?? 0)), 0);

/** Returns whether cabinets are `placed` but every one is muted. */
export const allMuted = (placed: Placement[]): boolean => placed.length > 0 && placed.every((c) => c.muted);
