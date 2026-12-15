// The enclosure language through the WASM build: templates, analyze, evaluate and drag from
// a source, and the editor services. Run after make wasm:
//     node --test crates/drevezak-wasm/tests/*.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import {
  analyze,
  builtinDrivers,
  complete,
  drag,
  enclosureTemplates,
  evaluate,
  hover,
  initSync,
  signatureHelp,
} from "../pkg/drevezak_wasm.js";

initSync({ module: readFileSync(new URL("../pkg/drevezak_wasm_bg.wasm", import.meta.url)) });
const templates = enclosureTemplates();
const driver = builtinDrivers()[0];

function project(source, values = {}) {
  return {
    enclosure: "user",
    source,
    values,
    driver,
    drive: { mode: "volts", level: 2.83, cabinets: 1 },
    losses: { ql: 7, qp: 100 },
    frequencies: { min: 10, max: 500, points: 100 },
  };
}

test("every template analyzes clean and solves", () => {
  assert.ok(templates.length >= 3);
  for (const t of templates) {
    const a = analyze(t.source);
    assert.deepEqual(a.diagnostics, [], t.name);
    assert.ok(a.schema.params.length > 0 && a.schema.presets[0].values, t.name);
    const e = evaluate(project(t.source, a.schema.presets[0].values));
    assert.equal(e.error, null, t.name);
    assert.ok(e.charts.spl.length === 100 && e.section.shapes.length > 0 && e.handles.length > 0, t.name);
  }
});

test("diagnostics count UTF-16 units, as CodeMirror does", () => {
  const src = 'enclosure x "Ø × Ω"\nlet y = 1 mm + 1 L\n';
  const a = analyze(src);
  const plus = a.diagnostics.find((d) => d.message.startsWith("Cannot add"));
  assert.equal(src.slice(plus.from, plus.to), "+");
  assert.equal(plus.severity, "error");
  assert.equal(a.schema.params.length, 0);
});

test("a source with errors gives an empty build and its first error", () => {
  const e = evaluate(project('enclosure x "X"\nlet y = nope\n'));
  assert.equal(e.charts, null);
  assert.match(e.error, /Unknown name `nope`|No driver/);
  assert.deepEqual(e.section.shapes, []);
  assert.equal(analyze("chamber").schema, null);
});

test("drag moves a source's parameters", () => {
  const slot = templates.find((t) => t.name.startsWith("Slot"));
  const v = drag(project(slot.source), "slot_corner", 0.4, 0.1);
  assert.ok(Math.abs(v.slot_l - 0.218) < 1e-9 && Math.abs(v.slot_h - 0.091) < 1e-9, JSON.stringify(v));
});

test("editor services take and give UTF-16 offsets", () => {
  const head = 'enclosure x "Ø × Ω"\nparam d "D" = 400 mm in 100..900\nextrude 500 mm\nchamber c = rect((0, 0), (d, d))\n';
  const src = `${head}let v = c.vo`;
  const c = complete(project(src), src.length);
  assert.equal(c.from, src.length - 2);
  const volume = c.items.find((i) => i.label === "volume");
  assert.equal(volume.kind, "field");
  assert.match(volume.detail, / L$/);
  const at = src.indexOf("rect") + 1;
  const h = hover(project(src), at);
  assert.deepEqual([h.from, h.to, h.title], [at - 1, at + 3, "rect(a, b)"]);
  const sig = signatureHelp(src, src.indexOf("(d, d)"));
  assert.deepEqual([sig.name, sig.active], ["rect", 1]);
  assert.equal(signatureHelp(src, src.length), null);
});

test("editor services stay fast on the largest built-in type", () => {
  const t = templates.reduce((a, b) => (b.source.length > a.source.length ? b : a));
  const values = analyze(t.source).schema.presets[0].values;
  const pos = t.source.lastIndexOf("\n", t.source.length - 2);
  const start = performance.now();
  for (let i = 0; i < 20; i++) {
    complete(project(t.source, values), pos);
    hover(project(t.source, values), pos - 3);
  }
  const ms = (performance.now() - start) / 20;
  assert.ok(ms < 20, `${t.name}: ${ms.toFixed(2)} ms per completion and hover`);
});
