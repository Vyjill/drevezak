// The solver on background threads, for the stack's map and mics. A lane is one worker that
// runs the latest call asked of it: a call asked while another runs waits, and a newer one
// replaces it (the replaced call resolves to null without running). Calls finish in the order
// asked, so the last result is always the newest. Arguments must be plain data: snapshot
// Svelte state first. If the worker cannot start, the lane runs its calls on the main thread.
// A result comes with its run time, measured where it ran.
import * as wasm from "drevezak-wasm";

import type { FieldMap, FieldPlane, FrequencyRange, Ground, Placement, Project, StackResponse } from "./solver";
import type { Call } from "./stack.worker";

interface Calls {
  stackField: { args: [designs: Project[], placements: Placement[], plane: FieldPlane]; result: FieldMap };
  stackScale: { args: [designs: Project[], placements: Placement[], plane: FieldPlane, frequencies: Float64Array, heights: Float64Array]; result: number };
  stackResponse: {
    args: [designs: Project[], placements: Placement[], points: [number, number, number][], ground: Ground, frequencies: FrequencyRange, coupled: boolean];
    result: StackResponse;
  };
}

/** What a call gives: its result and how long it ran (ms), or the error it threw. */
export type Outcome<T> = { ok: T; ms: number } | { error: string };

interface Pending<C extends Call> {
  args: Calls[C]["args"];
  done: (o: Outcome<Calls[C]["result"]> | null) => void;
}

export class Lane<C extends Call> {
  #worker: Worker | null = null;
  #inline = typeof Worker === "undefined";
  #busy = false;
  #waiting: Pending<C> | null = null;

  /** A lane for call `fn`; its worker starts with the first call. */
  constructor(readonly fn: C) {}

  /** Runs the call on `args`. Resolves to null if a newer call replaced it before it ran. */
  run(...args: Calls[C]["args"]): Promise<Outcome<Calls[C]["result"]> | null> {
    return new Promise((done) => {
      this.#waiting?.done(null);
      this.#waiting = { args, done };
      this.#next();
    });
  }

  /** Stops the worker; a later call starts a new one. */
  stop(): void {
    this.#worker?.terminate();
    this.#worker = null;
    this.#busy = false;
  }

  #next(): void {
    if (this.#busy || !this.#waiting) return;
    const call = this.#waiting;
    this.#waiting = null;
    if (this.#inline) return this.#here(call);
    this.#busy = true;
    const w = (this.#worker ??= new Worker(new URL("./stack.worker.ts", import.meta.url), { type: "module" }));
    w.onmessage = ({ data }) => {
      this.#busy = false;
      call.done("error" in data ? { error: data.error } : { ok: data.result, ms: data.ms });
      this.#next();
    };
    // only a worker that fails to load or crashes gets here: the solver's errors come as messages
    w.onerror = (e) => {
      e.preventDefault();
      console.warn(`Background solver unavailable (${e.message || "the worker did not start"}): running on the main thread`);
      this.stop();
      this.#inline = true;
      this.#here(call);
      this.#next();
    };
    w.postMessage({ fn: this.fn, args: call.args });
  }

  /** Runs `call` on the main thread. */
  #here(call: Pending<C>): void {
    try {
      const t0 = performance.now();
      const ok = (wasm[this.fn] as (...a: unknown[]) => Calls[C]["result"])(...call.args);
      call.done({ ok, ms: performance.now() - t0 });
    } catch (e) {
      call.done({ error: e instanceof Error ? e.message : String(e) });
    }
  }
}
