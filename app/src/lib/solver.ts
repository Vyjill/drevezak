// The WASM solver, loaded once. Every function here is synchronous after `loadSolver()`.
import init, * as wasm from "drevezak-wasm";
import type {
  Analysis,
  Completions,
  DriverInfo,
  DriverSpec,
  Evaluation,
  FieldMap,
  FieldPlane,
  HoverDoc,
  Placement,
  Project,
  RoomAcoustics,
  RoomBox,
  Schema,
  SignatureHelp,
  Smoothing,
  SmoothedPhase,
  StackCabinet,
  Template,
  Values,
} from "drevezak-wasm";

export type * from "drevezak-wasm";

let schemas: Schema[] = [];
let builtins: DriverSpec[] = [];
let templates: Template[] = [];

/** Loads the WASM module and reads the enclosure types, built-in drivers and templates. */
export async function loadSolver(): Promise<void> {
  await init();
  schemas = wasm.enclosureTypes();
  builtins = wasm.builtinDrivers();
  templates = wasm.enclosureTemplates();
}

/** The built-in enclosure types, in menu order. */
export const enclosureTypes = (): Schema[] => schemas;
export const builtinDrivers = (): DriverSpec[] => builtins;
export const enclosureTemplates = (): Template[] => templates;
export const isBuiltin = (id: string): boolean => schemas.some((s) => s.id === id);

const sourceSchemas = new Map<string, Schema | null>();

/** Returns the schema of enclosure source `source`, or null while it has errors. Memoised. */
export function sourceSchema(source: string): Schema | null {
  if (!sourceSchemas.has(source)) {
    const a = wasm.analyze(source);
    sourceSchemas.set(source, a.diagnostics.some((d) => d.severity === "error") ? null : a.schema);
  }
  return sourceSchemas.get(source)!;
}

/**
 * Returns the schema of enclosure type `id`: from its source in `sources` if it has one, else
 * the built-in type's. A source with errors gives an empty schema that says so.
 */
export function schemaOf(id: string, sources: Record<string, string> = {}): Schema {
  const src = sources[id];
  if (src !== undefined) {
    return (
      sourceSchema(src) ?? {
        id,
        name: `${id} (has errors)`,
        description: "This enclosure's source has errors: edit it to fix them.",
        params: [],
        presets: [{ name: "Defaults", values: {} }],
      }
    );
  }
  return schemas.find((s) => s.id === id) ?? schemas[0];
}

export const analyze = (source: string): Analysis => wasm.analyze(source);
/** Returns curve `db` over `freqs` smoothed as `how` says (core `charts::smooth`). */
export const smooth = (freqs: ArrayLike<number>, db: ArrayLike<number>, how: Smoothing): Float64Array =>
  wasm.smooth(freqs as Float64Array, db as Float64Array, how);

/** Returns phase `phase` over `freqs` smoothed as `how` says, keeping its turns, and its group delay (core `charts::smooth_phase`). */
export const smoothPhase = (freqs: ArrayLike<number>, phase: ArrayLike<number>, how: Smoothing, continuous = false): SmoothedPhase =>
  wasm.smoothPhase(freqs as Float64Array, phase as Float64Array, how, continuous);
export const evaluate = (p: Project): Evaluation => wasm.evaluate(p);
export const drag = (p: Project, handle: string, x: number, y: number): Values => wasm.drag(p, handle, x, y);
export const driverInfo = (d: DriverSpec): DriverInfo => wasm.driverInfo(d);
export const complete = (p: Project, pos: number): Completions => wasm.complete(p, pos);
export const signatureHelp = (source: string, pos: number): SignatureHelp | null => wasm.signatureHelp(source, pos);
export const hoverDoc = (p: Project, pos: number): HoverDoc | null => wasm.hover(p, pos);

/** Each design as a stack places it: outer size, openings, or why it does not build. */
export const stackCabinets = (designs: Project[]): StackCabinet[] => wasm.stackCabinets(designs);
/** The volume, reverberation time and Schroeder frequency of `room`. */
export const roomAcoustics = (room: RoomBox): RoomAcoustics => wasm.roomAcoustics(room);
/** The SPL map of `placements` of `designs` on `plane`. */
export const stackField = (designs: Project[], placements: Placement[], plane: FieldPlane): FieldMap =>
  wasm.stackField(designs, placements, plane);
