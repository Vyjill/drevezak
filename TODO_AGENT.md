# TODO, reshaped

Open work and unresolved decisions. Completed work and settled decisions are recorded in `docs/gui-v1.md` and `docs/enclosure-language.md`.

## Overview

| # | Item | Rough size | Depends on |
|---|---|---|---|
| 1 | Smaller app download | Hours | — |
| 3 | Paraflex: other layouts, and the diagram's loops | Days | — |
| 5 | Enclosure language: switch the app to it | Days | your decision on the Rust types |
| 7 | Stacks: DSP, grounds, open rooms, coupling's leftovers, views, people | Weeks | — |
| 9 | Neovim: a language server (later), `.dvz` files in the app | A day | — |
| 11 | Later: a music video of the field; 3D standing waves | Days to weeks | — |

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

---

## 3. Paraflex: other layouts, and the diagram's loops

**Today:** `paraflex.rs` (and `enclosures/paraflex.dvz`) is a split-path paraflex, drawn as a top view.

### Remaining work

- Add PH1–PH4 as `.dvz` designs. PH1's topology has been prototyped with the existing network elements, but its invented dimensions have not been validated against Hornresp or measurements.
- Draw loop-closing connections as part of the circuit diagram; the current tree view only lists them as “Also connected”.
- Add conical or exponential segments if a design requires them; `Par` currently covers linear area tapers.

---

## 5. Enclosure language: switch the app to it

**Today:** every built-in type is written in the language (`crates/drevezak-lang/enclosures/*.dvz`) and checked against its Rust type by `parity.rs`. The editor (completions, parameter hints, hover docs, linked views) is done. The Stack tab runs every design through the language; the Cabinet tab still runs the Rust types.

**Steps:**
1. Run the built-in types from their `.dvz` files in the Cabinet tab and the WASM's `evaluate` and `drag`.
2. Saved projects store `baffle_angle` in degrees (the Rust types); the language keeps radians. Convert when loading, or bump the project format.
3. Then delete the Rust types, or keep them as a reference for a while (your decision).

What the language still lacks (line stations, `spread`, `solve`, lambdas, the prelude, inlay values, outline, Python `from_source`, fuzzing): `docs/enclosure-language.md`, "What is implemented".

---

## 7. Stacks: remaining work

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
- **Phase at the mics above the Schroeder frequency:** the curves' 72 points per octave are coarser than a room's phase changes, so the turns shown there, raw or smoothed, fall short (default room, 60–120 Hz: 8.5 turns at 72 points per octave, 12.7 at 576 and still rising; the mics page says so). Fix: a denser grid for the mics in a room only (the map is one frequency). Measure the cost first: a room solve grows with the points. Showing it at 72 and decimating would keep the charts light.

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
- Rooms against pyroomacoustics (MIT; Python, image sources for shoebox rooms), in `tests/` like the prototypes. Today `room` is checked against its own image sum.
- Arrays against a free closed-source tool such as AFMG's EASE Focus. I know of no open-source array simulator coupled to a box model; worth a search before building.

---

## 9. Neovim and `.dvz` support

- **Later (decided 2026-12-16): a language server.** `drevezak-lang` already has diagnostics (`analyze`), completion, signature help and hover (`assist`). A small `drevezak-lsp` binary (the `lsp-server` crate, MIT/Apache) gives all four in Neovim, Helix and VS Code alike. Pitfall: LSP positions are UTF-16 by default, the assist functions take byte offsets (the WASM layer converts already).
- **Optional: tree-sitter.** A grammar gives better highlighting and folding; it duplicates the parser, so only if the regex syntax falls short.
- **Opening `.dvz` files in the app** (import and export in the editor): today a type written in Neovim is pasted in.

---

## 11. Later: a music video of the field; 3D standing waves

**A music video of a standing-wave section.** Load a piece of music; get a video of a map (a plane or a vertical section through the stack) playing it, with the music as its soundtrack.
- **Each pixel** has a transfer function H(x, f) from the drive to its pressure: the map's computation, over many frequencies. Band-limited to the subs (20–200 Hz), a 100 × 100 grid and 300 frequencies make 3 M complex values.
- **Each frame** is Re of the sum over frequencies of H(x, f) times the music's short-time spectrum (STFT, overlap-add); or each pixel's impulse response convolved with the music. About 3 M multiplications per frame, 16 G for 3 minutes at 30 frames per second: fine offline, in Rust.
- **Encoding:** WebCodecs with an MIT muxer (mp4-muxer, webm-muxer) in the browser and WebView2; WebKitGTK's support is uncertain. Or the ffmpeg CLI, an LGPL build only: GPL builds are excluded by the licence policy.

**3D standing waves.** In a room, the field on a 3D grid, drawn as isosurfaces (marching cubes; three.js ships an MIT example) or as stacked slices. Builds on the 3D view of the stack (`Stack3D.svelte`): a slice is its plane, at another height or turned upright.

---

## Open decisions

- **Paraflex:** which variant should be implemented first, and is there a Hornresp file or measurement set for validation?
- **Enclosure language:** retain the Rust enclosure types after the app switches to `.dvz`, or delete them?
- **Stack:** keep the cabinet count in the single-cabinet view or replace it with stacks? Which room types beyond a shoebox matter first?
