# GUI v1 plan

The plan for the first version of the drevezak desktop app. For whoever builds or reviews the GUI: what v1 contains, how it is put together, in which order it gets built, and why each decision was taken. Decided on 2026-12-14; v1 built the same day (status under Milestones).

drevezak is a public release under MIT-0 (see `LICENSE`): v1 must be usable by people who did not write it.

## Scope

In v1:

| Feature | Notes |
|---|---|
| Enclosure type selection | Sealed, vented, 4th-order bandpass, 6th-order bandpass, folded rear-loaded horn, split-path paraflex (added after v1, 2026-12-14); X1, mirrored double X1, MTB, F1 |
| Acoustic diagram | Hornresp-like drawing of the acoustic circuit, for every enclosure type, values updating live |
| Driver selection | Built-ins + user library + editor with derived values, as in the prototypes; imports `prototypes/drivers.json` |
| 2D section | Live drag handles, plus typed values and sliders |
| 3D view | Cheap: the 2D section extruded, plus drivers and ports; updates live |
| Charts | Every prototype curve: SPL, power, phase, group delay, impedance, excursion, air velocity, max SPL. Any chart opens full screen with zoom and pan (added after v1, 2026-12-14) |
| Comparison | Named snapshots overlaid on the charts; 1 / 2 / 4 / 8-cabinet overlay |
| Read-outs and warnings | Net volumes, tunings, "driver does not fit", "volume ≤ 0" |
| Drive settings | Voltage or power, cabinet count, frequency range (typed, or a two-thumb log slider; 1 Hz to 20 kHz, at least an octave, 72 points per octave; slider added 2026-12-15) |
| Save/load, undo | Project files; undo and redo |
| Losses | Box leakage (Ql) and vent loss (Qp) |
| Help | A description for every parameter and element, shown as tooltips |
| Documentation | Added 2026-12-15: the user manual (`docs/sphinx`), built into the app and opened from the Help menu (F1); reference pages generated from the code |
| Linked views | Added 2026-12-15: hovering a part in the section lights up its elements in the diagram and its 3D shape, and the reverse; in the editor, the declaration under the cursor lights up in the preview, and a click in the preview jumps to a declaration. Linked by `part`, the declaration's name |
| Enclosure editor | Added after v1, 2026-12-14: write a cabinet in the description language (`docs/enclosure-language.md`), with a live section, 3D view and diagram. Every built-in type is ported to the language (2026-12-15) and offered as a template; the app still runs the Rust types |
| Stack tab | Added 2026-12-15: cabinets of several designs (the current one, presets of built-in and user types, snapshots, files) placed in a front view (snapping, setback, facing, quarter-turn rotation, exact gaps), each with a high- and a low-pass; their open-field SPL seen from above, at one frequency, on a plane at a chosen height; mics, dragged on the map, with SPL, phase and group delay charts. Computed on Web Workers. First phases of `TODO_CLAUDE.md` item 7: filters but no other DSP; coupled since 2026-12-16, outdoors and in rooms (decision log) |
| Release | Installers for Windows and Linux built in CI; third-party licence notices bundled |

Deferred:
- v1.1: export (CSV, FRD/ZMA, PNG), cut list.
- v2: horns and transmission lines (need conical and exponential segments; a folded tapped horn of Par segments exists since 2026-12-16), stuffing (absorption, Qa), frequency-dependent duct friction, optimiser and sweeps, cone and air animation, auto-update.

## Architecture

| Layer | Where | Role |
|---|---|---|
| Solver | `crates/drevezak-core` | Network physics (done) |
| Enclosure types | `crates/drevezak-cabinets` (new) | Parameters → network, section, handles, read-outs |
| Bindings | `crates/drevezak-wasm` | Stateless JS API over both crates |
| Frontend | `app/` (new) | Svelte 5, TypeScript, Vite; uPlot charts; SVG section and diagram; three.js 3D |
| Shell | `app/src-tauri` (new) | Tauri v2: window, file dialogs, app-data storage |

On every input change:

1. The project state changes (a slider, a drag, a driver).
2. One WASM call builds the enclosure: network spec, section, handles, read-outs, warnings.
3. `charts(spec, …)` solves it (~1 ms at 500 frequencies).
4. The frontend redraws charts, diagram, section and 3D from those results.

All physics and geometry stays in Rust. The frontend holds state and draws; it computes nothing acoustic.

## Enclosure type contract

Each enclosure type in `drevezak-cabinets` provides:

| Function | Returns |
|---|---|
| `schema()` | Parameters: name, unit, min, max, default, group, description. The frontend generates sliders, fields and tooltips from it. |
| `build(params, driver, drive, losses)` | Network spec (elements labelled, e.g. "rear port"), section polygons, handle positions, read-outs, warnings |
| `drag(handle, x, y, params)` | New parameters. Lets a handle move several parameters consistently (the end of the X1 slope also moves the bottom duct's inner corner). |

- Adding an enclosure type means writing Rust only: no new frontend code.
- Geometry is ported from the prototypes (`volumes()`, `slope_geometry()`, …). Tests compare it with fixtures generated from the prototypes, as `tests/test_prototypes.py` does for the solver.
- Classic types (sealed, vented, bandpass) are volume-first, like WinISD and Hornresp: litres and tunings in, dimensions out of adjustable proportions, so the section and 3D still work.
- Custom types (X1, mirrored, MTB, F1) are dimension-first: their shape defines them.
- The folded rear-loaded horn is dimension-first too, with no prototype behind it: its tests check the chamber volume against the section, and its tuning read-out against the solved impedance.
- The split-path paraflex is dimension-first, with no prototype either. It is drawn as a top view (`Section.plan`), which the 3D view stands up. Its tests check the cone chamber against the section, the junction of both paths at the mouth, and the path-length read-outs.

## Acoustic diagram

Generated from the network spec, not drawn per enclosure type:
- It always shows what is actually simulated.
- Every enclosure type, including future ones, gets one for free.

Layout:
- The driver sits in the middle, the front side branching one way and the rear side the other.
- Every v1 enclosure type is a tree from the driver outward, so a tree layout is enough.
- If a future network has a loop, the extra connection is drawn as a link line.

| Element | Symbol |
|---|---|
| Chamber | Box |
| Duct | Narrow tube |
| Par segment | Tapered trapezoid |
| Radiator | Open end with an arrow |
| Branch (leak) | Resistor |
| Branch (passive radiator) | Membrane |

- Labels show the element's label and live values (118 L, 200 cm² × 30 cm, fb 32 Hz).
- Needs one spec addition: an optional `label` per element, which the solver ignores.

## Section and 3D

- The section is SVG. A handle drag calls `drag()`, then rebuilds; a whole drag is one undo step.
- The 3D view extrudes the section along the box width: panels and walls become slabs of the real panel thickness, ports translucent `ExtrudeGeometry` prisms, drivers a basket frustum and a magnet cylinder. The near side panel is left off so the inside shows. Shapes carry their own z ranges, for parts that do not span the whole width (a port between two drivers). It is rebuilt on change; there is no separate 3D geometry.

## Losses

No solver change is needed: the enclosure type adds `branch` elements. Both follow Small's definitions, at f_B, the Helmholtz tuning of the vented chamber.
- **Box leakage:** a resistance from each vented chamber to ground, R = Ql / (2π f_B · C), with C = V / (ρc²).
- **Vent loss:** a resistance in series before each duct, R = 2π f_B · M / Qp, with M = ρ L_eff / S the duct's acoustic mass (L_eff with both end corrections, as for the tuning).
- **Defaults:** Ql = 7, Qp = 100. Both are editable per project.
  - Ql = 7 is the value the literature calls most typical (Bywater & Wiebell's alignment tables assume it). WinISD defaults to 10, according to its users, so our curves are slightly less optimistic than WinISD's out of the box.
  - Qp = 100 is a good port: small losses.
- **Not covered in v1:**
  - **Sealed chambers** get no leakage term: they are airtight by design, and in Small's closed-box theory absorption (stuffing, v2) dominates instead.
  - **Distributed chambers** (Par segments, as in the mirrored and MTB cone chambers) get none either.
- **Folded rear-loaded horn:** leakage on the rear chamber and vent loss at the line's throat, both at the chamber's resonance with the line (the tuning read-out), with M the mass of the whole line.
- **Split-path paraflex:** leakage on the cone chamber and loss at the long path's start, both at the chamber's resonance with the long path; loss at the bay's start, at the short path's quarter wave. M is each path's mass.

## Project state

One object holds everything: enclosure type, parameters, driver, drive, losses, snapshots. Everything on screen is derived from it.

- **Parameters per type:** the project keeps one set of values per enclosure type, so switching type and back loses nothing.
- **Drive:** volts at the terminals, or watts into Re (V = √(P·Re/n) for n drivers per cabinet).

- **Save/load:** that object as JSON, with a `version` field for migrations. The driver's parameters are stored in the project, so editing the library cannot change an old design silently.
- **Undo:** a stack of past states.
- **Comparison:** a snapshot is a named copy of the solver input, shown dashed on the charts. Snapshots are saved in the project; their curves are recomputed at the current frequency range. At most 5, each with a fixed colour slot for its whole life.
- **Units:** the UI shows mm, L, cm² and Hz. Specs sent to the solver are SI.
- **Driver library:** built-ins ship with the app. User drivers live in the app-data folder (through Tauri), or in local storage when running in a browser during development.
- **User enclosure types** (format version 2):
  - the project stores the source of each one it uses, in `sources`, so a project file opens without the library;
  - the library, `enclosures.json` (or local storage), lists the user's types for the Enclosure menu;
  - choosing a library type copies its source into the project; after that, the project's copy wins.
- **Stack** (format version 3), in `stack`:
  - `designs`: a name, a colour slot and a copy of the solver input; the one without a copy is the current design, live;
  - `cabinets`: placements (design index, left edge, bottom, setback, facing, rotation in quarter turns, high- and low-pass or null, muted), with ids for selection;
  - `field.ground` (`rigid`, `none` or `room`) and `field.room` (walls along its own axes, rotation; kept when the ground changes);
  - `field`: the map's frequency, plane height, ground and range;
  - `mics`: position and height, and a colour slot (1–8) that is also the name, M1 to M8.

## Milestones

| # | Content | Done when | Status |
|---|---|---|---|
| 1 | `drevezak-cabinets`: sealed, vented, X1; WASM `build` and `drag` | Volumes, tunings and networks match the prototypes | Done, with every type: charts match at 1e-9, volumes and tunings at 1e-11, warnings exactly |
| 2 | App scaffold, first page | Choose an enclosure type and driver, sliders, charts, warnings, save/load, in the browser and in Tauri | Done. Browser: tested headless. Tauri: builds; its window was not seen (below) |
| 3 | Exploration | Section with handles, acoustic diagram, comparison, undo, losses, remaining enclosure types | Done |
| 4 | 3D view | Extruded section, live | Done |
| 5 | Release | CI builds installers (Tauri's GitHub Action, Windows and Linux runners); `cargo-about` and an npm equivalent bundle third-party licence notices; every parameter has help text | Written, not yet run on GitHub. Notices: `scripts/notices.sh`. Unsigned |

Third-party licences:
- The WASM solver's crates and the bundled npm packages (Svelte runtime, clsx, uPlot, three.js, CodeMirror 6 and its Lezer and helper packages, Tauri's JS API) are MIT, Apache-2.0, BSD or Unicode-3.0.
- The Tauri shell adds MPL-2.0 crates. `cssparser`, `selectors` and `dtoa-short` only run at build time, inside a proc-macro. `option-ext` (via `dirs`) is linked into the binary: every Tauri app carries it.
- Policy: any licence except GPL and AGPL (decision below). All of the above allow distributing the binaries with drevezak's own code under MIT-0, as long as the installers include the notices. `scripts/notices.sh` writes them; the release build ships them next to the app.

## Open questions

- **Code signing.** Unsigned Windows installers trigger SmartScreen warnings. Signing costs money: a certificate, or a signing service. `release.yml` builds unsigned until this is decided.
- **Linux AppImage.** It bundles WebKitGTK and GTK. Their licence (LGPL) is allowed, but their notices are not in `THIRD-PARTY-NOTICES.txt`, which covers only crates and npm packages. Ship .deb and .rpm only (they depend on the system's copies), or add the LGPL notices and a source offer.
- **The desktop window under WSL.** The Tauri build starts, but its window never appeared under WSLg in testing. WebKitGTK cannot open `/dev/dri` there, and the cause was not established. Check the shell once on a real desktop before the first release.
- **macOS.** Possible with Tauri, but it needs an Apple developer account (paid) for notarisation, or Gatekeeper blocks the app.
- **Presets of other people's designs.** The X1 (Rog Mogale) and MTB-246 enclosure types ship with names and default dimensions taken from their designers' drawings.
  - MTB-246: kept as is (author's decision, 2026-12-14): it is cited, and the use is non-profit. Marc.O publishes it for personal builds.
  - X1: before release, check that publishing it is fine, or give it a neutral name and dimensions.
- **Catalogue licences.** Which plan licences may ship in the public app, and which stay in the private folder. Marc.O's forum plans stay private, like the MTL-46. Whether the public app may list a non-redistributable plan as a link only (name, author, URL, topology, driver size; no dimensions).

## Decisions

| Decision | Why |
|---|---|
| Public release under MIT-0 | The author's choice: anyone may use, change and redistribute, without attribution. |
| Dependencies under any licence except GPL and AGPL | The author's choice. drevezak is MIT-0 anyway; weak copyleft (MPL, LGPL) only asks for notices and available source, which a public repo and the bundled notices give. Strong copyleft would bind the whole app. `about.toml` enforces it, by listing what is accepted. |
| Tauri + web frontend rather than PySide6 | Small installers; a browser version comes almost free through WASM; SVG suits the drag handles. Cost: the GUI is written in TypeScript, not Python. |
| Solver in WASM, inside the frontend | No IPC per update; the same build runs in the browser for development. |
| Stateless WASM API (specs in, typed arrays out) | WASM-side objects must be freed by hand: solving on every slider move would grow WASM memory, which never shrinks. |
| Geometry in Rust, not TypeScript | Physics, section, 3D and diagram come from the same numbers and cannot disagree; geometry is tested against the prototypes. |
| Diagram generated from the network | Shows what is simulated; works for every enclosure type without per-type drawings. |
| Parameter schema drives the UI | New enclosure types need no frontend code. |
| Losses as `branch` elements | No solver change for v1. |
| Ql = 7 by default, not WinISD's 10 | 7 is the typical measured value in the literature; erring on the lossy side keeps peaks honest. |
| Svelte 5, uPlot, plain three.js | Svelte: the lightest framework. uPlot: fast enough for live log-axis charts. three.js without a wrapper: the 3D view is a few extrusions. |
| Vent ducts carry only the inner end correction (0.614·a) | The radiator at the mouth is a flanged piston: its mass load is the outer end correction already. The prototypes add 1.46·a to the duct and count the outer end twice: their simulated tunings sit below the ones they display, by up to ~14 % for the X1 slots. Prototype parity is still tested, by patching the duct lengths. |
| Classic types use round ports | Volume-first types need one port shape to size from; round is the common case. Slots stay in the custom types. |
| Losses checkboxes, plus Ql and Qp sliders, per project | Losses change peak heights visibly; comparing with and without them is part of exploring. |
| `app/src-tauri` outside the Cargo workspace | Tauri needs a newer Rust than the workspace's `rust-version` (1.85), which would otherwise hold its dependencies back. |
| MTL-46 as a generic folded rear-loaded horn; its dimensions outside the repo | Marc.O's MTL-46 plan is "all rights reserved" and for his forum's members. The type has neutral defaults; the author keeps a private project file with the plan's dimensions. |
| Paraflex plans as a generic split-path type; their dimensions outside the repo (2026-12-14) | Same reason as the MTL-46: the plan the type was built from stays private. The type has neutral defaults. Built from today's elements: both paths meet at one node, so no new solver element (N-port, Y matrix) was needed. |
| Full-screen charts cover the main area, not the window (2026-12-14) | The controls stay usable, so the zoomed chart follows the sliders live. Gestures: drag a box (or along one axis) to zoom, wheel for frequency, Shift+wheel for level, right-drag to pan as in the 3D view, double-click to fit, Esc to close. |
| Stack: front view to place, top view to read (2026-12-15) | Stacking up and sideways is what a canvas does well; depth is a setback field, facing a select. The map, below the front view, shows the result from above, the stack at the top firing down the screen (first-angle projection, so X lines up). Answers decision 1 of `TODO_CLAUDE.md` item 7. |
| Stack rotation: quarter turns in the front view's plane (2026-12-15) | What a front-view canvas rotates: a cabinet laid on its side or upside down. Clockwise as seen from the front, applied after turning round; a turn keeps the cabinet's centre across and its bottom, so it stays on what it stands on. Facing sideways (a turn about the vertical) is left out until an array needs it. |
| Stack designs run through the enclosure language (2026-12-15) | Only the language places openings (derived from the drawing, or `at`). The built-in types run through their ports (`drevezak_lang::port`), checked against the Rust types by `parity.rs`. The Cabinet tab still runs the Rust types. |
| Stack field: decoupled monopoles over a mirror image (2026-12-15) | Each design is solved alone at one cabinet; each opening is a point source, plus its image under rigid ground (a cabinet on the ground matches its charts). Exact for direct radiators; for horns and large mouths, coupling waits for the radiation N-port. No directivity, shadowing or diffraction. |
| Stack map: coarse while changing, fine when idle (2026-12-15) | A map of 8 vented cabinets on rigid ground (48 terms) at 240 × 260 cells costs ~65 ms with a polynomial sin/cos. The coarse grid (~0.5 M terms × cells) follows sliders and drags; 180 ms after the last change a ~4 M grid replaces it. |
| Stack computations on Web Workers; the Cabinet tab on the main thread (2026-12-15) | The map and the mics each have a worker that runs the latest call asked of it, newer calls replacing waiting ones (`lib/background.ts`); a frequency step costs ~7 ms of main thread instead of ~20. The Cabinet tab's `evaluate` stays synchronous: ~1 ms, and handle drags need the answer in the same frame. If a worker cannot start, its calls run on the main thread. |
| Mic phase and group delay without the time of flight (2026-12-15) | At 15 m, sound takes ~44 ms: the raw phase wraps dozens of times and the group delay is mostly travel. The solver takes out the time from the nearest opening, as a measurement's delay compensation does; relative phase between cabinets at one mic is untouched. On axis, far away, a single cabinet's group delay then equals its Cabinet tab chart. |
| Stack map colours: 3 dB bands from red to blue (2026-12-15, was one blue) | The author's choice: loud red, quiet blue. Moreland's cool-warm map (ParaView's default for scalar fields), through light gray, resampled at equal perceptual steps (OKLab ΔE ≈ 8 between bands: sampled evenly along the table, the three middle bands were ΔE 5 apart). Both ends dark, so one ramp serves light and dark mode. Banded so that a level reads off the legend; 12 bands below a top taken 1 m away from every source, where the monopole's 1/r would otherwise set the scale. |
| Stack room: a shoebox, as a modal sum (2026-12-15) | The author asked for a box. Image sources (the plan) need hundreds of reflection orders for a lightly damped room at bass frequencies, so core's `room` sums the rigid box's modes instead, damped per wall (admittance α/8, Morse's first-order perturbation: oblique modes decay as Sabine says). Valid while α stays below about 0.3; α does not depend on frequency yet. Convergence: each mode weighted by e^(−k_n²s²/2), which turns each source into a Gaussian of width s, then that factor divided back out (e^(k²s²/2)); exact from about 3·s off a source. Checked against image sources in a lossy medium (within 0.05 dB). Openings are grouped by depth, which cuts the work about 2.5× for one row of cabinets. Measured in Node, 8 cabinets, 10–500 Hz: maps under 0.1 s; 3 mics 0.1 s in a club (750 m³), 0.3 s in a hall (6000 m³), 1.2 s in an arena (30 000 m³). Mics read only the direct sound's time of flight, as before. |
| Stack room rotation: about the stack (2026-12-15) | The author's choice: turning the room puts the stack in a corner or along a side wall without moving it. The room stores walls along its own axes and an angle about the stack frame's origin; the panel field and the map's handle turn it about the stack's centre instead (walls shifted so that the centre keeps its place in the room), so the stack faces another way but stays where it was. The solver computes the map on a grid in the room's frame, which keeps the modal sum separable; the frontend paints it turned. Mics outside the room are named and left out rather than failing all of them. |
| Stack mute per cabinet (2026-12-15) | A placement flag: a muted cabinet keeps its place, footprint and snapping but gives no sources, so the map, the mics and the mics' time of flight (from the nearest opening still sounding) leave it out. |
| Stack filters per cabinet, as analog prototypes (2026-12-15) | The author's choice for a first DSP: a high- and a low-pass on each cabinet (decision 2 of `TODO_CLAUDE.md` item 7, channels later). Linkwitz–Riley 12–48 and Butterworth 6–48 dB/oct, in core's `dsp`. A filter multiplies the cabinet's opening flows, which is exact since the network is linear, so no re-solve. At bass frequencies a 48 kHz DSP's response equals the analog one. |
| Chart zoom resets each time a chart opens (2026-12-14) | Simplest, and never shows a stale view after the design changed. The zoom lives in the scale range functions, so live updates keep it while the chart is open. An x zoom refits the level to the frequencies on screen. |
| Private designs built into local builds only | The author wants their private designs at hand in their own app. A Vite plugin reads project files from a folder outside the repo (`drevezak-private`, or `DREVEZAK_PRIVATE`) into a "Private designs…" menu. CI has no such folder, so releases carry none. |
| Horn tuning read-out solved with the line as exact ducts | The line holds about as much air as the chamber, which puts a lumped Helmholtz estimate well off. Solving X(f) = 1/(ωC) for the line's input reactance lands within 1 % of the solved impedance minimum. |
| Notices list exactly what ships | A Vite plugin records the packages in the bundle. Svelte's runtime is included, its compiler is not, and nothing is guessed from `package.json`. |
| Enclosure editor: a modal dialog over most of the window (2026-12-14) | The author's request. Code on the left; section, 3D and diagram stacked on the right; errors and read-outs under each side. The section is not draggable there: handles move the project's values, and the editor previews its own. |
| CodeMirror 6, loaded on demand | Modular and MIT; highlighting, lint, search, history and autocomplete (completions, parameter hints, hover docs; the knowledge comes from `drevezak-lang`'s `assist`, through WASM). A separate chunk, fetched when the editor first opens. Monaco is several MB; a homemade editor fails on selection, IME, undo and accessibility. |
| Preview rebuilt 150 ms after typing stops, keeping the last good one | A rebuild analyses, builds and solves the source: 1.1 ms for the slot template at 400 frequencies (Node, measured 2026-12-14; `analyze` alone 0.13 ms). While the source has errors the preview stays, faded, and the errors list under the code. |
| Save keeps the editor open | Writing a cabinet is iterative: save, look at the charts behind, go on. Close asks before dropping unsaved text. Saving switches the project to the type, as one undo step. |
| User types may not reuse a built-in id; saving a new type over an existing user id replaces it, with a notice | Ids key the project's values and sources. A notice is enough: the replaced source is still in any project that used it. |
| Project format version 2 (`sources`) | Older apps refuse version 2 files rather than open a project whose enclosure they cannot build. Version 1 files load unchanged. |
| Web version on GitHub Pages (2026-12-15) | The browser build needs nothing the static site lacks: the solver is WASM, files and libraries have browser fallbacks. `pages.yml` deploys `main` only after `ci` passes on it (`workflow_run`, pushes to this repo only, so a fork's branch named main cannot deploy). Built with `--base=./`, so it works under `/drevezak/` or a custom domain, and the desktop build is unchanged. The site redistributes the solver's crates and the npm packages: `scripts/notices.sh web` serves their notices beside it, linked from Help. |
| User manual: Sphinx, shipped in the app (2026-12-15) | The author's request: a complete manual in `docs/sphinx`, its HTML in every build (`app/public/docs`), opened by a Documentation button. MyST Markdown, like the other docs; a theme with search, dark mode and narrow windows (Furo at first, now the PyData theme: see below). A modal dialog with a same-origin frame, so it works the same in the browser, on GitHub Pages and in the desktop shell (no second window, CSP unchanged); links out of the app open a new tab in the browser and are plain text in the shell. Reference pages (types, drivers, language) are generated by `cargo test` into `docs/sphinx/_generated`, which rewrites stale ones and fails, so they cannot drift from the code. Sphinx runs in its own venv, made by `make docs`: Python ≥ 3.10 becomes a build prerequisite. Formulas in Unicode on the other pages; the math pages use MathJax served from the manual itself (next row). |
| Math pages: executed notebooks, local MathJax (2026-12-15) | The author's request: every formula and every computation behind the charts, notebook style, for the cabinet and the stack. MyST text notebooks (myst-nb), run by every docs build: they redo the computations in NumPy/SciPy from the formulas and compare with the app's numbers in `docs/sphinx/_generated/math/*.json`, which `crates/drevezak-wasm/tests/manual.test.mjs` writes from the WASM entry points (it rewrites stale files and fails, like the reference pages). A disagreement fails the build, so the pages cannot drift from the solver. Text notebooks rather than .ipynb: readable diffs, no committed outputs. MathJax 3 (`tex-svg-full`, Apache-2.0) comes from npm (`docs/sphinx/package.json`) and is served from `_static`: it works offline, and with no inline configuration the shell's CSP (`script-src 'self'`) holds. The docs venv gains NumPy, SciPy, Matplotlib and a Jupyter kernel; the build takes about 10 s more. The same test checks the numbers the first-design tutorial quotes. |
| Manual theme: PyData instead of Furo (2026-12-15) | The author's request. Sections in a top bar (one `index.md` per folder, short labels: one or two words, as the author asked, so the bar fits the documentation dialog), each section's pages on the left, the page's headings on the right. It bundles Bootstrap (MIT) and Font Awesome Free (icons CC BY 4.0, fonts SIL OFL 1.1, code MIT): their licence texts are in `docs/sphinx/theme-licences.txt`, appended to the notices. Three small inline scripts per page (the light/dark choice, two search options); if a CSP blocks them, the theme's own script still sets the mode and nothing else depends on them. |
| Screenshots from a script (2026-12-15) | `make screenshots` (`app/scripts/screenshots.mjs`, playwright-core as a dev dependency) starts its own dev server with an empty private folder, so the private designs never show, and retakes every image at 1440 × 900. Retaking them after a UI change is one command; the images still need a look before committing. |
| Design and driver catalogue, sorted by facets (2026-12-15) | The author's plan: hundreds of designs transcribed from free plans online (free loudspeaker plan sites, Marc.O), and hundreds of drivers. A design may carry its driver. One browser, with search, sorts them by facets (topology, driver size, …) rather than by stored folders. Every entry records its provenance and licence. The browser is built (below); the catalogue is not. |
| Toolbar regrouped (2026-12-15) | It wrapped at 1440 px and changed between tabs. Now the same on both: tabs, a File menu (with the private designs), undo, the file name, a Help menu (manual, shortcuts page, about). The enclosure type, its description, preset and editor moved to an Enclosure panel at the top of the Cabinet tab's left panel, beside the Driver panel it mirrors. The preset menu shows the preset the values match, or "Custom values", without storing anything in the project. Built-in types open in the editor as a copy (`<id>_copy`, current values carried over at the value shown, so degrees stay degrees where the language keeps radians); user types can be removed from the library. First step towards the design browser (catalogue decision above). |
| Design browser (2026-12-16) | One window replaces the Stack's "Add a design" menu and joins the type and preset menus: every design (built-in presets, the user's types, private designs, snapshots, a project file's design), a tree grouped by facets (type; origin › type; driver › type) while the search is empty, a ranked list ("type › name") while it is not, and a preview (section, read-outs, SPL against the current design). Opening a design is one undo step (`app.change`), not a project load, so it needs no discard prompt; File › Open still loads whole projects. The focus stays in the search field (ARIA combobox over a tree or a listbox), as in VS Code's quick open: a filtered tree with groups opening on their own reads badly. Search: hand-written word matching (substring, else a short subsequence), enough for hundreds of entries; uFuzzy (MIT) if typo tolerance is wanted. Topology and driver-size levels wait for `family` in the language and the catalogue's driver sizes; the outside size column comes from `stackCabinets`, on the main thread (to move to a worker lane when the catalogue grows). |
| Coupled stack (2026-12-16) | The author's request: a complete simulation, with coupling. Until now each design was solved alone under the Cabinet tab's half-space loads and its openings summed (decoupled superposition). Now, outdoors, every design is reduced once to its radiators (`Network::ports`: U = V·b − A·π, exact by linearity; one LU per frequency with one right-hand side per radiator), and the stack's radiators are solved together, (I + A·Z)·U = V·b, Z the radiation matrix of every opening (monopoles, as the field already assumed, plus ground images). Cheap: a few radiators per cabinet, so the stack-wide system stays small, and identical cabinets share one reduction. Self load: a monopole's resistance ρck²/4π, so that power put out equals power carried away (tested on a far sphere); the reactance of the flanged pistons it stands for (its radiator's count times its share, at least 1: two vents drawn at one point are two pistons there), so that tunings stay as the Cabinet tab reads them. The Cabinet tab is unchanged (it matches the prototypes). Filters now scale the drive; a muted cabinet still moves. Always on; the debug option "Disable coupling" compares (it was a box on the map until the debug popup, same day). Effect (2026-12-16; four default cabinets side by side on rigid ground, mic on the ground 10 m ahead, no filters): below 120 Hz, at most 0.3 dB for the sealed box, 0.7 dB for the vented one, 1.5–2.0 dB for the bandpasses and 0.7–3.3 dB for the horn and slot types (rectangular slots since the same day); about half of it from the ground's images (in free field, half as much or less). Above 120 Hz, 4.7–12.7 dB for the horn and slot types, the largest at the bottom of deep dips. `stack/map.md` quotes them and `manual.test.mjs` checks them. The Cabinet tab's cabinet count, the other model of packed cabinets, disagreed by up to 12 dB for four X1s below 120 Hz; now within 2.6 dB for every type (next decision, and `docs/sphinx/math/packing.md`). In a room since the same day (decision below). Not yet: the cabinets' faces as baffles (decoupled overstates a raised opening's resistance, coupled understates it); per-cabinet charts under coupling (excursion, impedance); a coupled Cabinet tab (its N packed cabinets as a real array). |
| Coupling in a room (2026-12-16) | The author's request, with the debug popup. The radiation matrix is the open air's over a rigid floor plus `Room::reflections`: the room's Green's function less the direct sound and the floor image. Finite, but its modal sum converges as slowly as the whole, so it is split as Ewald sums are: the modes, weighted by a Gaussian of width s = 1 m (at most 2.5/k), give every image's long-range part; each image within 5·s adds its short-range rest in closed form (complementary error functions, through the Faddeeva function by Weideman's 32-term approximation, 1e-12). Near images are those of rigid walls (lightly damped walls barely change them). Openings are grouped by radiator before the modal sum. Checked against an image sum in a lossy medium (5e-4), a rigid room's loads are purely reactive, a turned room gives the same flows, and the manual's NumPy reimplementation matches the app to 1e-9 dB. Cost (8 vented cabinets, 3 mics, 282 frequencies, WASM): 0.2 s in a 750 m³ club against 0.1 s decoupled; 2.5 s in a 30 000 m³ arena against 1.2 s, the modes' count growing with volume × frequency³. Effect in the manual's example hall: up to 1.7 dB at the mics, against 0.6 dB outdoors. |
| Debug popup (2026-12-16) | The author's request: a small "debug" link at the toolbar's right end, with options to look under the hood: generation times, their history (bars, last 60 runs), and "Disable coupling", which replaces the map's Coupling box. Every option is unchecked in normal use, so it reads "Disable coupling" rather than "Coupling" (the author's rule for debug options). Kept in localStorage, not in projects: a project file describes a design, not how to inspect it; `stack.field.coupled`, saved on 2026-12-16 only, is dropped on load. Run times come from where the call ran (the workers time their own calls), and are recorded only while shown. |
| Folded tapped horn (2026-12-16) | The author's request, to test against a real tapped horn. A generic built-in type (`th`, `tapped.rs` and `th.dvz`): one sloped divider, the driver in it, the cone tapping the upper leg near the closed throat and the magnet the lower leg near the mouth; seven Par segments along the legs' centre lines, each fold two segments through the gap's middle. Chosen over a three-leg zig-zag, whose legs contract at the folds. No chamber and no vent, so no losses. Checked once against Marc.O's MTH-4654 (a private design in `drevezak-private`, written as a language type with no new language features): within 0.4 dB on average from 40 to 120 Hz, F3 within 1.2 Hz (`docs/sphinx/reference/validation.md`; the plan is all rights reserved, so only its name and headline figures are published: citing it by name is the drevezak author's decision, 2026-12-16). The generic type cannot place that design's 130 Hz peak: one fold. |
| Slots and mouths radiate as rectangles (2026-12-16) | The cabinet count and the coupled stack disagreed by up to 12 dB below 120 Hz for four X1s. Cause: the count merges the four slots into one opening, which radiated as a circular piston of four times the area: its end correction (0.29 m for the bottom slot) more than doubled the exact rectangle's (0.13 m), detuning the array by up to 10 Hz. Now a radiator may carry a `side` (its height across the direction packed cabinets join it in): it is then a flanged rectangle, exact (`acoustics::rect_piston`, checked against the far field's power), and tunings use its end correction (`flange_end`). Slot vents (`Vent.side`; `slot(...)` in the language) and joined mouths (side = area / extrusion; `joined` open ends and radiators) are rectangles; round ports and cones stay circles; the inner end correction stays the circle's (another approximation, not part of the disagreement). The stack's openings take the same side. Changes single cabinets too: slot tunings rise by 0.3–4 Hz. Prototype parity patches the radiators back to circles. Agreement after (four default cabinets packed along the extrusion, packing's effect in each model, the ground's effect on one cabinet removed): within 1.5 dB below 120 Hz for every type but the paraflex (2.6 dB) and the F1 (1.9 dB). The rest: monopole mutual terms between touching mouths in the stack (slightly low), no mutual radiation between separate ports in the count. Exact mutual terms came next (next decision). |
| Openings of one face couple as flanged pistons (2026-12-16) | The author's choice among the long tasks of `TODO_CLAUDE.md` item 7. In the stack, touching mouths of packed cabinets loaded each other as free-field monopoles (4π, a point) while each one's own reactance was a flanged piston's (2π, its size): cutting a mouth into touching pieces lost air mass, so the packed cabinets tuned high. Now each opening has a patch: its nearest box face, its rectangle there (a slot or joined mouth its side by the rest, otherwise a square of its area), in the stack frame; faces of cabinets in one plane that touch along an edge merge (within 2 cm: a slit that narrow is too stiff to carry air at bass frequencies, and still a flange). Two openings of one face keep the monopoles' mutual resistance (power put out still equals the point field's, the far-sphere test) and take the reactance of two rectangular pistons in one flange (`acoustics::rect_pair`: 1/R closed by inclusion–exclusion over 16 rectangles, the smooth rest by Gauss–Legendre over the offset trapezoids; within 10⁻⁵ of a direct integral). Beyond the two diagonals added, points in one flange: within a few percent, and it keeps the cost low (exact everywhere made 8 MTBs 11× slower; now 1.5×, with a per-matrix memo). The rigid ground follows the same rule (`Footing`): a face standing on it makes one flange with its image, so an opening's image, and its neighbours', load it as mirrored pistons (a slot at the foot of a face and its image are one slot of twice the height; before, a point at its equivalent radius); a bottom face lying on it has the ground for flange, so images add their resistance only (before, the mirrored X1's mouth counted the ground twice). Tests: a mouth cut in two, and a slot on the ground with its image, keep their impedance within 10⁻⁵. Effect: in the stack, two packed one-driver X1s and one two-driver X1 agree within 0.3 dB below 120 Hz (0.95 dB before, 2.4 dB decoupled). Against the cabinet count, which has no ground, compared in free field: within 1.0 dB for every type but the tapped horn and the paraflex (1.2, 1.4 dB; were up to 1.7 dB); the bandpasses' separate ports, which the count does not couple, moved away (0.8, 1.0 dB). On rigid ground up to 2.7 dB: the images of the openings at a face's foot change packing, which the count cannot follow. Not done: the faces as baffles for the resistance and the field; a face as a finite flange (it counts as infinite: up to twice the free-field reactance between far openings of a small face); openings on different faces still couple as points. |
| Narrow screens (2026-12-16) | The author's request: a responsive web version. Below 900 px wide the shell becomes one scrolling column: the left panels flow into CSS columns of at least 300 px, then the views at fixed heights, the read-outs, and the charts at a fixed row height, two columns (one below 420 px); the Stack tab likewise (front view, map, mics' charts three across, one below 560 px). `Charts` takes its columns and least row height from the CSS variables `--chart-columns` and `--chart-row` a parent sets, so the layouts stay in CSS. Dialogs cap their widths to the screen and stack their inner columns; menus move left to stay on screen; a full-screen chart is fixed to the screen. Above 900 px nothing changed (pixel-identical at 1440 and 1024 px). Not done: zooming charts by touch (uPlot's selection wants a mouse); the section and front view keep `touch-action: none`, so the page does not scroll over them. |
| Smoothing, as REW (2026-12-16) | The author's request: 1/N octave and psychoacoustic. REW's choices (1/48 to 1/1 octave, psychoacoustic, ERB) and widths, from its help; where the help is silent, drevezak's own: a Gaussian window in log frequency whose area is that of the 1/N-octave rectangle, truncated at ±4σ; the mean of the power (|p|²), so dips fill in; psychoacoustic a cubic mean of |p| (REW: "a cubic mean", of what unsaid), its width log-interpolated between 100 Hz and 1 kHz; ERB centred on f in log frequency. In core (`charts::smooth`), the frontend computing nothing acoustic; applied to SPL and power, their overlays and snapshots, and the mics' SPL. Phase and group delay too, as REW does (its help says so, not how): the unwrapped phase fitted with a straight line in log frequency under the same window, read at its centre (`charts::smooth_phase`; the mean inside, the trend kept at the ends), group delay from its slope. Complex smoothing (the complex pressure's mean) tried first and dropped on the author's review: it cancels late sound and the turns it adds (the MTB lost a full turn at 1/3 octave), and the author reads phase by counting turns. The unwrap is the one the unsmoothed group delay already uses. In a room above the Schroeder frequency, the 72 points per octave cannot follow the phase: raw and smoothed counts there depend on the grid (documented on the mics page). One choice for every chart, in each smoothable chart's header, kept in localStorage like the debug options: a way of looking, not part of a design. |
| Full screen for the views, PNG export (2026-12-16) | Item 2 of `TODO_CLAUDE.md`. The section and the diagram/3D panel open over the main area like the charts, controls still live. Save PNG in every full-screen view, charts included: the view's title over its drawing at twice the screen's resolution, on the theme's surface. Hand-written (`lib/image.ts`) rather than a DOM-to-image library: those draw HTML through SVG foreignObject, which WebKitGTK renders unreliably. SVG views are serialized with their computed styles inlined (an image has no stylesheet), the 3D canvas read directly (`preserveDrawingBuffer`), a chart's uPlot canvas given its legend, drawn. Saved through the Tauri save dialog (new capability `fs:allow-write-file`), or downloaded in a browser. Not done: the Stack tab's front view and map. |
