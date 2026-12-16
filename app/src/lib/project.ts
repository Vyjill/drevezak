// The project: everything the user set, saved as JSON. Everything on screen derives from it.
import type { Drive, DriverSpec, FrequencyRange, Losses, Project, Schema, Values } from "./solver";

/** A solver input with every field given but the source, which only user types have. */
export type SolverInput = Required<Omit<Project, "source">> & Pick<Project, "source">;
import { builtinDrivers, enclosureTypes, isBuiltin, schemaOf } from "./solver";
import { newStack, type Mic, type Stack, type StackItem } from "./stack";

/** 2 added `sources`, 3 the stack. */
export const PROJECT_VERSION = 3;

/** A named copy of a project's solver inputs, overlaid dashed on the charts. */
export interface Snapshot {
  name: string;
  /** Categorical colour slot (3–7), fixed for the snapshot's life. */
  slot: number;
  visible: boolean;
  project: SolverInput;
}

export interface ProjectState {
  version: number;
  enclosure: string;
  /** Parameter values per enclosure type, so switching type and back keeps each type's edits. */
  params: Record<string, Values>;
  /** Sources of the user enclosure types the project uses, by id: the project needs no library. */
  sources: Record<string, string>;
  driver: DriverSpec;
  drive: Drive;
  losses: Losses;
  frequencies: FrequencyRange;
  snapshots: Snapshot[];
  /** Overlay the SPL of 1, 2, 4 and 8 cabinets. */
  overlay: boolean;
  /** Cabinets placed together, and the field around them: the Stack tab. */
  stack: Stack;
}

export const DEFAULT_LOSSES: Losses = { ql: 7, qp: 100 };

/** The frequencies the range controls allow, in Hz. */
export const FREQUENCY_LIMITS = { min: 1, max: 20000 } as const;

/** Points per octave of the curves: the density the 10–500 Hz default had with 400 points. */
const PER_OCTAVE = 72;

/**
 * Returns the frequency range from `min` to `max` Hz, within `FREQUENCY_LIMITS` and at least an
 * octave wide, with 72 points per octave. If `min` and `max` are less than an octave apart, the
 * end named by `moved` gives way to the other.
 */
export function frequencyRange(min: number, max: number, moved: "min" | "max"): FrequencyRange {
  const { min: lo, max: hi } = FREQUENCY_LIMITS;
  let a = Math.min(Math.max(min, lo), hi / 2);
  let b = Math.min(Math.max(max, 2 * lo), hi);
  if (b < 2 * a) [a, b] = moved === "min" ? [b / 2, b] : [a, 2 * a];
  return { min: a, max: b, points: Math.round(PER_OCTAVE * Math.log2(b / a)) };
}

/** Returns a new project: the first enclosure type, its first preset, the first built-in driver. */
export function newProject(): ProjectState {
  return {
    version: PROJECT_VERSION,
    enclosure: enclosureTypes()[0].id,
    params: {},
    sources: {},
    driver: structuredClone(builtinDrivers()[0]),
    drive: { mode: "volts", level: 2.83, cabinets: 1 },
    losses: { ...DEFAULT_LOSSES },
    frequencies: frequencyRange(10, 500, "max"),
    snapshots: [],
    overlay: false,
    stack: newStack(),
  };
}

/** Returns the values of `p`'s current enclosure type: its edits over the first preset. */
export function currentValues(p: ProjectState): Values {
  return { ...schemaOf(p.enclosure, p.sources).presets[0].values, ...p.params[p.enclosure] };
}

/** Returns whether `a` and `b` agree to 1e-9, relatively. */
export const near = (a: number, b: number): boolean => Math.abs(a - b) <= 1e-9 * Math.max(Math.abs(a), Math.abs(b), 1e-12);

/**
 * Returns the index of the first preset of `schema` whose values, over the first preset's (the
 * defaults), are `values` to 1e-9; -1 if none is.
 */
export function presetIndex(schema: Schema, values: Values): number {
  const base = schema.presets[0]?.values ?? {};
  return schema.presets.findIndex((p) => {
    const v = { ...base, ...p.values };
    return schema.params.every(({ key }) => near(values[key], v[key]));
  });
}

/**
 * Returns `values`, of type `from`, as type `to` takes them: each parameter both types have keeps
 * the value it shows (value × scale), so an angle shown in degrees stays the same angle where `to`
 * keeps radians. Parameters `to` lacks are left out.
 */
export function carryValues(from: Schema, values: Values, to: Schema): Values {
  const scales = new Map(from.params.map((p) => [p.key, p.scale]));
  const out: Values = {};
  for (const { key, scale } of to.params) {
    const s = scales.get(key);
    const v = values[key];
    if (s !== undefined && v !== undefined) out[key] = s === scale ? v : (v * s) / scale;
  }
  return out;
}

/** Returns what the solver needs from `p`. */
export function solverInput(p: ProjectState): SolverInput {
  return {
    enclosure: p.enclosure,
    source: p.sources[p.enclosure],
    values: currentValues(p),
    driver: p.driver,
    drive: p.drive,
    losses: p.losses,
    frequencies: p.frequencies,
  };
}

/** Parses a saved project. Throws with a readable message if `text` is not one. */
export function parseProject(text: string): ProjectState {
  const raw = JSON.parse(text);
  if (typeof raw !== "object" || raw === null || typeof raw.enclosure !== "string") {
    throw new Error("Not a drevezak project file");
  }
  if (raw.version > PROJECT_VERSION) {
    throw new Error(`Project file version ${raw.version} is newer than this app (${PROJECT_VERSION}): update drevezak`);
  }
  if (!isBuiltin(raw.enclosure) && typeof raw.sources?.[raw.enclosure] !== "string") {
    throw new Error(`Unknown enclosure type "${raw.enclosure}"`);
  }
  const base = newProject();
  // `coupled`, saved on 2026-12-16 only, is now a debug option
  const { coupled: _, ...field } = { ...base.stack.field, ...raw.stack?.field };
  field.room = { ...base.stack.field.room, ...field.room, absorption: { ...base.stack.field.room.absorption, ...field.room?.absorption } };
  const stack = { ...base.stack, ...raw.stack, field };
  stack.cabinets = stack.cabinets.map((c: StackItem) => ({ rotation: 0, ...c }));
  // mics had their own height until 2026-12-16; they follow the map's plane now
  stack.mics = stack.mics.map(({ height: _, ...m }: Mic & { height?: number }) => m);
  return { ...base, ...raw, version: PROJECT_VERSION, drive: { ...base.drive, ...raw.drive }, losses: { ...base.losses, ...raw.losses }, stack };
}

export function serializeProject(p: ProjectState): string {
  return JSON.stringify(p, null, 2);
}
