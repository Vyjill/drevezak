# TODO, reshaped

The open work from `TODO.md`, as work items: the goal, what exists today, the steps, the decisions still open, and the pitfalls. Done items are removed (2026-12-15); what they decided lives in `docs/gui-v1.md` and `docs/enclosure-language.md`. Item numbers are kept from the first version, so older references still hold.

## Overview

| # | Item | Rough size | Depends on |
|---|---|---|---|
| 1 | Smaller app download | Hours | — |
| 2 | Full-screen section, diagram and 3D; PNG export | Hours | — |
| 3 | Paraflex: other layouts, and the diagram's loops | Days | — |
| 5 | Enclosure language: switch the app to it | Days | your decision on the Rust types |
| 7 | Stacks: arrays, DSP, sound field, ground, rooms | Weeks, in six phases; open field done | — |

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
5. Lazy-load `View3D` (three.js, most of the JS bundle) with `import()`, as the editor already is.

---

## 2. Full-screen section, diagram and 3D; PNG export

Full-screen charts are done (`Charts.svelte`). Left over:
- The same full-screen view for the section, the diagram and the 3D view: the mechanism is the same.
- PNG export (planned for v1.1). It fits naturally in the full-screen view.

---

## 3. Paraflex: other layouts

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

A Y or N-port element would only matter for other cases. Keep it out until one comes up:
- mutual radiation between nearby mouths (stacked cabinets, two mouths on one cabinet): item 7 brings it in;
- an element measured or computed by FEM.

### Steps

- **Other layouts:** PH1 to PH4, now most simply as `.dvz` files.
- **The diagram:** its tree layout lists loop-closing elements in an "Also connected: …" line (`Diagram.svelte`). In a paraflex the front and rear paths merge, a loop through the driver. That merge is the design's main feature, so it needs a real drawing.
- **Conical or exponential segments,** if a design needs them (planned for v2). `Par` covers linear area tapers.

---

## 5. Enclosure language: switch the app to it

**Today:** every built-in type is written in the language (`crates/drevezak-lang/enclosures/*.dvz`) and checked against its Rust type by `parity.rs`. The editor (completions, parameter hints, hover docs, linked views) is done. The app still runs the Rust types.

**Steps:**
1. Run the built-in types from their `.dvz` files in the app and the WASM.
2. Saved projects store `baffle_angle` in degrees (the Rust types); the language keeps radians. Convert when loading, or bump the project format.
3. Then delete the Rust types, or keep them as a reference for a while (your decision).

What the language still lacks (line stations, `spread`, `solve`, lambdas, the prelude, inlay values, outline, Python `from_source`, fuzzing): `docs/enclosure-language.md`, "What is implemented".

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

Done on 2026-12-15 (steps 1 and 2):
- Radiator positions: `ElementSpec::Radiator.at`, set by the language (derived from drivers, vents and channels, or `at P`); `view … front DIR` maps the section to the cabinet's frame. The Rust types leave them empty, so the stack runs the built-in types through their language ports.
- `drevezak-core::field`: monopoles, rigid-ground image or free field, map on a plane. `drevezak-cabinets::stack`: outer box, openings, placements. WASM: `stackCabinets`, `stackField`, `stackResponse` (SPL, phase and group delay at a point: the mic's back end).
- The Stack tab: designs (live current design, copies), a front view with snapping and exact gaps, setback and facing fields, the map with frequency, height, ground and range, and up to 8 mics with SPL, phase and group delay charts (time of flight removed). Project format 3.
- The map and the mics run on Web Workers (`app/src/lib/background.ts`); the Cabinet tab stays on the main thread.
- Decoupled superposition only; no DSP, no band average, no mic snapshots.

Still as before:
- The Cabinet tab's charts sum outlets as if at one point (`charts.rs`), as flanged pistons in half-space. The drive's cabinet count packs N cabinets into one network, joined mouths merged: the only coupling modelled.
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
  - *Done (2026-12-15): a shoebox as a modal sum (core `room`), see `docs/gui-v1.md`. Next: absorption per octave band, then open rooms (a stage with a back wall, a tent) by image sources of a few planes (decision 4).*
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
- *Done (2026-12-15): a high- and a low-pass per cabinet, Linkwitz–Riley or Butterworth (core `dsp`). Next: gain, polarity and delay (what a cardioid needs), bells and shelves, channels.*

### Views

- **Canvas:** cabinet positions and facings: forward, backward (cardioid), rotated. Faces snap together; spacers are editable gaps. *Done: facing forward or backward, rotation in quarter turns in the front plane. Facing sideways (yaw 90°) is not.*
- **Map:** SPL on a horizontal plane at one height, with a frequency slider.
  - Cost, measured: 240 × 260 cells × 48 terms (8 vented cabinets, rigid ground) in ~65 ms, with a polynomial sin/cos. A coarse grid follows the changes, a fine one replaces it when idle. Distances do not depend on frequency: cache them if a band average needs several frequencies.
  - Single-frequency maps are noisy: offer a band average (1/3 octave, summing |p|²).
- **Mic:** drag it on the map; its height is a field. Show SPL, phase and group delay at that point. Allow several mics, and snapshot overlays as today. *Done but for the snapshot overlays.*
- **Worker:** move the WASM to a Web Worker. Maps and rooms will not stay at 1 ms. *Done for the map and mics.*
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

1. Radiator positions in `Build`, built-in types first. Then a single cabinet with its outlets at their real positions (port and cone interfere). Small, and useful on its own. *Positions done; the single-cabinet view does not use them yet.*
2. The stack document, the canvas, free field plus rigid ground, decoupled superposition; the map and the mic. *Done.*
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

1. ~~Canvas plane~~: answered 2026-12-15, a front view to place (depth and facing as fields), the map as the top view.
2. DSP per cabinet or per channel (a group of cabinets)? Per channel matches real rigs; a channel of one cabinet covers the other case. *For now, per cabinet (2026-12-15), with a button that copies a cabinet's filters to the others of its design.*
3. After coupling works: keep the cabinet count in the single-cabinet view, or replace it with stacks?
4. Which rooms: halls, tents, a half-open stage with a back wall? A shoebox plus "a few infinite walls" covers most cases without visibility checks.

---

## Questions for you

1. Item 2: the zoom resets when a chart opens (my default). Keep it per chart instead?
2. Item 3: is there a Hornresp file or a set of measurements for one paraflex to validate against? Which of PH1 to PH4 do you want?
3. Item 5: keep the Rust enclosure types after the switch, or delete them?
4. Item 7: the three decisions left at the end of its section (DSP granularity, cabinet count, room kinds).
