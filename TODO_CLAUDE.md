# TODO, reshaped

Open work, as work items: the goal, what exists today, the steps, the decisions still open, and the pitfalls. Done work is removed (last pass 2026-12-16); what it decided lives in `docs/gui-v1.md` (decision log) and `docs/enclosure-language.md`. Item and step numbers are kept from the first version, so older references still hold.

## Overview

| # | Item | Rough size | Depends on |
|---|---|---|---|
| 1 | Smaller app download | Hours | — |
| 2 | Full-screen section, diagram and 3D; PNG export | Hours | — |
| 3 | Paraflex: other layouts, and the diagram's loops | Days | — |
| 5 | Enclosure language: switch the app to it | Days | your decision on the Rust types |
| 7 | Stacks: DSP, grounds, open rooms, coupling's leftovers, views, people, 3D | Weeks | — |
| 8 | Acoustic diagram: hover only on the strokes (bug) | Minutes | — |
| 9 | Neovim: a language server (later), `.dvz` files in the app | A day | — |
| 10 | Smoothing: 1/N octave and psychoacoustic | Hours | — |
| 11 | Later: a music video of the field; 3D standing waves | Days to weeks | 7's 3D view |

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

**Today:** outdoors and in rooms, each design reduced to its radiators, all solved together; openings are monopoles plus ground images (and the room's reflections). Openings of one face (packed cabinets' merged) take the reactance of two flanged rectangular pistons, and a face standing on the ground shares its flange with its image (2026-12-16): touching mouths keep their air mass.

- **Faces as baffles:** decoupled overstates a raised opening's resistance, coupled understates it. A shared face is now a flange for the reactance between its openings, not for their resistance (kept a monopole's, for power conservation with the point field).
- **Per-cabinet charts under coupling:** excursion, impedance.
- **A coupled Cabinet tab:** its N packed cabinets as a real array (decision 3).
- **Separate ports in the cabinet count** load no one but themselves: packing changes a bandpass by about 1 dB more in the stack (free field). The count has no ground either: on a rigid ground the two differ by up to 2.7 dB (`math/packing.md`). Fix: give the count's network the mutual reactance of its N ports in one face (the same `rect_pair`), or a coupled Cabinet tab.
- **Openings on different faces** (a front port and a side port, a reversed cabinet behind another) still couple as points.
- **Finite faces:** a face counts as an infinite flange; between far openings of a small face that is up to twice the free-field reactance. A face-size taper, or a BEM check of one case, would tell how much it matters.
- **Large mouths:** a 0.6 m slot at 450 Hz is 0.8 λ wide, and one point source misses its directivity. A radiator's `at` already takes several points (the flow splits equally); nothing splits a long mouth on its own yet.

### People in the room and in the field

**The request:** people as blobs of random height and width, full of water; ellipsoids if that keeps the equations easy, something simpler if it exists. Drawn as green circles. Presets: a small group, a random crowd, a small group just in front of the stack. Parameters tunable live. Both effects wanted (decided 2026-12-16): the crowd's shadow outdoors and its absorption in a room.

**The physics, at bass frequencies:**
- A person is small against the wavelength: about 0.3 m across, so ka ≈ 0.3 at 100 Hz. Water's impedance is about 3600 times air's: a body is a rigid, incompressible obstacle, and "full of water" adds nothing beyond that.
- **Simplest exact model:** a small rigid body scatters as a point source, a monopole (its volume pushed out of the way) plus a dipole (its mass not moving with the air). An ellipsoid is as easy as a sphere there: its dipole uses the ellipsoid's added-mass factors, closed forms. So: ellipsoids, as points.
- **Many people** scatter onto each other: an N × N system per frequency, like coupling's. Outdoors, each person also gets a ground image.
- **What a crowd really changes in the bass:** little below 80 Hz. Above, excess attenuation at grazing incidence over a dense crowd (as the seat dip in halls, around 100–300 Hz). In a room, mostly added absorption: published audience absorption per person (Beranek) would damp the modes directly. Check the figures before using them.

**Steps:**
1. People in the stack document (format bump): a list of positions and sizes, plus the preset and a random seed that produced them, so a random crowd stays the same on reload.
2. Outdoors: point scatterers, solved with the openings (the coupling system grows by N; the radiation part is unchanged). Draw them on the map and in the front view.
3. In a room: their absorption as extra damping first; scattering through the room's Green's function later (costly: the modal sum per pair).
4. Presets and live parameters (count or density, height and width ranges, the area they fill).

**Pitfalls:**
- A dense crowd is large: 1000 people make a 1000 × 1000 complex system per frequency. Fine for one map frequency, slow for a mic's 300 frequencies; group distant people, or skip people-to-people scattering where it is weak.
- The map inside a body means nothing: mask the circles.

### Views

- **Mics at the map plane's height.** Today a new mic takes the plane's height and keeps its own afterwards (`newMic`, `lib/stack.ts`). Decided (2026-12-16): they follow the plane. Drop the per-mic Height column, and ignore the stored height when loading (the stack format keeps it, unused).
- **A 3D view of the stack:** the cabinets as boxes with their openings, the mics, the room's walls, the map plane coloured by the field. three.js and `View3D.svelte` already draw the single cabinet.
- **The phase on the map:** a cyclic colour map of the phase at the map's frequency, relative to the stack's first sounding opening (as the mics leave out time of flight); or, more readable, the field's real part animated over one period, Re(p·e^(jωt)), which shows the waves travelling and standing.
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
- Packed identical cabinets: done 2026-12-16 (`docs/sphinx/math/packing.md`; the 12 dB of the X1 came from its joined slot radiating as a circle). Now within 2.6 dB below 120 Hz; what is left is under Coupling: leftovers.
- Rooms against pyroomacoustics (MIT; Python, image sources for shoebox rooms), in `tests/` like the prototypes. Today `room` is checked against its own image sum.
- Arrays against a free closed-source tool such as AFMG's EASE Focus. I know of no open-source array simulator coupled to a box model; worth a search before building.

### Decisions for you

2. DSP per cabinet or per channel (a group of cabinets)? Per cabinet for now (2026-12-15), with a button that copies a cabinet's filters to the others of its design.
3. Now that coupling works: keep the cabinet count in the single-cabinet view, or replace it with stacks?
4. Which rooms beyond the shoebox: tents, a half-open stage with a back wall? "A few infinite walls" covers most cases without visibility checks.

---

## 8. Acoustic diagram: hover only on the strokes (bug)

**The bug:** hovering a resistor (a loss or leakage branch) highlights it only when the pointer is on its lines; it should react anywhere over the element.

**Why:** each element is an SVG `<g>` (`Diagram.svelte`, the `element` snippet) whose pointer events fire only on painted pixels. A zigzag paints almost nothing.

**Fix:** draw a transparent rectangle over each element's symbol, the first child of its `<g>` (`fill: transparent; pointer-events: all`). Not `pointer-events: bounding-box`: WebKitGTK, the Linux shell's engine, may not support it. Check the ducts and Par segments, whose shapes are filled already, and that labels stay outside the boxes so neighbours do not overlap.

---

## 9. Neovim support for `.dvz`: what is left

**Done 2026-12-16:** `editors/nvim/` (file type, highlighting from generated word lists, icon; README there).

- **Later (decided 2026-12-16): a language server.** `drevezak-lang` already has diagnostics (`analyze`), completion, signature help and hover (`assist`). A small `drevezak-lsp` binary (the `lsp-server` crate, MIT/Apache) gives all four in Neovim, Helix and VS Code alike. Pitfall: LSP positions are UTF-16 by default, the assist functions take byte offsets (the WASM layer converts already).
- **Optional: tree-sitter.** A grammar gives better highlighting and folding; it duplicates the parser, so only if the regex syntax falls short.
- **Opening `.dvz` files in the app** (import and export in the editor): today a type written in Neovim is pasted in.

---

## 10. Smoothing: 1/N octave and psychoacoustic

**Goal:** REW-like smoothing of the curves: 1/1, 1/3, 1/6, 1/12, 1/24, 1/48 octave, and psychoacoustic.

- **What it smooths:** SPL and power, by averaging |p|², not the complex pressure (complex smoothing cancels the parts that differ in phase, a different meaning). Phase, group delay, excursion and impedance stay unsmoothed.
- **Psychoacoustic:** a width that varies with frequency. REW's is about 1/3 octave below 100 Hz, narrowing to 1/6 above 1 kHz, with a mean that weights the peaks; read REW's help for the exact definition before copying it.
- **Where:** a pure function over (frequencies, values, width) in core `charts`, exposed by the WASM layer, since the frontend computes nothing acoustic. A selector in the chart's header, applied to the Cabinet tab's SPL and power, the mics' SPL, and the snapshot overlays alike.
- **Pitfalls:** at the range's ends the window is cut short: average over what exists. At 72 points per octave, 1/48 octave spans 1.5 points, so it barely changes anything.

---

## 11. Later: a music video of the field; 3D standing waves

**A music video of a standing-wave section.** Load a piece of music; get a video of a map (a plane or a vertical section through the stack) playing it, with the music as its soundtrack.
- **Each pixel** has a transfer function H(x, f) from the drive to its pressure: the map's computation, over many frequencies. Band-limited to the subs (20–200 Hz), a 100 × 100 grid and 300 frequencies make 3 M complex values.
- **Each frame** is Re of the sum over frequencies of H(x, f) times the music's short-time spectrum (STFT, overlap-add); or each pixel's impulse response convolved with the music. About 3 M multiplications per frame, 16 G for 3 minutes at 30 frames per second: fine offline, in Rust.
- **Encoding:** WebCodecs with an MIT muxer (mp4-muxer, webm-muxer) in the browser and WebView2; WebKitGTK's support is uncertain. Or the ffmpeg CLI, an LGPL build only: GPL builds are excluded by the licence policy.

**3D standing waves.** In a room, the field on a 3D grid, drawn as isosurfaces (marching cubes; three.js ships an MIT example) or as stacked slices. Builds on the 3D view of the stack (item 7).

---

## Questions for you

1. Item 2: the zoom resets when a chart opens full screen (my default). Keep it per chart instead?
2. Item 3: is there a Hornresp file or a set of measurements for one paraflex to validate against? Which of PH1 to PH4 do you want?
3. Item 5: keep the Rust enclosure types after the switch, or delete them?
4. Item 7: the three decisions left at the end of its section (DSP granularity, cabinet count, room kinds).
