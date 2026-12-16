// The stack's heavy calls (the map, its colour scale, the mics' responses), run off the main
// thread so that drags and sliders stay smooth. One call per message, answered by one
// message; see `background.ts`.
import init, { stackField, stackResponse, stackScale } from "drevezak-wasm";

const calls = { stackField, stackResponse, stackScale };
/** The calls a worker runs. */
export type Call = keyof typeof calls;
const ready = init();

/** Returns the buffers of the typed arrays in `v`, searched through arrays and objects. */
function buffers(v: unknown, out = new Set<ArrayBuffer>()): Set<ArrayBuffer> {
  if (ArrayBuffer.isView(v)) out.add(v.buffer as ArrayBuffer);
  else if (v && typeof v === "object") Object.values(v).forEach((x) => buffers(x, out));
  return out;
}

self.onmessage = async ({ data: { fn, args } }: MessageEvent<{ fn: Call; args: unknown[] }>) => {
  await ready;
  try {
    const t0 = performance.now();
    const result = (calls[fn] as (...a: unknown[]) => unknown)(...args);
    // the arrays move to the main thread instead of being copied
    self.postMessage({ result, ms: performance.now() - t0 }, { transfer: [...buffers(result)] });
  } catch (e) {
    self.postMessage({ error: e instanceof Error ? e.message : String(e) });
  }
};
