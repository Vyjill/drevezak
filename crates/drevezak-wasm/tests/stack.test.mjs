// The stack API of the WASM build: cabinets as a stack places them, the SPL map, the response
// at a point. Run after make wasm:
//     node --test crates/drevezak-wasm/tests/*.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { charts as isolated, smoothPhase, builtinDrivers, enclosureTypes, evaluate, initSync, roomAcoustics, stackCabinets, stackField, stackResponse, stackScale } from "../pkg/drevezak_wasm.js";

initSync({ module: readFileSync(new URL("../pkg/drevezak_wasm_bg.wasm", import.meta.url)) });
const types = enclosureTypes();
const driver = builtinDrivers()[0];
const frequencies = { min: 20, max: 200, points: 60 };

function design(id) {
  const t = types.find((x) => x.id === id);
  return { enclosure: id, values: { ...t.presets[0].values }, driver, drive: { mode: "volts", level: 2.83, cabinets: 1 }, losses: { ql: 7, qp: 100 }, frequencies };
}
const at = (design, x = 0) => ({ design, x, y: 0, setback: 0, reversed: false });

test("every built-in type places all its openings", () => {
  const cabs = stackCabinets(types.map((t) => design(t.id)));
  for (const [i, c] of cabs.entries()) {
    assert.equal(c.error, null, types[i].id);
    assert.ok(c.size.every((x) => x > 0.2 && x < 2), types[i].id);
    assert.ok(c.openings.length > 0 && c.openings.every((o) => o.placed), types[i].id);
    assert.ok(c.section.shapes.length > 0 && c.frame.length === 12, types[i].id);
  }
});

test("the scale's top is the loudest of the maps it sweeps", () => {
  const ds = [design("vented")];
  const placed = [at(0), at(0, 0.8)];
  const [freqs, heights] = [[30, 60, 120], [0, 0.5]];
  for (const ground of ["rigid", "none"]) {
    const plane = { frequency: 1, height: 0, ground, x: [-3, 4], z: [-3, 4], nx: 35, nz: 35, coupled: true };
    const top = stackScale(ds, placed, plane, Float64Array.from(freqs), Float64Array.from(heights));
    const tops = freqs.flatMap((f) => heights.map((h) => stackField(ds, placed, { ...plane, frequency: f, height: h }).top));
    assert.equal(top, Math.max(...tops), ground);
  }
});

test("far away in free field, one cabinet is its charts less distance and half-space", () => {
  // a sealed box's cone, heard 200 m in front at its own height, with no ground
  const d = design("sealed");
  const [cab] = stackCabinets([d]);
  const cone = cab.openings[0].at;
  const ev = evaluate(d);
  const charts = isolated(ev.network, ev.charts.freqs, ev.voltage);
  const r = stackResponse([d], [at(0)], [[cone[0], cone[1], 200], [cone[0], cone[1], 100]], "none", frequencies);
  assert.equal(r.points.length, 2);
  // free field at 200 m: 46 dB below 1 m, 6 dB below half-space; twice as near, 6 dB more
  const [far, near] = r.points;
  for (let i = 0; i < r.freqs.length; i += 10) {
    const want = charts.spl[i] - 20 * Math.log10(200 - cone[2]) - 20 * Math.log10(2);
    assert.ok(Math.abs(far.spl[i] - want) < 1e-6, `${r.freqs[i]} Hz: ${far.spl[i]} vs ${want}`);
    assert.ok(Math.abs(near.spl[i] - far.spl[i] - 20 * Math.log10((200 - cone[2]) / (100 - cone[2]))) < 1e-6);
    // with the time of flight out, both points have the same phase and group delay
    assert.ok(Math.abs(near.phase[i] - far.phase[i]) < 1e-6 && Math.abs(near.groupDelay[i] - far.groupDelay[i]) < 1e-6);
    assert.ok(Math.abs(near.groupDelay[i] - charts.groupDelay[i]) < 1e-6);
  }
  assert.ok(Math.abs(far.flight - (200 - cone[2]) / 0.343) < 1);
});

test("the map adds two cabinets and keeps its grid", () => {
  const d = [design("vented")];
  const plane = { frequency: 40, height: 1.2, ground: "rigid", x: [-10, 10], z: [-5, 20], nx: 40, nz: 50 };
  const one = stackField(d, [at(0)], plane);
  assert.equal(one.spl.length, 40 * 50);
  assert.ok(one.spl.every(Number.isFinite) && Number.isFinite(one.top));
  assert.equal(one.footprints.length, 1);
  assert.equal(one.sources.length, 3);
  const w = stackCabinets(d)[0].size[0];
  const two = stackField(d, [at(0), at(0, w)], plane);
  // far in front, 40 Hz: the pair is nearly coherent, close to +6 dB
  const cell = 49 * 40 + 20;
  assert.ok(two.spl[cell] - one.spl[cell] > 5.5 && two.spl[cell] - one.spl[cell] < 6.1);
  assert.equal(two.sources.filter((s) => s.cabinet === 1).length, 3);
});

test("a reversed cabinet faces backwards in the same footprint", () => {
  const d = [design("sealed")];
  const depth = stackCabinets(d)[0].size[2];
  const plane = (frequency) => ({ frequency, height: 1, ground: "rigid", x: [-1, 1], z: [-30, 30], nx: 1, nz: 2 });
  const forward = stackField(d, [at(0), { ...at(0), setback: depth }], plane(50));
  const turned = stackField(d, [at(0), { ...at(0), setback: depth, reversed: true }], plane(50));
  assert.notDeepEqual([...forward.spl], [...turned.spl]);
  assert.deepEqual(turned.footprints[1], forward.footprints[1]);
});

test("a cabinet on its side keeps its openings inside its turned footprint", () => {
  const d = [design("vented")];
  const [w, h, depth] = stackCabinets(d)[0].size;
  const plane = { frequency: 50, height: 1, ground: "rigid", x: [-5, 5], z: [-5, 5], nx: 2, nz: 2 };
  for (const rotation of [0, 1, 2, 3]) {
    const m = stackField(d, [{ ...at(0), x: 1, rotation }], plane);
    const [x0, z0, x1, z1] = m.footprints[0];
    const [cw, ch] = rotation % 2 ? [h, w] : [w, h];
    assert.ok(Math.abs(x1 - x0 - cw) < 1e-12 && Math.abs(z1 - z0 - depth) < 1e-12);
    for (const s of m.sources) {
      assert.ok(s.at[0] >= x0 - 1e-9 && s.at[0] <= x1 + 1e-9 && s.at[1] >= -1e-9 && s.at[1] <= ch + 1e-9, `rotation ${rotation}`);
    }
  }
});

test("a cabinet's filters shape what a mic hears", () => {
  const d = [design("sealed")];
  const mic = [[0.3, 1, 10]];
  const plain = stackResponse(d, [at(0)], mic, "rigid", frequencies);
  const lr4 = { kind: "linkwitz-riley", order: 4, frequency: 80 };
  const split = stackResponse(d, [{ ...at(0), highpass: lr4 }, { ...at(0), lowpass: lr4 }], mic, "rigid", frequencies);
  const low = stackResponse(d, [{ ...at(0), lowpass: lr4 }], mic, "rigid", frequencies);
  for (let i = 0; i < plain.freqs.length; i++) {
    // one cabinet through an LR4 high-pass, one in the same place through the low-pass: they
    // sum to an all-pass, so the level is the plain cabinet's
    assert.ok(Math.abs(split.points[0].spl[i] - plain.points[0].spl[i]) < 1e-9);
  }
  const k = plain.freqs.findIndex((f) => f >= 160);
  // an octave above the corner, an LR4 low-pass is about 24.6 dB down
  const drop = plain.points[0].spl[k] - low.points[0].spl[k];
  assert.ok(drop > 22 && drop < 27, `${drop} dB at ${plain.freqs[k]} Hz`);
  assert.throws(() => stackResponse(d, [{ ...at(0), lowpass: { ...lr4, order: 3 } }], mic, "rigid", frequencies), /order 3/);
});

test("a muted cabinet keeps its footprint but is not heard", () => {
  const d = [design("vented")];
  const plane = { frequency: 40, height: 1.2, ground: "rigid", x: [-10, 10], z: [-5, 20], nx: 20, nz: 25 };
  const one = stackField(d, [at(0)], plane);
  const muted = stackField(d, [at(0), { ...at(0, 2), muted: true }], plane);
  assert.deepEqual([...muted.spl], [...one.spl]);
  assert.equal(muted.footprints.length, 2);
  assert.ok(muted.sources.every((s) => s.cabinet === 0));
  const mic = [[0, 1.2, 10]];
  const r = stackResponse(d, [{ ...at(0), muted: true }, at(0, 2)], mic, "rigid", frequencies);
  const alone = stackResponse(d, [at(0, 2)], mic, "rigid", frequencies);
  assert.deepEqual([...r.points[0].spl], [...alone.points[0].spl]);
  assert.equal(r.points[0].flight, alone.points[0].flight);
});

const hall = (absorption = 0.1) => ({
  x: [-6, 6],
  z: [-1, 14],
  height: 5,
  absorption: { floor: absorption, ceiling: absorption, left: absorption, right: absorption, front: absorption, back: absorption },
});

test("in a room, the map and the mics agree, and the map stops at the walls", () => {
  const d = [design("vented")];
  const room = hall();
  const plane = { frequency: 45, height: 1.2, ground: room, x: [-8, 8], z: [-2, 16], nx: 32, nz: 36 };
  const map = stackField(d, [at(0)], plane);
  const cell = (x, z) => map.spl[Math.floor(((z + 2) / 18) * 36) * 32 + Math.floor(((x + 8) / 16) * 32)];
  assert.ok(Number.isNaN(cell(-7, 5)) && Number.isNaN(cell(0, 15)) && Number.isNaN(cell(7.9, -1.9)));
  assert.ok(Number.isFinite(cell(0, 5)) && Number.isFinite(map.top));
  // the cell around (−3.25, 7.75) against a mic there, at the map's frequency
  const r = stackResponse(d, [at(0)], [[-3.25, 1.2, 7.75]], room, { min: 45, max: 90, points: 2 });
  assert.ok(Math.abs(r.points[0].spl[0] - cell(-3.25, 7.75)) < 0.2, `${r.points[0].spl[0]} against ${cell(-3.25, 7.75)}`);
});

test("a room's modes show at the mics, and its absorption tames them", () => {
  const d = [design("sealed")];
  const mic = [[2, 1.2, 9]];
  const range = { min: 20, max: 80, points: 240 };
  const spread = (r) => Math.max(...r.points[0].spl) - Math.min(...r.points[0].spl);
  const open = spread(stackResponse(d, [at(0)], mic, "rigid", range));
  const hard = spread(stackResponse(d, [at(0)], mic, hall(0.05), range));
  const soft = spread(stackResponse(d, [at(0)], mic, hall(0.3), range));
  assert.ok(hard > soft + 3 && soft > open, `${open} ${soft} ${hard} dB`);
});

test("a turned room is the same room", () => {
  // hall() turned a quarter clockwise: its walls along its own axes, its surfaces renamed
  const d = [design("vented")];
  const a = hall();
  a.absorption = { floor: 0.02, ceiling: 0.2, left: 0.05, right: 0.1, front: 0.15, back: 0.25 };
  const turned = {
    ...a,
    rotation: 90,
    x: [a.z[0], a.z[1]],
    z: [-a.x[1], -a.x[0]],
    absorption: { ...a.absorption, left: a.absorption.front, right: a.absorption.back, front: a.absorption.right, back: a.absorption.left },
  };
  const mics = [[2, 1.2, 9], [-4, 1.5, 3]];
  const range = { min: 20, max: 120, points: 40 };
  const [x, y] = [stackResponse(d, [at(0)], mics, a, range), stackResponse(d, [at(0)], mics, turned, range)];
  for (const k of [0, 1]) {
    for (let i = 0; i < range.points; i++) assert.ok(Math.abs(x.points[k].spl[i] - y.points[k].spl[i]) < 1e-6);
  }
  // half a turn, the walls negated
  const half = { ...a, rotation: 180, x: [-a.x[1], -a.x[0]], z: [-a.z[1], -a.z[0]], absorption: { ...a.absorption, left: a.absorption.right, right: a.absorption.left, front: a.absorption.back, back: a.absorption.front } };
  const h = stackResponse(d, [at(0)], mics, half, range);
  for (let i = 0; i < range.points; i++) assert.ok(Math.abs(x.points[0].spl[i] - h.points[0].spl[i]) < 1e-6);
  // the map's grid is in the room's frame: the cell at the mic, against it
  const plane = { frequency: 45, height: 1.2, ground: turned, x: turned.x, z: turned.z, nx: 30, nz: 24 };
  const map = stackField(d, [at(0)], plane);
  // cell (20, 8) is centred on (9.25, −1.75) in the turned room's frame: (1.75, 9.25) in the stack's
  const cell = map.spl[8 * 30 + 20];
  const r = stackResponse(d, [at(0)], [[1.75, 1.2, 9.25]], turned, { min: 45, max: 90, points: 2 });
  assert.ok(Math.abs(r.points[0].spl[0] - cell) < 0.2, `${r.points[0].spl[0]} against ${cell}`);
});

test("a room refuses cabinets and mics outside it, and gives its reverberation", () => {
  const d = [design("sealed")];
  assert.throws(() => stackResponse(d, [at(0, 7)], [[0, 1, 5]], hall(), frequencies), /cabinet 1 is not inside the room/);
  assert.throws(() => stackResponse(d, [at(0)], [[0, 1, 5], [0, 1, 20]], hall(), frequencies), /point 2 is not inside the room/);
  const plane = { frequency: 45, height: 6, ground: hall(), x: [-6, 6], z: [-1, 14], nx: 4, nz: 4 };
  assert.throws(() => stackField(d, [at(0)], plane), /ceiling/);
  const a = roomAcoustics(hall());
  assert.equal(a.volume, 12 * 15 * 5);
  // Sabine: 0.161 V / A, A = 0.1 · 2 · (12·15 + 12·5 + 15·5)
  assert.ok(Math.abs(a.reverberation - (55.26 * 900) / (343 * 63)) < 0.02, a.reverberation);
  assert.ok(a.schroeder > 50 && a.schroeder < 150);
});

test("a design that does not build is reported and left out", () => {
  const bad = { ...design("sealed"), source: "drevezak 1\nenclosure x \"X\"\nchamber c = 3" };
  const [c] = stackCabinets([bad]);
  assert.ok(c.error);
  const m = stackField([bad], [at(0)], { frequency: 50, height: 1, ground: "none", x: [-1, 1], z: [-1, 1], nx: 2, nz: 2 });
  assert.equal(m.sources.length, 0);
});

test("a muted neighbour still moves but has no driven impedance", () => {
  const d = [design("vented")];
  const r = stackResponse(d, [at(0), { ...at(0, 0.8), muted: true }], [], "rigid", frequencies, true);
  const [active, passive] = r.cabinets;
  assert.ok(active.impedance.every((v) => v > 0));
  assert.equal(passive.impedance, null);
  assert.ok(Math.max(...passive.excursion[0]) > 0.001);
  const alone = stackResponse(d, [at(0)], [], "rigid", frequencies, true).cabinets[0];
  assert.ok(active.impedance.some((z, i) => Math.abs(z - alone.impedance[i]) > 1e-4));
});

test("room phase retains the dense sweep's turns and local slope at display frequencies", () => {
  const room = { ...hall(0.15), x: [-8, 8], z: [-2, 18], height: 6 };
  room.absorption.floor = 0.02;
  const sweep = (n, refine) => stackResponse([design("vented")], [at(0)], [[2, 1.2, 9]], room,
    { min: 60, max: 120, points: n + 1 }, true, refine).points[0];
  const turns = (p) => p.phase.reduce((s, v, i, a) => i ? s + ((v - a[i - 1] + 540) % 360 - 180) / 360 : 0, 0);
  const display = sweep(72), dense = sweep(1152), finer = sweep(2304);
  assert.equal(display.phase.length, 73);
  assert.ok(Math.abs(turns(display) - turns(dense)) > 2);
  assert.ok(Math.abs(turns(dense) - turns(finer)) < 1e-8);
  assert.ok(Math.abs((display.unwrapped.at(-1) - display.unwrapped[0]) / 360 - turns(finer)) < 1e-8);
  assert.ok(Math.abs(display.groupDelay[36] - finer.groupDelay[1152]) < 2);
  assert.ok(Math.abs(dense.groupDelay[576] - finer.groupDelay[1152]) < 0.3);
});

test("smoothing a decimated phase keeps rotations larger than half a turn per point", () => {
  const f = Float64Array.from({ length: 72 }, (_, i) => 60 * 2 ** (i / 72));
  const angle = f.map((_, i) => -270 * i);
  const fit = smoothPhase(f, angle, "erb", true);
  assert.ok(fit.groupDelay.every((v) => v > 0));
});
