# TODO, reshaped

`TODO.md` turned into work items: the goal, what exists today, the steps, the decisions still open, and the pitfalls. Written 2026-12-14 against the v1 code. Once an item is decided, it moves into a plan doc (`docs/gui-v2.md` or similar) and its decision log.

## Overview

| # | Item | Rough size | Depends on |
|---|---|---|---|
| 1 | Smaller app download | Hours | — |
| 2 | Full-screen charts with zoom and pan | Done 2026-12-14 | — |
| 3 | Paraflex enclosures (no Y matrix needed) | Split-path type done 2026-12-14; other layouts open | — |
| 4 | Enclosure language: design doc | Done 2026-12-14 | 3: the language must express it |
| 5 | Enclosure language: interpreter, built-in types ported | Done 2026-12-15: all ten types ported and checked; the app still runs the Rust types | 4 |
| 6 | Enclosure editor in the app | Done 2026-12-15: completions, parameter hints, hover docs, linked views | 5; 1 (lazy loading) |
| 7 | Stacks: arrays, DSP, sound field, ground, rooms | Weeks, in six phases | 5 (radiator positions in user types) |

Items 1 and 2 are independent quick wins. Items 3–6 change the architecture: the enclosure types stop being Rust code. Item 7 adds a second kind of document, the stack, built from cabinet projects.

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
- mutual radiation between nearby mouths (stacked cabinets, two mouths on one cabinet): item 7 brings it in;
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

**Status (2026-12-15):** `crates/drevezak-lang` describes every built-in type (`enclosures/*.dvz`); `parity.rs` checks each against its Rust type (charts, read-outs, warnings, handles, section, drags). The editor offers them as "Built-in: …" templates. The app still runs the Rust types. What is in and how it differs from the design: `docs/enclosure-language.md`, "What is implemented".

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

## 7. Stacks: arrays, DSP, sound field, ground, rooms

**Goal:** place several cabinets, of one design or of several, and simulate them together. Added to `TODO.md` on 2026-12-14.
- A canvas: cabinets snap against each other; spacers set exact gaps.
- Open field: the lobes at each frequency, and the coupling between cabinets.
- A DSP chain per cabinet or group: LR high- and low-pass, bells, with the phase they add. Use case: aligning kick bins with subs.
- A top view of the SPL field at one frequency, with a frequency slider.
- A mic you move in 2D or 3D, with the SPL at that point.
- Ground types (reflections), then rooms.
- No FEM unless nothing else works.

### Today

- One design at a time. The drive's cabinet count packs N identical cabinets into one network: radiator counts × N, and `joined` mouths (full-width slots) merge into one opening N times larger. That is the only coupling modelled.
- Radiators have no position. `charts.rs`: "Outlets add as if they were at the same point". The port and cone of one vented box are summed with no path difference.
- Every radiator is a flanged piston in half-space, and SPL is at 1 m in half-space. That half-space is the ground: the cabinet sits on rigid ground.
- The solver already returns each radiator's complex volume velocity U(f), phase included: the field needs nothing more from the network.
- The WASM runs on the main thread, ~1 ms per solve.

### The model, without FEM

- **Sources:** each radiator is a monopole at its position. p(r) = Σ jωρ·Uᵢ·e^(−jkrᵢ) / (4π·rᵢ). Superposition gives the lobes, comb filtering, and cardioid and end-fire arrays.
- **Large mouths:** a 0.6 m slot at 450 Hz is 0.8 λ wide. Split it into several monopoles along its length; one point source misses its directivity.
- **Ground:** an image source mirrored under the ground, times a reflection coefficient R. Rigid ground: R = 1, and a source on the ground gives today's half-space SPL exactly.
- **Real grounds:** ground impedance from flow resistivity (Delany–Bazley 1970, or Miki 1990). Grass is soft; asphalt is close to rigid.
  - A plane-wave R(θ) is simple. At grazing incidence it needs the spherical-wave correction (Weyl–van der Pol). Grazing is the usual case: sources on the ground, a mic far off at ear height.
  - At sub frequencies most grounds are nearly rigid. Expect visible differences only at long range.
- **Rooms:** image sources of several planes; a shoebox room is six of them.
  - Method: image sources (Allen & Berkley 1979), with absorption per wall.
  - Pitfall: a lightly damped room needs many image orders at low frequencies. A modal sum is the shoebox alternative there.
  - Non-rectangular rooms need visibility checks on each image, or BEM. Out of scope at first.
- **Where it breaks:** cabinet bodies neither scatter nor shadow. That is fine for subs (cabinet ≪ λ). For a kick bin at 150–450 Hz (cabinet ~ λ/2), the rear of a cardioid array and the off-axis lobes are approximate. If that ever matters: BEM offline as a reference (Bempp-cl, MIT; Python/OpenCL, so not in the app).

### Coupling: the hard part

- **Decoupled superposition:** solve each design alone, then add up the fields.
  - Exact while the radiation load does not change the source strength. True for direct radiators: the cone's mass and suspension dominate.
  - False for horns and large mouths, whose loading depends on their neighbours. Stacked horns act as one larger mouth: that is why the cabinet count joins mouths today.
  - Pitfall: for the X1, MTB, RLH and paraflex, decoupled superposition of N cabinets will disagree with today's cabinet-count result.
- **Coupled:** one radiation N-port, pᵢ = Σⱼ Zᵢⱼ·Uⱼ. Zᵢⱼ comes from the same Green's function as the field, images included. This is the N-port element that item 3 left out until needed.
- **Cost:** one MNA of 8 cabinets is 8 × the unknowns. LU scales as N³, so about 0.5 s from today's 1 ms. Too slow to follow sliders live.
  - Instead, reduce each distinct design to its radiator ports once per frequency (Norton: short-circuit flows plus a port admittance matrix, from the LU that exists). Then solve only the coupling: a matrix the size of the total radiator count (~16).
  - Identical cabinets share the reduction.
- **Pitfall: the ground counted twice.** Today's self-impedance is half-space. With ground images, the self term must become the free-space one, and the image supplies the rest. A source on the ground must still give today's result.
- **Pitfall: touching mouths.** The monopole mutual impedance is weakest exactly where it matters most: adjacent mouths. Split them into sub-pistons. With that, `joined` is no longer needed in a stack.

### DSP

- **Live:** the system is linear. Solve once per channel at 1 V, with only that channel driven; the other cabinets stay in the field as loads. Any DSP change is then one complex multiplication per frequency: no re-solve, so the DSP sliders stay live. In the coupled model, the channels are extra right-hand sides of the same LU.
- **Blocks:** gain, polarity, delay e^(−jωτ), Linkwitz–Riley high- and low-pass (LR2, LR4, LR8), Butterworth, peaking bell, shelves.
- **Analog prototypes** (s-domain), from the RBJ "Audio EQ Cookbook". At sub frequencies, the difference from a real 48 kHz DSP (bilinear-transform warping) is negligible.
- **Channels:** a group of cabinets on one amp channel. Give each channel its own impedance chart: the amp's load.
- **Limits:** EQ boost eats excursion and thermal headroom. The max-SPL curve at the mic is the minimum over the cabinets, each at its own DSP gain.

### Views

- **Canvas:** cabinet positions and facings: forward, backward (cardioid), rotated. Faces snap together; spacers are editable gaps.
- **Map:** SPL on a horizontal plane at one height, with a frequency slider.
  - Cost estimate (not measured): 200×200 points × 32 sources × 2 (images) ≈ 2.6 M terms, around 0.1 s in WASM. Use a coarser grid while dragging. Distances do not depend on frequency, so they can be cached.
  - Single-frequency maps are noisy: offer a band average (1/3 octave, summing |p|²).
- **Mic:** drag it on the map; its height is a field. Show SPL, phase and group delay at that point. Allow several mics, and snapshot overlays as today.
- **Worker:** move the WASM to a Web Worker. Maps and rooms will not stay at 1 ms.
- **Ideas:**
  - polar plot at a given distance;
  - directivity versus frequency (angle × frequency colour map), the usual view for sub arrays;
  - impulse and step response at the mic (IFFT), to judge alignment;
  - an "align" button: the delay that maximises the sum at the mic over the crossover band;
  - a solid-angle setting for the single-cabinet view, like Hornresp's Ang (4π, 2π, π, π/2): a cheap stand-in for walls.

### Contract changes

- **Radiator positions:** each radiator gets a position and a facing on its cabinet, and each cabinet its outer box, for the canvas. `Build` carries them.
  - In the language, `radiator` and `open` get a position, or derive it from the geometry: a mouth is a face of a shape.
- **A new document, the stack:**
  - the cabinets: references to cabinet projects, or embedded copies;
  - their placements;
  - the channels and their DSP;
  - the ground, the room and the mics;
  - one frequency grid shared by all.
- **New core modules:** `field` (sources, images, Green's function) and `dsp` (filter responses). The frontend still computes nothing acoustic.

### Steps

1. Radiator positions in `Build`, built-in types first. Then a single cabinet with its outlets at their real positions (port and cone interfere). Small, and useful on its own.
2. The stack document, the canvas, free field plus rigid ground, decoupled superposition; the map and the mic.
3. DSP per channel.
4. The coupled radiation N-port, through port reduction. Needed before horn stacks can be trusted. The cabinet count then becomes a special case of a stack.
5. Impedance grounds.
6. Rooms: shoebox image sources; a modal sum at low frequencies if needed.

### Validation

- A source on rigid ground, mic on axis: today's chart, exactly.
- Two coincident sources: +6 dB.
- λ/4 spacing with a λ/4 delay: a cardioid.
- LR4 high-pass plus low-pass at one point: flat magnitude (an all-pass).
- Packed identical horns, coupled versus today's cabinet count: close, but not equal (N touching mouths versus one joined opening). Explain the gap before trusting either.
- Rooms: against pyroomacoustics (MIT; Python, image sources for shoebox rooms), in `tests/` like the prototypes.
- Arrays: against a free closed-source tool such as AFMG's EASE Focus. I know of no open-source array simulator coupled to a box model; worth a search before building.

### Decisions for you

1. Canvas plane: front view (stacking up and sideways), top view (ground layouts, cardioid rows), or both? Cardioid and end-fire arrays need depth and facing.
2. DSP per cabinet or per channel (a group of cabinets)? Per channel matches real rigs; a channel of one cabinet covers the other case.
3. After coupling works: keep the cabinet count in the single-cabinet view, or replace it with stacks?
4. Which rooms: halls, tents, a half-open stage with a back wall? A shoebox plus "a few infinite walls" covers most cases without visibility checks.

---

## Questions for you

1. Item 1: installers only, or also a hosted web version?
2. Item 2: the zoom resets when a chart opens (my default). Keep it per chart instead?
3. Item 3: is there a Hornresp file or a set of measurements for one paraflex (the C-2D?) to validate against? Which of PH1 to PH4 do you want?
4. Item 5: keep the Rust enclosure types after the port, or delete them?
5. Item 7: the four decisions at the end of its section (canvas plane, DSP granularity, cabinet count, room kinds).
