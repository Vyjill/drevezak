// The WASM solver, loaded once. Every function here is synchronous after `loadSolver()`.
import init, * as wasm from "drevezak-wasm";
import type { DriverInfo, DriverSpec, Evaluation, Project, Schema, Values } from "drevezak-wasm";

export type * from "drevezak-wasm";

let schemas: Schema[] = [];
let builtins: DriverSpec[] = [];

/** Loads the WASM module and reads the enclosure types and built-in drivers. */
export async function loadSolver(): Promise<void> {
  await init();
  schemas = wasm.enclosureTypes();
  builtins = wasm.builtinDrivers();
}

/** Every enclosure type, in menu order. */
export const enclosureTypes = (): Schema[] => schemas;
export const builtinDrivers = (): DriverSpec[] => builtins;
export const schemaOf = (id: string): Schema => schemas.find((s) => s.id === id) ?? schemas[0];

export const evaluate = (p: Project): Evaluation => wasm.evaluate(p);
export const drag = (p: Project, handle: string, x: number, y: number): Values => wasm.drag(p, handle, x, y);
export const driverInfo = (d: DriverSpec): DriverInfo => wasm.driverInfo(d);
