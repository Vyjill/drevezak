// The WASM build against the native solver (fixture.json, from make_fixture.py), plus its
// error messages and memory use. Run after make wasm:
//     node --test crates/drevezak-wasm/tests/*.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { charts, driverFromThieleSmall, initSync, logFrequencies, smooth, smoothPhase, solve } from "../pkg/drevezak_wasm.js";

const wasm = initSync({ module: readFileSync(new URL("../pkg/drevezak_wasm_bg.wasm", import.meta.url)) });
const fixture = JSON.parse(readFileSync(new URL("./fixture.json", import.meta.url), "utf8"));
const freqs = Float64Array.from(fixture.freqs);

/** Asserts that every number in `got` is within `rtol` (relative, floored at 1) of `want`, recursively. */
function assertClose(got, want, rtol, path = "") {
  if (typeof want === "number") {
    assert.ok(Math.abs(got - want) <= rtol * Math.max(1, Math.abs(want)), `${path}: ${got} vs ${want}`);
  } else if (typeof want === "string") {
    assert.equal(got, want, path);
  } else if (Array.isArray(want)) {
    assert.equal(got.length, want.length, `${path}: length`);
    want.forEach((w, i) => assertClose(got[i], w, rtol, `${path}[${i}]`));
  } else {
    assert.deepEqual(Object.keys(got).sort(), Object.keys(want).sort(), `${path}: keys`);
    for (const k of Object.keys(want)) assertClose(got[k], want[k], rtol, `${path}.${k}`);
  }
}

for (const c of fixture.cases) {
  test(`charts match the native solver: ${c.name}`, () => {
    const got = charts(c.spec, freqs, fixture.eg);
    assert.ok(got.spl instanceof Float64Array);
    const { freqs: f, ...curves } = got;
    assertClose(Array.from(f), fixture.freqs, 0);
    assertClose(curves, c.charts, 1e-10, "charts");
  });

  test(`pressures and flows match the native solver: ${c.name}`, () => {
    const { freqs: _, ...got } = solve(c.spec, freqs, fixture.eg);
    assertClose(got, c.solution, 1e-10, "solution");
  });
}

test("driverFromThieleSmall matches the native conversion", () => {
  assertClose(driverFromThieleSmall(fixture.thieleSmall.input), fixture.thieleSmall.driver, 1e-14);
});

test("logFrequencies spans both ends", () => {
  const f = logFrequencies(10, 500, 5);
  assert.equal(f.length, 5);
  assertClose(Array.from(f), [10, 26.591479484724942, 70.71067811865476, 188.03015465431966, 500], 1e-14);
});

test("smooth and smoothPhase keep flat curves and refuse unknown smoothings", () => {
  const f = logFrequencies(10, 500, 200);
  for (const how of [3, 48, "psychoacoustic", "erb"]) {
    const out = smooth(f, new Float64Array(200).fill(90), how);
    assert.ok(out instanceof Float64Array && out.every((v) => Math.abs(v - 90) < 1e-9), String(how));
  }
  for (const bad of [0, -3, "loud", null]) assert.throws(() => smooth(f, f, bad), /1\/N octave/, String(bad));
  const { phase, groupDelay } = smoothPhase(f, new Float64Array(200).fill(-45), "erb");
  assert.ok(phase.every((v) => Math.abs(v + 45) < 1e-9) && groupDelay.every((v) => Math.abs(v) < 1e-9));
  assert.throws(() => smoothPhase(f, f, "loud"), /1\/N octave/);
});

test("invalid specs throw readable errors", () => {
  const spec = fixture.cases[0].spec;
  const withElement = (e) => ({ elements: [...spec.elements, e] });
  const cases = [
    [withElement({ type: "horn", a: "box", b: "x" }), /unknown variant `horn`/],
    [withElement({ type: "duct", a: "box", b: "x", area: 0.1, lenght: 1 }), /unknown field `lenght`/],
    [withElement({ type: "chamber", node: "box", volume: -1 }), /element 6: chamber volume must be > 0/],
    [withElement({ type: "chamber", node: "ground", volume: 1 }), /cannot sit on ground/],
    [withElement({ type: "branch", a: "island", b: "atoll" }), /no unique solution/],
    [{ elements: [] }, /no driver/],
  ];
  for (const [bad, message] of cases) assert.throws(() => charts(bad, freqs, 2.83), message);
  assert.throws(() => charts(spec, [20, 10], 2.83), /strictly increasing/);
  assert.throws(() => charts(spec, freqs, 0), /voltage/);
});

test("repeated calls do not grow WASM memory", () => {
  const spec = fixture.cases[1].spec;
  for (let i = 0; i < 50; i++) charts(spec, freqs, 2.83);
  const before = wasm.memory.buffer.byteLength;
  for (let i = 0; i < 3000; i++) charts(spec, freqs, 2.83);
  assert.equal(wasm.memory.buffer.byteLength, before);
});
