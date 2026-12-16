// Debug options, set in the debug dialog (the toolbar's "debug" link). Each one is off, and its
// box unchecked, in normal use. They are kept in this browser or app (localStorage), not in
// projects. Also the recent run times of the solver's main calls, for the timings panel.
import { untrack } from "svelte";

const KEY = "drevezak.debug";
/** How many run times each computation keeps. */
export const HISTORY = 60;

export interface DebugOptions {
  /** Show the last run time of each computation. */
  times: boolean;
  /** Show each computation's recent run times as a graph. */
  graphs: boolean;
  /** Solve each stack cabinet alone, as before coupling (the Cabinet tab's loads). */
  noCoupling: boolean;
}

const OFF: DebugOptions = { times: false, graphs: false, noCoupling: false };

function load(): DebugOptions {
  try {
    return { ...OFF, ...JSON.parse(localStorage.getItem(KEY) ?? "{}") };
  } catch {
    return { ...OFF };
  }
}

export const debug = $state<DebugOptions>(load());

/** Sets option `k` to `on` and saves the options. */
export function setDebug(k: keyof DebugOptions, on: boolean): void {
  debug[k] = on;
  try {
    localStorage.setItem(KEY, JSON.stringify(debug));
  } catch {
    // private browsing: the option lasts until the page closes
  }
}

/** Whether the timings panel shows, so run times are worth recording. Not a dependency of the caller. */
export const timing = (): boolean => untrack(() => debug.times || debug.graphs);

// Run times (ms) by computation, newest last: plain data, recorded from inside derived values
// (where Svelte forbids writing state); `version` tells the panel, a microtask later.
const runs = new Map<string, number[]>();
let version = $state(0);
let told = false;

/** Records that computation `name` took `ms`, while the timings panel shows. */
export function record(name: string, ms: number): void {
  if (!timing()) return;
  const h = runs.get(name) ?? [];
  h.push(ms);
  if (h.length > HISTORY) h.shift();
  runs.set(name, h);
  if (!told) {
    told = true;
    queueMicrotask(() => {
      told = false;
      version++;
    });
  }
}

/** Returns `fn()`, recording its run time under `name`. */
export function timed<T>(name: string, fn: () => T): T {
  const t0 = performance.now();
  const out = fn();
  record(name, performance.now() - t0);
  return out;
}

/** Returns the recorded run times by computation, in the order first recorded. Reactive. */
export function history(): [string, number[]][] {
  void version;
  return [...runs].map(([name, h]) => [name, [...h]]);
}
