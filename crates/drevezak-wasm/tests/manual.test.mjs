// The user manual's numbers, from the same calls the app makes. Run after make wasm:
//     node --test crates/drevezak-wasm/tests/*.test.mjs
// - docs/sphinx/_generated/math/*.json: what the mathematics notebooks recompute and check
//   themselves against. Like the reference pages cargo test writes, a stale file is rewritten,
//   then the test fails: check the diff, rebuild the docs (the notebooks must still agree), commit.
// - The numbers the hand-written pages quote: a test fails when the app no longer gives them.
import assert from "node:assert/strict";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { test } from "node:test";

import {
  builtinDrivers,
  enclosureTemplates,
  enclosureTypes,
  evaluate,
  initSync,
  roomAcoustics,
  solve,
  stackCabinets,
  stackField,
  stackResponse,
} from "../pkg/drevezak_wasm.js";

initSync({ module: readFileSync(new URL("../pkg/drevezak_wasm_bg.wasm", import.meta.url)) });
const docs = new URL("../../../docs/sphinx/", import.meta.url);
const vented = enclosureTypes().find((t) => t.id === "vented");
const driver = builtinDrivers()[0];

/** The app's default frequency range: 10 to 500 Hz, 72 points per octave. */
const DEFAULT_RANGE = { min: 10, max: 500, points: Math.round(72 * Math.log2(500 / 10)) };

/** Returns a new project's Vented box, `values` changed, at drive `drive`. */
function project(values = {}, drive = { mode: "volts", level: 2.83, cabinets: 1 }) {
  return {
    enclosure: "vented",
    values: { ...vented.presets[0].values, ...values },
    driver,
    drive,
    losses: { ql: 7, qp: 100 },
    frequencies: DEFAULT_RANGE,
  };
}

/** Returns `x` as plain JSON values: typed arrays as arrays, numbers to 12 significant digits. */
function plain(x) {
  if (typeof x === "number") return Number.isFinite(x) ? Number(x.toPrecision(12)) : null;
  if (ArrayBuffer.isView(x) || Array.isArray(x)) return Array.from(x, plain);
  if (x && typeof x === "object") return Object.fromEntries(Object.entries(x).map(([k, v]) => [k, plain(v)]));
  return x;
}

/** Returns `x` as JSON, an object per line down to `depth`, arrays of numbers on one line. */
function json(x, depth = 0) {
  const pad = "  ".repeat(depth + 1);
  if (Array.isArray(x) && x.some((v) => v !== null && typeof v === "object")) {
    return `[\n${x.map((v) => pad + json(v, depth + 1)).join(",\n")}\n${"  ".repeat(depth)}]`;
  }
  if (x && typeof x === "object" && !Array.isArray(x)) {
    const lines = Object.entries(x).map(([k, v]) => `${pad}${JSON.stringify(k)}: ${json(v, depth + 1)}`);
    return `{\n${lines.join(",\n")}\n${"  ".repeat(depth)}}`;
  }
  return JSON.stringify(x);
}

/** The Cabinet tab at the defaults: inputs, network and every chart; and the radiation
 * impedance of rectangular openings, read off a driver loaded by one: p / U at its node. */
function cabinetData() {
  const p = project();
  const ev = evaluate(p);
  assert.equal(ev.error, null);
  const driver = ev.network.elements.find((e) => e.type === "driver").driver;
  const freqs = Array.from({ length: 25 }, (_, i) => 10 * 50 ** (i / 24));
  // an X1's 80 mm × 1.14 m slot, four of them joined end to end, a 300 mm square
  const pistons = [[0.0912, 0.08], [0.3648, 0.08], [0.09, 0.3]].map(([area, side]) => {
    const spec = { elements: [
      { type: "driver", front: "mouth", rear: "box", driver },
      { type: "chamber", node: "box", volume: 0.1 },
      { type: "radiator", node: "mouth", area, side, name: "opening" },
    ] };
    const s = solve(spec, freqs, 2.83);
    const [p, u] = [s.pressure.mouth, s.flow[2]];
    const z = Array.from(freqs, (_, i) => {
      const d = u.re[i] ** 2 + u.im[i] ** 2;
      return [(p.re[i] * u.re[i] + p.im[i] * u.im[i]) / d, (p.im[i] * u.re[i] - p.re[i] * u.im[i]) / d];
    });
    return { area, side, z };
  });
  return {
    project: p, voltage: ev.voltage, network: ev.network, readouts: ev.readouts, charts: ev.charts,
    pistons: { freqs, openings: pistons },
  };
}

/** A stack of four default Vented boxes: inputs, placed openings, a map and mics outdoors and in a room, decoupled and coupled. */
function stackData() {
  const design = { ...project(), frequencies: { min: 20, max: 200, points: 80 } };
  // the network the stack solves: the built-in type's port to the language, for one cabinet
  const port = enclosureTemplates().find((t) => t.name === "Built-in: Vented (bass reflex)");
  const ported = evaluate({ ...design, source: port.source });
  assert.equal(ported.error, null);
  const filters = {
    highpass: { kind: "butterworth", order: 2, frequency: 30 },
    lowpass: { kind: "linkwitz-riley", order: 4, frequency: 100 },
  };
  const placements = [
    { design: 0, x: -0.6, y: 0, setback: 0, reversed: false, rotation: 0, ...filters, muted: false },
    { design: 0, x: 0, y: 0, setback: 0, reversed: false, rotation: 0, ...filters, muted: false },
    { design: 0, x: -0.37, y: 0.73, setback: 0, reversed: false, rotation: 1, ...filters, muted: false },
    {
      design: 0, x: -0.3, y: 0, setback: 1, reversed: true, rotation: 0,
      highpass: null, lowpass: { kind: "butterworth", order: 4, frequency: 80 }, muted: false,
    },
  ];
  const room = {
    x: [-8, 8], z: [-2, 18], height: 6, rotation: 10,
    absorption: { floor: 0.02, ceiling: 0.15, left: 0.15, right: 0.15, front: 0.15, back: 0.15 },
  };
  const plane = { frequency: 63, height: 1.2, ground: "rigid", x: [-15, 15], z: [-7.5, 30], nx: 40, nz: 50 };
  const roomPlane = { ...plane, ground: room, x: room.x, z: room.z, nx: 32, nz: 40 };
  const mics = [[0, 1.2, 10], [10, 1.2, 0], [0, 1.2, -10]];
  const roomMics = [[0, 1.2, 10], [6, 1.2, 4]];
  const designs = [design];
  // The independent notebook differentiates on its own explicit 80-point grid.
  const response = (points, ground, coupled = false) => {
    const { freqs, points: curves } = stackResponse(designs, placements, points, ground, design.frequencies, coupled, false);
    return { freqs, points: curves };
  };
  return {
    designs,
    voltage: ported.voltage,
    network: ported.network,
    // what the notebook reads: the 3D view's section and frame stay out
    cabinets: stackCabinets(designs).map(({ size, openings, error }) => ({ size, openings, error })),
    placements,
    map: { plane, ...stackField(designs, placements, plane) },
    mics: {
      at: mics,
      rigid: response(mics, "rigid"),
      none: response(mics, "none"),
    },
    coupled: {
      map: stackField(designs, placements, { ...plane, coupled: true }),
      rigid: response(mics, "rigid", true),
      none: response(mics, "none", true),
    },
    room: {
      box: room,
      acoustics: roomAcoustics(room),
      map: { plane: roomPlane, ...stackField(designs, placements, roomPlane) },
      mics: { at: roomMics, ...response(roomMics, room) },
      coupled: {
        map: stackField(designs, placements, { ...roomPlane, coupled: true }),
        mics: response(roomMics, room, true),
      },
    },
  };
}

/** Packed cabinets: the X1 at one and four cabinets (networks, read-outs), and per type, what
 * packing four cabinets changes in each model: the Cabinet tab's count, ×4 − (×1 + 12 dB), and the
 * coupled stack's, coupled − decoupled less one cabinet's own, for four default cabinets packed
 * along the extrusion on rigid ground, a mic on the ground 10 m ahead. */
function packingData() {
  const range = { min: 20, max: 120, points: 187 };
  const design = (id, n) => ({
    ...project(), enclosure: id, values: enclosureTypes().find((t) => t.id === id).presets[0].values,
    drive: { mode: "volts", level: 2.83, cabinets: n }, frequencies: range,
  });
  const x1 = Object.fromEntries([1, 4].map((n) => {
    const ev = evaluate(design("x1", n));
    return [n, { network: ev.network, readouts: ev.readouts }];
  }));
  const types = enclosureTypes().map((t) => {
    const [box] = stackCabinets([design(t.id, 1)]);
    // the extrusion's direction in the stack: across for side sections, up for plan sections,
    // back for a front section
    const front = evaluate(design(t.id, 1)).section.front;
    const axis = { right: "across", left: "across", up: "up", down: "up", out: "back" }[front];
    const placements = [0, 1, 2, 3].map((i) => ({
      design: 0, x: axis === "across" ? (i - 2) * box.size[0] : -box.size[0] / 2, y: axis === "up" ? i * box.size[1] : 0,
      setback: axis === "back" ? i * box.size[2] : 0, reversed: false, rotation: 0, muted: false,
    }));
    const spl = (cabinets, ground, coupled) =>
      stackResponse([design(t.id, 1)], cabinets, [[0, 0, 10]], ground, range, coupled).points[0].spl;
    const stack = (ground) => ({
      one: [false, true].map((c) => spl(placements.slice(0, 1), ground, c)),
      four: [false, true].map((c) => spl(placements, ground, c)),
    });
    return {
      id: t.id, name: t.name, axis,
      tab: [1, 4].map((n) => evaluate(design(t.id, n)).charts.spl),
      stack: { none: stack("none"), rigid: stack("rigid") },
    };
  });
  // two packed one-driver X1s against one two-driver X1, both in the stack: [decoupled, coupled]
  const drivers = (n) => ({ ...design("x1", 1), values: { ...design("x1", 1).values, drivers: n } });
  const at = (x) => ({ design: 0, x, y: 0, setback: 0, reversed: false, rotation: 0, muted: false });
  const [narrow] = stackCabinets([drivers(1)]);
  const [wide] = stackCabinets([drivers(2)]);
  const spl = (d, placed) =>
    [false, true].map((c) => stackResponse([d], placed, [[0, 0, 10]], "rigid", range, c).points[0].spl);
  const split = {
    packed: { width: 2 * narrow.size[0], spl: spl(drivers(1), [at(-narrow.size[0]), at(0)]) },
    wide: { width: wide.size[0], spl: spl(drivers(2), [at(-wide.size[0] / 2)]) },
  };
  return { freqs: evaluate(design("sealed", 1)).charts.freqs, x1, types, split };
}

test("the data of the mathematics notebooks are up to date", () => {
  const dir = new URL("_generated/math/", docs);
  mkdirSync(dir, { recursive: true });
  const stale = [];
  for (const [name, data] of [["cabinet.json", cabinetData()], ["stack.json", stackData()], ["packing.json", packingData()]]) {
    const file = new URL(name, dir);
    const text = json(plain(data)) + "\n";
    let old = "";
    try {
      old = readFileSync(file, "utf8").replaceAll("\r\n", "\n");
    } catch {}
    if (old !== text) {
      writeFileSync(file, text);
      stale.push(name);
    }
  }
  assert.deepEqual(stale, [], "rewrote stale files in docs/sphinx/_generated/math: check them, run make docs, commit them");
});

test("the first-design tutorial quotes the app's numbers", () => {
  const page = readFileSync(new URL("getting-started/first-design.md", docs), "utf8");
  const quotes = (text) => assert.ok(page.includes(text), `first-design.md should say: ${text}`);
  const v = vented.presets[0].values;
  quotes(`The defaults are a ${v.volume * 1e3} L box tuned to ${v.fb} Hz with two ${v.port_d * 1e3} mm ports.`);
  assert.equal(v.ports, 2);
  const port = (ev) => ev.readouts.find((r) => r.label === "Port").value.match(/(\d+) mm long/)[1];
  const base = evaluate(project());
  quotes(`(${port(base)} mm here)`);
  const low = evaluate(project({ fb: 28 }));
  quotes(`drag **Tuning** down to 28 Hz`);
  quotes(`the port grows to ${port(low)} mm`);
  const bend = "Port longer than its chamber is deep: it needs a bend";
  assert.ok(low.warnings.includes(bend) && !base.warnings.includes(bend));
  quotes(`*${bend}*`);
  quotes(`At the default ${project().drive.level} V`);
  quotes(`the level to \`${driver.Pe}\` (the driver's rated power)`);

  // at full power: the cone passes Xmax below the tuning, the ports pass 17 m/s around it
  const hard = evaluate(project({}, { mode: "watts", level: driver.Pe, cabinets: 1 })).charts;
  const below = hard.freqs.findIndex((f) => f >= 20);
  assert.ok(hard.excursion[0][below] > 2 * driver.Xmax);
  const vents = hard.outlets.find((o) => o.name === "port").airVelocity;
  const at = (f) => vents[hard.freqs.findIndex((x) => x >= f)];
  assert.ok(at(v.fb) > 17 && at(100) < 17);

  // a bigger box goes deeper: lower −6 dB point
  const f6 = (c) => c.freqs[c.spl.findIndex((l) => l > c.spl[c.freqs.findIndex((f) => f >= 100)] - 6)];
  assert.ok(f6(evaluate(project({ volume: 0.2 })).charts) < f6(base.charts));
});

test("the drive page quotes the default read-out", () => {
  const page = readFileSync(new URL("cabinet/drive.md", docs), "utf8");
  const drive = evaluate(project()).readouts.find((r) => r.label === "Drive per cabinet");
  assert.ok(page.includes(`"Drive per cabinet: ${drive.value}"`), drive.value);
});

test("the map page quotes what coupling changes", () => {
  const page = readFileSync(new URL("stack/map.md", docs), "utf8");
  // the largest |coupled − decoupled| (dB) for four default cabinets of type `id` side by side on
  // the ground, at a mic on the ground 10 m ahead: [20–120 Hz, 120–500 Hz]
  const change = (id, ground) => {
    const design = { ...project(), enclosure: id, values: enclosureTypes().find((t) => t.id === id).presets[0].values };
    const [box] = stackCabinets([design]);
    const placements = [0, 1, 2, 3].map((i) => ({
      design: 0, x: (i - 2) * box.size[0], y: 0, setback: 0, reversed: false, rotation: 0, muted: false,
    }));
    const at = (coupled) => stackResponse([design], placements, [[0, 0, 10]], ground, DEFAULT_RANGE, coupled);
    const [alone, together] = [at(false), at(true)];
    const worst = (lo, hi) => Math.max(...Array.from(alone.freqs).flatMap((f, i) =>
      f >= lo && f <= hi ? [Math.abs(together.points[0].spl[i] - alone.points[0].spl[i])] : []));
    return [worst(20, 120), worst(120, 500)];
  };
  const db = (xs) => {
    const [lo, hi] = [Math.min(...xs), Math.max(...xs)].map((x) => x.toFixed(1));
    return lo === hi ? `${lo} dB` : `${lo} to ${hi} dB`;
  };
  const rows = [
    ["Sealed", ["sealed"]],
    ["Vented", ["vented"]],
    ["4th- and 6th-order bandpass", ["bandpass4", "bandpass6"]],
    ["Rear-loaded and tapped horns, paraflex, X1, mirrored X1, MTB, F1", ["rlh", "th", "paraflex", "x1", "mirrored", "mtb", "f1"]],
  ];
  for (const [label, ids] of rows) {
    const rigid = ids.map((id) => change(id, "rigid"));
    const row = `| ${label} | ${db(rigid.map((c) => c[0]))} | ${db(rigid.map((c) => c[1]))} |`;
    assert.ok(page.includes(row), `stack/map.md should say: ${row}`);
    // "in free field the change is 0.3 to 0.6 times as large" (below 120 Hz)
    ids.forEach((id, i) => {
      const ratio = change(id, "none")[0] / rigid[i][0];
      assert.ok(ratio >= 0.25 && ratio < 0.65, `${id}: ${ratio}`);
    });
  }
});
