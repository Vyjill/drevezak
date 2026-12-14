// The project: everything the user set, saved as JSON. Everything on screen derives from it.
import type { Drive, DriverSpec, FrequencyRange, Losses, Project, Values } from "./solver";

/** A solver input with every field given: what the app always sends and stores. */
export type SolverInput = Required<Project>;
import { builtinDrivers, enclosureTypes, schemaOf } from "./solver";

export const PROJECT_VERSION = 1;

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
  driver: DriverSpec;
  drive: Drive;
  losses: Losses;
  frequencies: FrequencyRange;
  snapshots: Snapshot[];
  /** Overlay the SPL of 1, 2, 4 and 8 cabinets. */
  overlay: boolean;
}

export const DEFAULT_LOSSES: Losses = { ql: 7, qp: 100 };

/** Returns a new project: the first enclosure type, its first preset, the first built-in driver. */
export function newProject(): ProjectState {
  return {
    version: PROJECT_VERSION,
    enclosure: enclosureTypes()[0].id,
    params: {},
    driver: structuredClone(builtinDrivers()[0]),
    drive: { mode: "volts", level: 2.83, cabinets: 1 },
    losses: { ...DEFAULT_LOSSES },
    frequencies: { min: 10, max: 500, points: 400 },
    snapshots: [],
    overlay: false,
  };
}

/** Returns the values of `p`'s current enclosure type: its edits over the first preset. */
export function currentValues(p: ProjectState): Values {
  return { ...schemaOf(p.enclosure).presets[0].values, ...p.params[p.enclosure] };
}

/** Returns what the solver needs from `p`. */
export function solverInput(p: ProjectState): SolverInput {
  return {
    enclosure: p.enclosure,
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
  if (!enclosureTypes().some((t) => t.id === raw.enclosure)) {
    throw new Error(`Unknown enclosure type "${raw.enclosure}"`);
  }
  const base = newProject();
  return { ...base, ...raw, version: PROJECT_VERSION, drive: { ...base.drive, ...raw.drive }, losses: { ...base.losses, ...raw.losses } };
}

export function serializeProject(p: ProjectState): string {
  return JSON.stringify(p, null, 2);
}
