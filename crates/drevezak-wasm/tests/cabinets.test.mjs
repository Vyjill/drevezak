// The enclosure-type API of the WASM build: schemas, drivers, evaluate and drag.
// Run after make wasm:
//     node --test crates/drevezak-wasm/tests/*.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { builtinDrivers, charts, drag, driverInfo, enclosureTypes, evaluate, initSync, logFrequencies } from "../pkg/drevezak_wasm.js";

const wasm = initSync({ module: readFileSync(new URL("../pkg/drevezak_wasm_bg.wasm", import.meta.url)) });
const types = enclosureTypes();
const drivers = builtinDrivers();

function project(type, cabinets = 1) {
  return {
    enclosure: type.id,
    values: { ...type.presets[0].values },
    driver: drivers[0],
    drive: { mode: "volts", level: 2.83, cabinets },
    losses: { ql: 7, qp: 100 },
    frequencies: { min: 10, max: 500, points: 200 },
  };
}

test("schemas list every enclosure type with usable parameters", () => {
  assert.deepEqual(types.map((t) => t.id), ["sealed", "vented", "bandpass4", "bandpass6", "rlh", "th", "paraflex", "x1", "mirrored", "mtb", "f1"]);
  for (const t of types) {
    assert.ok(t.params.length > 0 && t.presets.length > 0 && t.description, t.id);
    for (const p of t.params) {
      assert.ok(p.min < p.max && p.default >= p.min && p.default <= p.max && p.help && p.scale > 0, `${t.id}.${p.key}`);
    }
    assert.equal(typeof t.presets[0].values, "object");
    assert.ok(!(t.presets[0].values instanceof Map));
  }
});

test("built-in drivers load and derive", () => {
  assert.equal(drivers[0].name, "RCF LF18G401");
  assert.equal(drivers.length, 12);
  const info = driverInfo(drivers[0]);
  assert.deepEqual(info.problems, []);
  assert.deepEqual(info.derived.map((r) => r.label), ["Mms", "Bl", "Cms", "Rms", "Qts", "Vd", "EBP"]);
  const bad = driverInfo({ ...drivers[0], Vas: 0 });
  assert.deepEqual(bad.problems, ["Vas must be greater than 0"]);
  assert.deepEqual(bad.derived, []);
});

test("every enclosure type evaluates, at 1 and 4 cabinets", () => {
  for (const t of types) {
    for (const n of [1, 4]) {
      const ev = evaluate(project(t, n));
      assert.equal(ev.error, null, t.id);
      assert.ok(ev.charts.spl.every(Number.isFinite), t.id);
      assert.ok(ev.section.shapes.length > 0 && ev.handles.length > 0 && ev.readouts.length > 0, t.id);
      // impedance is per amplifier channel: n times the whole network's
      const whole = charts(ev.network, logFrequencies(10, 500, 200), ev.voltage);
      ev.charts.impedance.forEach((z, i) => assert.ok(Math.abs(z - n * whole.impedance[i]) < 1e-9 * z, t.id));
    }
  }
});

test("losses add labelled branches", () => {
  const vented = types.find((t) => t.id === "vented");
  const labels = (losses) => evaluate({ ...project(vented), losses }).network.elements.map((e) => e.label);
  assert.deepEqual(labels({ ql: null, qp: null }).filter((l) => /loss|leak/.test(l)), []);
  assert.deepEqual(labels({ ql: 7, qp: 100 }).filter((l) => /loss|leak/.test(l)), ["leakage, Ql 7", "port loss, Qp 100"]);
});

test("watts mode drives sqrt(P Re / n) volts", () => {
  const vented = types.find((t) => t.id === "vented");
  const ev = evaluate({ ...project(vented), drive: { mode: "watts", level: 100, cabinets: 1 } });
  assert.ok(Math.abs(ev.voltage - Math.sqrt(100 * drivers[0].Re)) < 1e-12);
});

test("drag moves the handle where it was dropped", () => {
  const x1 = types.find((t) => t.id === "x1");
  const p = project(x1);
  const h = evaluate(p).handles.find((h) => h.id === "slope end");
  const values = drag(p, "slope end", h.at[0] - 0.05, h.at[1] + 0.01);
  const moved = evaluate({ ...p, values }).handles.find((h) => h.id === "slope end");
  assert.ok(Math.abs(moved.at[0] - (h.at[0] - 0.05)) < 1e-12 && Math.abs(moved.at[1] - (h.at[1] + 0.01)) < 1e-12);
  assert.deepEqual(drag(p, "no such handle", 0, 0), p.values);
});

test("an unsolvable project reports an error, an unknown type throws", () => {
  const sealed = types.find((t) => t.id === "sealed");
  const ev = evaluate({ ...project(sealed), frequencies: { min: 100, max: 10, points: 50 } });
  assert.equal(ev.charts, null);
  assert.match(ev.error, /strictly increasing/);
  assert.ok(ev.section.shapes.length > 0);
  assert.throws(() => evaluate({ ...project(sealed), enclosure: "horn" }), /unknown enclosure type "horn"/);
});

test("evaluate leaks no WASM memory", () => {
  const p = project(types.find((t) => t.id === "mtb"));
  for (let i = 0; i < 50; i++) evaluate(p);
  const before = wasm.memory.buffer.byteLength;
  for (let i = 0; i < 2000; i++) {
    p.values.driver_pos = 0.3 + (i % 40) / 100;
    evaluate(p);
  }
  assert.equal(wasm.memory.buffer.byteLength, before);
});
