# TODO, reshaped

Open work, as work items: the goal, what exists today, the steps, the decisions still open, and the pitfalls. Done work is removed (last pass 2026-12-16); what it decided lives in `docs/gui-v1.md` (decision log) and `docs/enclosure-language.md`. Item and step numbers are kept from the first version, so older references still hold.

## Overview

| # | Item | Rough size | Depends on |
|---|---|---|---|
| 1 | Smaller app download | Hours | — |
| 2 | Full-screen section, diagram and 3D; PNG export | Hours | — |
| 3 | Paraflex: other layouts, and the diagram's loops | Days | — |
| 5 | Enclosure language: switch the app to it | Days | your decision on the Rust types |
| 7 | Stacks: DSP, grounds, open rooms, coupling's leftovers, views | Weeks | — |

---

## 1. Smaller app download

**Goal:** smaller installers and web download, and a faster start.

**Today** (`app/dist`, measured 2026-12-15):

| Asset | Raw | gzip |
|---|---|---|
| JS bundle (Svelte, uPlot, three.js, app) | 772 KB | 218 KB |
| Editor chunk (CodeMirror), loaded when the editor opens | 395 KB | 128 KB |
| WASM solver, with the language since 2026-12-15 (533 KB before) | 1128 KB | 370 KB |

**Tree-shaking already happens:** Vite's production build does it. There is nothing to switch on.

**`import()` does not shrink the installer:** Tauri embeds every chunk in the binary, lazy ones included. Dynamic imports help the startup time and the web version (GitHub Pages), which downloads a lazy chunk only when needed.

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
5. Lazy-load `View3D` (three.js, most of the JS bundle) with `import()`, as the editor already is. It is imported statically by `App.svelte` and `EnclosureEditor.svelte`.

---

## 2. Full-screen section, diagram and 3D; PNG export

Full-screen charts are done (`Charts.svelte`). Left over:
- The same full-screen view for the section, the diagram and the 3D view: the mechanism is the same.
- PNG export (planned for v1.1). It fits naturally in the full-screen view.

---

## 3. Paraflex: other layouts, and the diagram's loops

**Today:** `paraflex.rs` (and `enclosures/paraflex.dvz`) is a split-path paraflex, drawn as a top view.

### What a paraflex is

- Two quarter-wave resonator paths, one on each face of the cone, which join before one shared mouth. Typically the front feeds a short, high-tuned path; the rear, a long, folded, low-tuned one.
- No chambers: only duct segments, usually modelled as cylindrical.
- Hornresp models four variants, PH1 to PH4. PH1, as the 00 Simulator docs describe it:
  - main path: H1 to H4, closed at the start of H1, radiating at the end of H4;
  - auxiliary path: H5 to H7, closed at the start of H5;
  - driver between S2 on the main path and S7 on the auxiliary path;
  - H7 rejoins the main path at S4.

  PH2 to PH4 move these connection points.

### No Y matrix needed

- The junctions are nodes where three ducts meet. MNA takes any number of elements per node.
- A closed end is a node with one duct only: its continuity equation forces zero flow.
- **Checked:** a PH1 network built from today's `Duct`, `Driver` and `Radiator` elements solves over 10 Hz–1 kHz, every value finite, exact half-wave frequencies included. The dimensions were invented, and nothing was compared with Hornresp yet.

A Y or N-port element inside the network would only matter for other cases. Keep it out until one comes up:
- mutual radiation between mouths in the Cabinet tab (two mouths on one cabinet). The stack has it since 2026-12-16, outside the network (core `coupling`);
- an element measured or computed by FEM.

### Steps

- **Other layouts:** PH1 to PH4, now most simply as `.dvz` files.
- **The diagram:** its tree layout lists loop-closing elements in an "Also connected: …" line (`Diagram.svelte`). In a paraflex the front and rear paths merge, a loop through the driver. That merge is the design's main feature, so it needs a real drawing.
- **Conical or exponential segments,** if a design needs them (planned for v2). `Par` covers linear area tapers.

---

## 5. Enclosure language: switch the app to it

**Today:** every built-in type is written in the language (`crates/drevezak-lang/enclosures/*.dvz`) and checked against its Rust type by `parity.rs`. The editor (completions, parameter hints, hover docs, linked views) is done. The Stack tab runs every design through the language; the Cabinet tab still runs the Rust types.

**Steps:**
1. Run the built-in types from their `.dvz` files in the Cabinet tab and the WASM's `evaluate` and `drag`.
2. Saved projects store `baffle_angle` in degrees (the Rust types); the language keeps radians. Convert when loading, or bump the project format.
3. Then delete the Rust types, or keep them as a reference for a while (your decision).

What the language still lacks (line stations, `spread`, `solve`, lambdas, the prelude, inlay values, outline, Python `from_source`, fuzzing): `docs/enclosure-language.md`, "What is implemented".

---

## 7. Stacks: what is left

**Done** (2026-12-15 and 16; the Stack entries of `docs/gui-v1.md`): radiator positions (step 1), the Stack tab with placement, map and mics on Web Workers (step 2), a high- and a low-pass per cabinet, mute, a closed shoebox room, coupling outdoors (step 4) and in a room, a debug popup (run times, Disable coupling).

**Still as before:** the Cabinet tab's charts sum outlets as if at one point (`charts.rs`), as flanged pistons in half-space. Its cabinet count packs N cabinets into one network, joined mouths merged.

### DSP (step 3)

**Today:** a high- and a low-pass per cabinet, Linkwitz–Riley or Butterworth (core `dsp`). They scale the flows when decoupled, the drive when coupled.

- **Blocks:** gain, polarity, delay e^(−jωτ) first (what a cardioid needs). Then a peaking bell and shelves, as analog prototypes from the RBJ "Audio EQ Cookbook" (at bass frequencies a 48 kHz DSP's bilinear warping is negligible).
- **Channels:** a group of cabinets on one amp channel, stored in the stack document (format bump). Give each channel its own impedance chart: the amp's load.
- **Limits:** EQ boost eats excursion and thermal headroom. The max-SPL curve at the mic is the minimum over the cabinets, each at its own DSP gain.
- **Speed:** decoupled, a filter change is one complex multiplication per frequency. Coupled, it re-runs the stack-wide solve, which is small. If that ever lags: solve once per channel at 1 V, the others undriven but still loading (extra right-hand sides of the same LU); a DSP change is then a multiplication again.

### Grounds (step 5)

- Ground impedance from flow resistivity (Delany–Bazley 1970, or Miki 1990). Grass is soft; asphalt is close to rigid.
- A plane-wave R(θ) is simple. At grazing incidence it needs the spherical-wave correction (Weyl–van der Pol). Grazing is the usual case: sources on the ground, a mic far off at ear height.
- At sub frequencies most grounds are nearly rigid. Expect visible differences only at long range.
- Pitfall: coupling uses the ground's images too, so a new ground changes the radiation matrix, not only the field.

### Rooms (step 6)

**Today:** a closed shoebox as a modal sum (core `room`), one absorption coefficient per wall, the same at every frequency.

- Absorption per octave band.
- Open rooms (a stage with a back wall, a tent): image sources of a few planes (decision 4).
- Pitfall: coupling in a room takes its near images as rigid walls' (`Room::reflections`): absorption per band or soft walls must reach them too, or stay small.
- Speed: coupled mics in a large room cost about twice the decoupled ones (2.5 s for 8 cabinets in a 30 000 m³ arena, 282 frequencies), the modal sum over openings growing as volume × f³. If it lags: fewer frequencies above the Schroeder frequency, where single modes no longer show.
- Out of scope at first: non-rectangular rooms (visibility checks on each image, or BEM).

### Coupling: leftovers

**Today:** outdoors and in rooms, each design reduced to its radiators, all solved together; openings are monopoles plus ground images (and the room's reflections).

- **Faces as baffles:** decoupled overstates a raised opening's resistance, coupled understates it.
- **Per-cabinet charts under coupling:** excursion, impedance.
- **A coupled Cabinet tab:** its N packed cabinets as a real array (decision 3).
- **Touching mouths:** the monopole mutual impedance is weakest exactly where it matters most, adjacent mouths. Split them into sub-pistons; `joined` is then no longer needed in a stack.
- **Large mouths:** a 0.6 m slot at 450 Hz is 0.8 λ wide, and one point source misses its directivity. A radiator's `at` already takes several points (the flow splits equally); nothing splits a long mouth on its own yet.

### Views

- **Facing sideways** (a turn about the vertical): left out until an array needs it.
- **Map band average** (1/3 octave, summing |p|²): single-frequency maps are noisy. Distances do not depend on frequency: cache them across the band.
- **Mic snapshot overlays,** as on the Cabinet tab.
- **One cabinet with its outlets at their real positions** (port and cone interfere): the positions exist, the Cabinet tab does not use them.
- **Ideas:**
  - polar plot at a given distance;
  - directivity versus frequency (angle × frequency colour map), the usual view for sub arrays;
  - impulse and step response at the mic (IFFT), to judge alignment;
  - an "align" button: the delay that maximises the sum at the mic over the crossover band;
  - a solid-angle setting for the single-cabinet view, like Hornresp's Ang (4π, 2π, π, π/2): a cheap stand-in for walls.

### Limits of the model

- Cabinet bodies neither scatter nor shadow. Fine for subs (cabinet ≪ λ). For a kick bin at 150–450 Hz (cabinet ~ λ/2), the rear of a cardioid array and the off-axis lobes are approximate. If that ever matters: BEM offline as a reference (Bempp-cl, MIT; Python/OpenCL, so not in the app).
- No FEM unless nothing else works.

### Validation still to do

- A cardioid end to end, once delay exists: λ/4 spacing with a λ/4 delay through the DSP. The field test builds the delayed sources directly.
- Packed identical cabinets, the coupled stack versus the Cabinet tab's cabinet count (measured 2026-12-16, four default cabinets on the ground, 20–120 Hz): they agree within 0.7 dB for sealed and vented boxes, where the count models no coupling at all, within 2 dB for the bandpasses and the RLH, 2.7 dB for the paraflex, 3.4 to 3.9 dB for the F1, mirrored X1 and MTB, and 12 dB for the X1 (the stack's level brought back from 10 m to 1 m, so only roughly above 100 Hz). Likely cause: the mouths' air mass where they touch (one joined opening of N× the area versus N monopoles). Explain the gap before trusting either: the exact mutual impedance of two adjacent baffled pistons against the monopole formula, or BEM.
- Rooms against pyroomacoustics (MIT; Python, image sources for shoebox rooms), in `tests/` like the prototypes. Today `room` is checked against its own image sum.
- Arrays against a free closed-source tool such as AFMG's EASE Focus. I know of no open-source array simulator coupled to a box model; worth a search before building.

### Decisions for you

2. DSP per cabinet or per channel (a group of cabinets)? Per cabinet for now (2026-12-15), with a button that copies a cabinet's filters to the others of its design.
3. Now that coupling works: keep the cabinet count in the single-cabinet view, or replace it with stacks?
4. Which rooms beyond the shoebox: tents, a half-open stage with a back wall? "A few infinite walls" covers most cases without visibility checks.

---

## Questions for you

1. Item 2: the zoom resets when a chart opens full screen (my default). Keep it per chart instead?
2. Item 3: is there a Hornresp file or a set of measurements for one paraflex to validate against? Which of PH1 to PH4 do you want?
3. Item 5: keep the Rust enclosure types after the switch, or delete them?
4. Item 7: the three decisions left at the end of its section (DSP granularity, cabinet count, room kinds).
