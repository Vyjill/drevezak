// Designs: an enclosure type with its values, and maybe its own driver, drive and losses. The
// design browser lists them all (built-in presets, the user's types, the private designs, the
// project's snapshots), groups them into a tree by facets, and searches them. A design opens
// into the Cabinet tab as one undo step, or joins the stack as a frozen copy.
import type { ProjectState, SolverInput } from "./project";
import { currentValues, near, parseProject, solverInput } from "./project";
import type { Drive, DriverSpec, Losses, Schema, Values } from "./solver";
import { enclosureTypes, schemaOf, sourceSchema } from "./solver";
import { freeSlot } from "./stack";
import { app } from "./state.svelte";

export type Origin = "builtin" | "yours" | "private" | "project";

export const ORIGINS: Record<Origin, string> = {
  builtin: "Built-in",
  yours: "Yours",
  private: "Private",
  project: "This project",
};

/** A design. `own` holds what it brings besides its enclosure, if it came from a project. */
export interface Design {
  /** Stable across sessions, except for this project's designs. */
  key: string;
  name: string;
  origin: Origin;
  type: string;
  typeName: string;
  /** The enclosure's source, for a type written in the language. */
  source?: string;
  values: Values;
  own?: { driver: DriverSpec; drive: Drive; losses: Losses };
}

/** The stack takes eight designs at most. */
export const STACK_DESIGNS = 8;

/** Which browser is open: none, opening into the Cabinet tab, or adding to the stack. */
export const browser = $state<{ mode: "open" | "add" | null }>({ mode: null });

/** Returns the designs of each preset of `schema`, from `origin`, written in `source` if given. */
const presets = (schema: Schema, origin: Origin, source?: string): Design[] =>
  schema.presets.map((p) => ({
    key: `${origin}:${schema.id}:${p.name}`,
    name: p.name,
    origin,
    type: schema.id,
    typeName: schema.name,
    source,
    values: { ...schema.presets[0].values, ...p.values },
  }));

/** Returns `input`, a project's solver input, as a design named `name` under `key`. */
const fromInput = (key: string, name: string, input: SolverInput): Design => ({
  key,
  name,
  origin: "project",
  type: input.enclosure,
  typeName: schemaOf(input.enclosure, input.source ? { [input.enclosure]: input.source } : {}).name,
  source: input.source,
  values: input.values,
  own: { driver: input.driver, drive: input.drive, losses: input.losses },
});

/** Returns project `p`'s design as one named `name`, from `origin`, under `key`. */
export const projectDesign = (key: string, name: string, p: ProjectState, origin: Origin = "project"): Design => ({
  ...fromInput(key, name, solverInput(p)),
  origin,
});

/**
 * Returns every design to offer with project `p` open: the built-in types' presets (menu order),
 * those of the user's types (`p`'s sources first, then `stored`, the library; types with errors
 * left out), the `privates` project files (those that do not parse left out), and `p`'s
 * snapshots. If `current`, `p`'s own design comes first, as "Current design". `p` must be
 * plain data (a snapshot): the designs share its objects.
 */
export function collect(
  p: ProjectState,
  stored: { id: string; source: string }[],
  privates: { name: string; text: string }[],
  current: boolean,
): Design[] {
  const out: Design[] = [];
  if (current) out.push(projectDesign("current", "Current design", p));
  for (const t of enclosureTypes()) out.push(...presets(t, "builtin"));
  const seen = new Set<string>();
  for (const [id, source] of [...Object.entries(p.sources), ...stored.map((e) => [e.id, e.source] as const)]) {
    if (seen.has(id)) continue;
    seen.add(id);
    const schema = sourceSchema(source);
    if (schema) out.push(...presets(schema, "yours", source));
  }
  for (const d of privates) {
    try {
      out.push(projectDesign(`private:${d.name}`, d.name, parseProject(d.text), "private"));
    } catch {
      // a broken private file: the File menu reports it when opened
    }
  }
  p.snapshots.forEach((s) => out.push(fromInput(`snapshot:${s.slot}`, s.name, s.project)));
  return out;
}

/** A level of the tree: what it groups designs by. */
export type Facet = "type" | "origin" | "driver";

export const FACETS: Record<Facet, { label: string; of: (d: Design) => string }> = {
  type: { label: "Type", of: (d) => d.typeName },
  origin: { label: "Origin", of: (d) => ORIGINS[d.origin] },
  driver: { label: "Driver", of: (d) => d.own?.driver.name ?? "The current driver" },
};

/** The groupings the browser offers, outermost level first. */
export const GROUPINGS: Facet[][] = [["type"], ["origin", "type"], ["driver", "type"]];

export interface Group {
  /** Unique among the tree's groups: the labels from the root, joined. */
  id: string;
  label: string;
  /** Subgroups, if this is not the last level; else none. */
  groups: Group[];
  designs: Design[];
  /** Designs under it, at any depth. */
  count: number;
}

/**
 * Returns `designs` as a tree, grouped by `levels` from the outermost. Groups and designs keep
 * the order in which their first design comes in `designs`.
 */
export function tree(designs: Design[], levels: Facet[], parent = ""): Group[] {
  if (!levels.length) return [];
  const [facet, ...rest] = levels;
  const by = new Map<string, Design[]>();
  for (const d of designs) {
    const k = FACETS[facet].of(d);
    by.set(k, [...(by.get(k) ?? []), d]);
  }
  return [...by].map(([label, ds]) => {
    const id = `${parent}/${label}`;
    return { id, label, groups: tree(ds, rest, id), designs: rest.length ? [] : ds, count: ds.length };
  });
}

/** Where a search token matched in a text: its score and the matched character offsets. */
interface Match {
  score: number;
  at: number[];
}

/**
 * Returns how `token` (lower case) matches `text`: 3 as a substring at a word's start, 2 as a
 * substring elsewhere, 1 as a subsequence no longer than twice the token plus two; null if not.
 */
function match(token: string, text: string): Match | null {
  const t = text.toLowerCase();
  const i = t.indexOf(token);
  if (i >= 0) return { score: i === 0 || !/[\p{L}\p{N}]/u.test(t[i - 1]) ? 3 : 2, at: [...token].map((_, k) => i + k) };
  for (let s = t.indexOf(token[0]); s >= 0; s = t.indexOf(token[0], s + 1)) {
    const at = [s];
    for (let k = s + 1; k < t.length && at.length < token.length; k++) if (t[k] === token[at.length]) at.push(k);
    if (at.length === token.length && at[at.length - 1] - s < 2 * token.length + 2) return { score: 1, at };
  }
  return null;
}

/** A search result: the design, its score, and the offsets to mark in its name and type name. */
export interface Hit {
  design: Design;
  score: number;
  marks: { name: number[]; typeName: number[] };
}

/**
 * Returns the designs that match every word of `query`, best first: each word scores its best
 * match among the design's name and type name (full weight), driver (0.8) and origin (0.6).
 * Equal scores keep the order of `designs`.
 */
export function search(designs: Design[], query: string): Hit[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const hits: Hit[] = [];
  for (const design of designs) {
    const fields: [keyof Hit["marks"] | null, string, number][] = [
      ["name", design.name, 1],
      ["typeName", design.typeName, 1],
      [null, design.own?.driver.name ?? "", 0.8],
      [null, ORIGINS[design.origin], 0.6],
    ];
    const marks: Hit["marks"] = { name: [], typeName: [] };
    let score = 0;
    for (const w of words) {
      let best: { m: Match; field: keyof Hit["marks"] | null; s: number } | null = null;
      for (const [field, text, weight] of fields) {
        const m = match(w, text);
        if (m && (!best || m.score * weight > best.s)) best = { m, field, s: m.score * weight };
      }
      if (!best) {
        score = -1;
        break;
      }
      score += best.s;
      if (best.field) marks[best.field].push(...best.m.at);
    }
    if (score >= 0) hits.push({ design, score, marks });
  }
  return hits.map((h, i) => ({ h, i })).sort((a, b) => b.h.score - a.h.score || a.i - b.i).map(({ h }) => h);
}

const RECENT = "drevezak.recent-designs";
const MAX_RECENT = 6;

/** Returns the keys of the designs opened or added last, newest first. */
export function recent(): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(RECENT) ?? "[]");
    return Array.isArray(v) ? v.filter((k) => typeof k === "string") : [];
  } catch {
    return [];
  }
}

/** Puts design `key` first among the recent ones, unless it belongs to this project only. */
export function remember(key: string): void {
  if (!/^(builtin|yours|private):/.test(key)) return;
  try {
    localStorage.setItem(RECENT, JSON.stringify([key, ...recent().filter((k) => k !== key)].slice(0, MAX_RECENT)));
  } catch {
    // no storage: no recent designs
  }
}

/**
 * Returns what the solver needs to run design `d` in project `p`: `d`'s driver, drive and
 * losses if it has its own and not `keep`, else `p`'s; always `p`'s frequencies.
 */
export function designInput(d: Design, p: ProjectState, keep = false): SolverInput {
  const own = keep ? undefined : d.own;
  return {
    ...solverInput(p),
    enclosure: d.type,
    source: d.source,
    values: structuredClone(d.values),
    ...(own && structuredClone(own)),
  };
}

/** Returns the name design `d` takes in a stack: its type's short name, with its preset if not "Default". */
export function stackName(d: Design): string {
  if (d.origin !== "builtin" && d.origin !== "yours") return d.name;
  const type = d.typeName.split(" (")[0];
  return d.name === "Default" ? type : `${type}: ${d.name}`;
}

/**
 * Makes design `d` the Cabinet tab's, as one undo step: its type (with its source, for one
 * written in the language), its values, and its own driver, drive and losses unless `keep`.
 */
export function openDesign(d: Design, keep: boolean): void {
  const input = designInput(d, $state.snapshot(app.project), keep);
  app.change((q) => {
    q.enclosure = input.enclosure;
    if (input.source !== undefined) q.sources[input.enclosure] = input.source;
    q.params[input.enclosure] = input.values;
    q.driver = input.driver;
    q.drive = input.drive;
    q.losses = input.losses;
  });
}

/** Adds a frozen copy of design `d` to the stack, as one undo step; as `openDesign` for `keep`. */
export function addToStack(d: Design, keep: boolean): void {
  const input = designInput(d, $state.snapshot(app.project), keep);
  app.change((q) => q.stack.designs.push({ name: stackName(d), slot: freeSlot(q.stack.designs), input }));
}

/** Returns the index of the first of `designs` that `p`'s design matches (type and values, to 1e-9), or -1. */
export function currentIndex(designs: Design[], p: ProjectState): number {
  const values = currentValues(p);
  return designs.findIndex(
    (d) =>
      d.key !== "current" &&
      d.type === p.enclosure &&
      Object.keys({ ...values, ...d.values }).every((k) => values[k] !== undefined && d.values[k] !== undefined && near(values[k], d.values[k])),
  );
}
