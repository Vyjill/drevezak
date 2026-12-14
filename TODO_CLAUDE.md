# TODO, reshaped

`TODO.md` turned into work items: the goal, what exists today, the steps, the decisions still open, and the pitfalls. Written 2026-12-14 against the v1 code. Once an item is decided, it moves into a plan doc (`docs/gui-v2.md` or similar) and its decision log.

## Overview

| # | Item | Rough size | Depends on |
|---|---|---|---|
| 1 | Smaller app download | Hours | — |
| 2 | Full-screen charts with zoom and pan | Done 2026-12-14 | — |
| 3 | Paraflex enclosures (no Y matrix needed) | Split-path type done 2026-12-14; other layouts open | — |
| 4 | Enclosure language: design doc | Done 2026-12-14 | 3: the language must express it |
| 5 | Enclosure language: interpreter, built-in types ported | First slice done 2026-12-14 (simple boxes); port open | 4 |
| 6 | Enclosure editor in the app | Done 2026-12-14 for the slice; completion, hover, source map open | 5; 1 (lazy loading) |

Items 1 and 2 are independent quick wins. Items 3–6 change the architecture: the enclosure types stop being Rust code.

---

## 1. Smaller app download

**Goal:** smaller installers, and a faster start.

**Today** (`app/dist`, measured):

| Asset | Raw | gzip |
|---|---|---|
| JS bundle (Svelte, uPlot, three.js, app) | 749 KB | 207 KB |
| WASM solver | 533 KB | 165 KB |

**Tree-shaking already happens:** Vite's production build does it. There is nothing to switch on.

**`import()` does not shrink the installer:** Tauri embeds every chunk in the binary, lazy ones included. Dynamic imports only help:
- startup time: less JS to parse before the first paint;
- a hosted web version, if there is one: the 3D code downloads only when needed.

**Steps, by expected gain:**
1. Measure first: the installer's size against the Rust binary's and the assets'. For the JS, `rollup-plugin-visualizer` (MIT). For the WASM, `twiggy`.
2. Give the Tauri shell a release profile. `app/src-tauri` is outside the workspace, so the workspace's `lto` and `codegen-units = 1` do not apply to it. The shell runs no Rust commands, so size matters more than speed there:
   ```toml
   [profile.release]
   codegen-units = 1
   lto = true
   opt-level = "s"
   panic = "abort"
   strip = true
   ```
3. Run `wasm-opt -Oz` (binaryen) in `scripts/build-wasm.mjs`. Typical gain: 10–30 %. CI needs binaryen too.
4. Optionally `opt-level = "s"` for the WASM build, through a custom profile. Check that a 500-frequency solve stays around 1 ms: size-optimised numeric code can be slower.
5. Lazy-load `View3D` (three.js, most of the JS bundle) with `import()`. Later, the editor (item 6) the same way.

**Decision for you:** does "sent over the internet" mean only the installers, or also a hosted web version? Step 5 matters only for the latter, and for startup time.

---

## 2. Full-screen charts with zoom and pan

**Goal:** open one chart full screen, zoom and pan it, close it, back to the main screen.

**Today** (`app/src/components/Charts.svelte`):
- uPlot charts in a grid, cursors synced (`sync: { key: "drevezak" }`).
- Drag-zoom disabled (`drag: { x: false, y: false }`).
- The x range is pinned to the frequency range by a `range` function (line 213). It runs on every `setData`, so on every slider move: a zoom stored anywhere else gets reset.

**Steps:**
1. A maximise button in each chart's caption. A plain click on the chart would clash with the cursor; double-click is uPlot's "reset zoom".
2. An overlay with one large chart: the same data, still updating live with the sliders.
3. Zoom:
   - box zoom: uPlot's own, with `cursor.drag` enabled;
   - wheel zoom around the pointer, and drag to pan: a small plugin, as in uPlot's demos.
4. Keep the zoom state in the `range` functions, so live updates do not reset it. On the log x axis, zoom and pan in log space.
5. Reset button and double-click to fit. Esc closes.

**Ideas:**
- The same maximise for the section, the diagram and the 3D view: the mechanism is the same.
- The PNG export planned for v1.1 fits naturally in the full-screen view.

**Status (2026-12-14): done** in `Charts.svelte`, as in the steps above, with these choices:
- The chart covers the main area, not the window: the sliders stay usable while zoomed.
- Pan is right-drag, as in the 3D view. A drag along one axis zooms that axis only.
- The zoom resets each time a chart opens (the open decision; say if you want it kept per chart).
- An x zoom refits the level to the frequencies on screen.
- Fixed on the way: uPlot's log-axis label filter assumes a vertical axis, so the frequency axes only ever labelled 10, 100, 1k. Ticks and labels are now our own: 1–9 × 10ⁿ, round steps when zoomed closer, labels placed where they fit.

Not done: the same full-screen view for the section, diagram and 3D view; PNG export (v1.1).

---

## 3. Paraflex enclosures

**Goal:** simulate paraflexes. Example: the C-2D Pro 1x15 kickbin.

### What a paraflex is

- Two quarter-wave resonator paths, one on each face of the cone, which join before one shared mouth. Typically the front feeds a short, high-tuned path; the rear, a long, folded, low-tuned one.
- No chambers: only duct segments, usually modelled as cylindrical.
- Hornresp models four variants, PH1 to PH4. PH1, as the 00 Simulator docs describe it:
  - main path: H1 to H4, closed at the start of H1, radiating at the end of H4;
  - auxiliary path: H5 to H7, closed at the start of H5;
  - driver between S2 on the main path and S7 on the auxiliary path;
  - H7 rejoins the main path at S4.

  PH2 to PH4 move these connection points.

### The C-2D Pro 1x15

Second-hand facts: they come from search-engine summaries. diyaudio blocks automated reads, and the plan page needs JavaScript.
- A Paraflex kickbin (kick-drum range, not a sub). It belongs to the "split-path symmetrical" C-2 family: C-2A (sub), C-2D (kickbin), C-2E (sub).
- 184 L, 70–450 Hz, RCF MB15N401 recommended, needs EQ around 175 Hz.
- A 2x15 version exists. The designer is likely HOQS: a plan titled "HOQS Paraflex Type C" exists. Not confirmed for the C-2D.
- Dimensions: not found.

### No Y matrix needed

- The junctions are nodes where three ducts meet. MNA takes any number of elements per node.
- A closed end is a node with one duct only: its continuity equation forces zero flow.
- **Checked:** a PH1 network built from today's `Duct`, `Driver` and `Radiator` elements solves over 10 Hz–1 kHz, every value finite, exact half-wave frequencies included. The dimensions were invented, and nothing was compared with Hornresp yet.

A Y or N-port element would only matter for other cases. Keep it out until one comes up:
- mutual radiation between nearby mouths (stacked cabinets, two mouths on one cabinet);
- an element measured or computed by FEM.

### Status (2026-12-14)

- **Done: `paraflex.rs`, a split-path paraflex** (the C-2 family's layout), drawn as a top view. Neutral defaults in the repo. The C-2D's dimensions live in a private project (`drevezak-private/c2d-pro-15.json`), opened from "Private designs…" in local builds.
- **Checked against the C-2D plan** (private, in `designs/`): the type reproduces the scratch model exactly. That model sits within about 1 dB of the plan's own simulation from 50 to 250 Hz.

### What is missing

- **Other layouts:** PH1 to PH4 as a topology choice, in Rust or in the language of items 4–6.
- **The diagram:** its tree layout lists loop-closing elements in an "Also connected: …" line (`Diagram.svelte:225`). In a paraflex the front and rear paths merge at S4, a loop through the driver. That merge is the design's main feature, so it needs a real drawing.
- **Conical or exponential segments,** if a design needs them (planned for v2). `Par` covers linear area tapers.

---

## 4–6. Enclosure description language

**Goal:** enclosures defined as text, not Rust. Created and edited in the app, with a live preview.

### What it replaces

The `Enclosure` trait in `drevezak-cabinets` (`schema`, `build`, `drag`), one Rust file per family. The language must produce the same outputs:
- the parameter schema (unit, range, default, help), which drives the sliders;
- the `NetworkSpec`, which drives the solver and the diagram;
- the section polygons with their z ranges, which drive the 2D and 3D views;
- the handles, the read-outs and the warnings.

It also changes a v1 decision: "Adding an enclosure type means writing Rust only".

### Requirements (from `TODO.md`)

- One description gives both the geometry and the acoustic network, with little repetition.
- Parameters are declared in the file and editable live in the main window.
- Typing in the left panel updates the 2D, 3D and diagram live.
- The editor has syntax highlighting, completion, and docs on hover or when a function is typed.
- OK saves the enclosure and returns to the main window with its sliders.

### Step 4: design doc first (`docs/enclosure-language.md`)

This is the first request in `TODO.md`. **Written 2026-12-14, as a proposal: see the doc.** It had to settle:

- **No repetition.** Declare each acoustic element together with its shape, and derive the solver values from the shape:
  - chamber volume = polygon area × box width;
  - duct area and length = its channel's;
  - Par segment = its two end sections.

  Walls can be implicit: the box minus the air regions.

  Strawman, only to show the principle:
  ```
  param depth = 600 mm [300..1200] "Inside depth"
  chamber rear = rect(0, slot, width, depth)       # volume from the shape
  duct port = channel(rear.left, out, h: slot)     # area and length from the shape
  ```
- **Modelling stays explicit.** Geometry alone cannot say whether a region is a lumped chamber, a duct or a Par segment. Today the hand-written types make that choice; the language must let the author make it.
- **Parameters, units and expressions.** mm, L and cm² in the source; SI going to the solver.
- **Handles.** A handle moving one parameter is easy. The X1 slope end moves two at once. A generic way: a handle is a point expression plus the parameters it sets, solved numerically (a 2-unknown Newton step).
- **Read-outs needing the solver.** The RLH tuning solves X(f) = 1/(ωC). The language needs built-ins that call the solver.
- **Repetition.** Folded horns have N folds, and mirrored layouts repeat. Functions, bounded loops, and a mirror operation.
- **Versioning.** Projects store the source, with a language version line.
- **Safety.** Shared enclosure files are code. No I/O, and evaluation bounded by a step budget ("fuel"), so opening someone else's file is safe.
- **Acceptance test.** Every current type (sealed through F1, plus the RLH) rewritten in the language reproduces `fixture.json` at today's tolerances. If one cannot be written cleanly, the design is not done.

### Implementation options

| Option | For | Against |
|---|---|---|
| Custom declarative DSL, parser in Rust (hand-written, or `chumsky`/`winnow`) | Full control of error recovery, spans, completion and hover; native syntax for units (`600 mm`) | A parser and an evaluator to write and maintain |
| Starlark (`starlark-rust`, Apache-2.0) | Python-like; hermetic and deterministic by design; loops and functions; ships an LSP | Units and geometry only as library calls; heavier WASM; its LSP needs adapting to an in-browser API; wasm32 support not verified |
| Rhai (MIT/Apache-2.0) | Easy to embed; runs in WASM | Little tooling for completion and hover; JS-like syntax |
| TOML/YAML plus expression strings | No parser to write | Awkward geometry; no reuse; no editor help inside the strings |

**Recommendation: a small custom DSL.** The editor features (live diagnostics, completion, hover) need spans and error recovery that you control, and the domain is small. Starlark is the fallback if general-purpose programming turns out to be necessary.

### Step 5: interpreter and built-in types

**Status (2026-12-14):** `crates/drevezak-lang` runs a first slice: parameters, units, geometry, chambers, ducts, vents, drivers, read-outs, warnings, handles, presets, three templates. Not ported yet: the built-in types (they need `line`, `par`, `channel`). What is in and how it differs from the design: `docs/enclosure-language.md`, "The first slice".

1. A new crate (`drevezak-lang`, MIT-0), pure Rust. It emits what the `Enclosure` trait emits today, so the bindings and the frontend change little:
   - WASM `evaluate` takes the source instead of a type name;
   - the Python bindings get it too, for scripting.
2. Port the built-in types to the language. The existing fixtures become the interpreter's tests.

**Decision for you:** after the port, delete the Rust types or keep them? Deleting them means one code path. Keeping them gives a reference while the language matures.

### Step 6: editor and app flow

**Status (2026-12-14):** built as planned below, with these choices: Save keeps the editor open; highlighting is a small JS tokenizer, not tokens from Rust; `analyze` takes no cursor yet (no completion or hover). Decisions: `docs/gui-v1.md`.

**Do not write an editor from scratch.** Selection, IME, undo, accessibility and scrolling are where homemade editors fail: months of work.

| Editor | Notes |
|---|---|
| CodeMirror 6 (MIT) | Modular: take only highlighting, autocomplete, lint and hover tooltips. That is the "VS Code-like, with just what's needed" asked for. |
| Monaco (MIT) | VS Code's own editor. Several MB: the opposite of light. |

**Recommendation: CodeMirror 6, loaded with `import()` when the editor opens.**

**Language smarts come from Rust:** one stateless WASM call, `analyze(source, cursor)`, returns the diagnostics with their spans, the completions and the hover docs. The frontend stays free of language logic, as it is free of acoustics today.
- Highlighting: a small Lezer grammar, or tokens from Rust.
- Pitfall: two grammars drift apart. Rust tokens avoid that.

**Live preview:**
- Evaluate on each keystroke; debounce if needed.
- On an error, keep the last valid preview and show the diagnostics. Never blank the views.

**Flow:** "New enclosure" or "Edit" opens the editor view: text on the left; 2D, 3D and diagram on the right. OK saves and returns to the main window.

**Storage, as for drivers:**
- the source inside the project file, so a project stays self-contained;
- a user library in the app-data folder.

**Idea:** click an element in the diagram or the section to jump to its source line. The spans make it cheap.

---

## Questions for you

1. Item 1: installers only, or also a hosted web version?
2. Item 2: the zoom resets when a chart opens (my default). Keep it per chart instead?
3. Item 3: is there a Hornresp file or a set of measurements for one paraflex (the C-2D?) to validate against? Which of PH1 to PH4 do you want?
4. Item 5: keep the Rust enclosure types after the port, or delete them?
