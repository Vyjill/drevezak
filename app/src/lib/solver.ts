// The WASM solver, loaded once. Every function here is synchronous after `loadSolver()`.
import init, * as wasm from "drevezak-wasm";
import type {
  Analysis,
  Completions,
  DriverInfo,
  DriverSpec,
  Evaluation,
  HoverDoc,
  Project,
  Schema,
  SignatureHelp,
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
export const evaluate = (p: Project): Evaluation => wasm.evaluate(p);
export const drag = (p: Project, handle: string, x: number, y: number): Values => wasm.drag(p, handle, x, y);
export const driverInfo = (d: DriverSpec): DriverInfo => wasm.driverInfo(d);
export const complete = (p: Project, pos: number): Completions => wasm.complete(p, pos);
export const signatureHelp = (source: string, pos: number): SignatureHelp | null => wasm.signatureHelp(source, pos);
export const hoverDoc = (p: Project, pos: number): HoverDoc | null => wasm.hover(p, pos);
