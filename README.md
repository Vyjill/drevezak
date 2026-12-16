# drevezak

A loudspeaker-cabinet simulator in the spirit of Hornresp. This page is for anyone opening the repo: how to run the app, where each part stands, how to build and test, and how to call the solver from JavaScript or Python.

## Status

| Part | Where | State |
|---|---|---|
| Solver | `crates/drevezak-core` (Rust) | Done. Matches the prototypes to ~1e-13. |
| WASM bindings, for the GUI | `crates/drevezak-wasm` | Done. ~1 ms per full solve at 500 frequencies. |
| Python bindings, for scripting and tests | `crates/drevezak-py`, package `drevezak` | Done. |
| Enclosure types | `crates/drevezak-cabinets` | Done: sealed, vented, 4th- and 6th-order bandpass, folded rear-loaded horn, folded tapped horn, split-path paraflex, X1, mirrored double X1, MTB, F1. The custom types match the prototypes; the horns and the paraflex have none. |
| Enclosure language | `crates/drevezak-lang` | Every built-in type is written in it (`enclosures/*.dvz`) and checked against its Rust type; the app still runs the Rust types. Write your own in the app's editor. Design and status: [docs/enclosure-language.md](docs/enclosure-language.md). |
| App | `app/` (Svelte + Vite), `app/src-tauri` (Tauri v2) | v1 built, plus a Stack tab (open field or a box room, filters and mute per cabinet). Plan and decisions: [docs/gui-v1.md](docs/gui-v1.md). |
| Documentation | `docs/sphinx` (Sphinx, MyST, PyData theme) | The user manual, shipped in the app: Help → Manual (F1). Reference pages generated from the code. |
| Prototypes | `prototypes/` (numpy, PySide6) | Numerical reference: `tests/` checks the solver against them. |

## Run the app

The web version, built from `main` once CI passes: https://vyjill.github.io/drevezak/. It is the same app, with the browser in place of the desktop shell (see below for where it keeps your data).

To build it yourself, you need Node 22, Rust, Python ≥ 3.10 (for the documentation) and GNU make, plus the WASM setup below.
- Linux: Tauri also needs WebKitGTK 4.1 (`libwebkit2gtk-4.1-dev`).
- Windows: Rust's MSVC toolchain (Visual Studio Build Tools). GNU make from Scoop (`scoop install make`) or Chocolatey (`choco install make`); it works from cmd, PowerShell or Git Bash.

```sh
make help                      # every target, with what it does (also plain `make`)
make gui                       # the desktop app: app/src-tauri/target/release/drevezak-app (.exe on Windows)
make web                       # the same app in a browser, at http://localhost:5173 (Ctrl+C stops it)
make docs                      # the documentation alone, into app/public/docs (gui and web build it too)
make clean                     # removes the build outputs (keeps app/node_modules)
make distclean                 # also app/node_modules and Python leftovers: back to a fresh clone
```

On Linux, `make gui` finds Node 22 in nvm even when nvm is not loaded in the shell. To work on the app:

```sh
make wasm                      # the solver, as the npm package the app imports
make docs                      # the documentation, which the app serves at docs/index.html
cd app && npm install
npm run dev                    # in a browser: http://localhost:5173
npm run tauri dev              # as the desktop app, reloading live
npm run tauri build            # installers, into app/src-tauri/target/release/bundle/
```

In the app:
- Pick an enclosure type and a preset in the Enclosure panel, and a driver under it, on the left. Browse… (Ctrl+P) opens every design in one window: built-in presets, your types, private designs, snapshots; a tree by type, origin or driver, a search, and a preview against the current design.
- Shape the cabinet with the sliders, typed values or the red handles on the section. Read-outs, warnings, acoustic diagram, 3D view and charts follow live.
- Hover a part of the section to light up the elements that simulate it in the acoustic diagram, and the part in 3D; hover a diagram element for the reverse.
- Any chart opens full screen (its corner button, or a double-click) and stays live: drag a box to zoom, wheel to zoom the frequency (Shift: the level), right-drag to pan, double-click to fit, Esc to close.
- Snapshots keep a design's curves on the charts while you change it.
- Help → Manual (F1) opens the manual: every panel, the charts, the Stack tab, the enclosure language, the model and its limits. Help → About drevezak is a one-page summary.
- The Stack tab places cabinets together, of the current design or of frozen copies of any design, added through the same browser. Drag them in the front view (faces snap together; arrows nudge, R rotates), set exact positions, setbacks, facings, rotations, gaps, filters and mutes on the left. The map below shows their sound field from above at one frequency, on a plane whose height you choose, over a rigid ground, in free field or in a closed box room; hover it for the level. The cabinets are solved together: every opening loads every other one, its image in the ground, and in a room the walls' reflections. Mics (double-click the map) chart the SPL, phase and group delay where they stand. Maps and mics are computed on background threads (Web Workers).
- The **debug** link, at the toolbar's right end, shows the solver's run times and their history, and has **Disable coupling**, to compare with each cabinet solved alone. Kept in localStorage, not in projects.
- New… in the Enclosure panel opens the enclosure editor: write a cabinet in the description language, starting from a template or from a built-in type ("Built-in: …"), with the section, 3D view and acoustic diagram updating as you type. The declaration under the cursor lights up in every view; hovering the preview marks a part's declaration, and a click jumps to it. The editor completes names, fields, units and arguments (Ctrl+Space), shows a function's arguments on `(` (Ctrl+Shift+Space to reopen), and shows docs and current values on hover. Save adds it to the Enclosure panel's menu, under "Yours"; Edit… reopens it, Remove deletes it from your library. On a built-in type, Edit a copy… opens it in the language under a new id, with the current values.

The browser version keeps user drivers and enclosures in local storage; the desktop app keeps them in `drivers.json` and `enclosures.json` in its data folder. Both import the prototypes' `drivers.json`. A project file carries the sources of the enclosures it uses, so it opens anywhere.

### Private designs

For project files built from plans you may not publish. They stay out of the repo, and only your local builds show them.

- Put the project files (`*.json`, saved by the app) in a folder named `drevezak-private` next to the repo, or set `DREVEZAK_PRIVATE` to another folder.
- `make web` and `make gui` list them in the File menu, under "Private designs". A design opens as an untitled project.
- The files are built into that copy of the app: don't share a build made with them. CI has no such folder, so release builds have none.
- `make web` reloads when a listed file changes. A new file needs a restart.

## Layout

```
crates/drevezak-core/   solver: elements, driver, network (MNA), charts; pure Rust
crates/drevezak-cabinets/ enclosure types: parameters in, network, section, read-outs out
crates/drevezak-lang/   the enclosure description language: parser, evaluator, templates, built-in types
crates/drevezak-wasm/   wasm-bindgen bindings: stateless, NetworkSpec in, Float64Arrays out
crates/drevezak-py/     PyO3 bindings, built by maturin as drevezak._solver
python/drevezak/        the Python package (scripting, notebooks, tests)
app/                    the frontend (Svelte 5, TypeScript, uPlot, three.js)
app/src-tauri/          the desktop shell; outside the Cargo workspace, own Cargo.lock
Makefile                make gui, web, wasm, docs, screenshots, clean, distclean; Linux and Windows
scripts/build-wasm.mjs  builds crates/drevezak-wasm/pkg, an ES module the frontend imports (make wasm)
scripts/build-docs.mjs  builds docs/sphinx into app/public/docs, in its own venv (make docs)
scripts/notices.sh      third-party licence notices for the installers (cargo-about)
.github/workflows/      ci.yml: every check below; release.yml: installers on a v* tag; pages.yml: the web version
tests/                  solver vs prototypes, every cabinet × driver × 1/2/4 cabinets
prototypes/             the numpy simulators: see prototypes/README.md
docs/                   gui-v1.md: the GUI plan; enclosure-language.md: the language;
                        transparent-front.md: infinity-mirror build notes
docs/sphinx/            the user manual (MyST pages); math/: executed notebooks;
                        _generated/: reference pages and the app's numbers, from the code
editors/nvim/           Neovim support for .dvz files: file type, highlighting, icon
```

## Build and test

Needs Rust ≥ 1.85 (the Tauri shell: a recent stable), Python ≥ 3.10 and Node 22. Run everything from the repo root.

**Rust:**

```sh
cargo test                            # solver physics; enclosure types vs the prototypes
```

**WASM.** One-time setup: the wasm-bindgen CLI must be exactly the `wasm-bindgen` version in `Cargo.lock` (0.2.130 today).

```sh
rustup target add wasm32-unknown-unknown
cargo binstall wasm-bindgen-cli@0.2.130
```

Then:

```sh
make wasm
node --test crates/drevezak-wasm/tests/*.test.mjs   # WASM vs native, enclosure types, errors, memory, the manual's numbers
```

**Python**, in a venv:

```sh
python -m venv venv && . venv/bin/activate
pip install maturin numpy scipy pytest
maturin develop --release             # builds and installs drevezak into the venv
pytest                                # solver vs prototypes (210 cases)
```

**Documentation.** The manual's pages are `docs/sphinx/**/*.md`, MyST Markdown. Two kinds are checked against the code:
- **Reference pages** (each enclosure type's parameters, presets, handles and network; the drivers; the language) are generated into `docs/sphinx/_generated`: `cargo test` rewrites the stale ones and fails.
- **The math pages** (`docs/sphinx/math/`) are notebooks the build runs. The three introductory notebooks check analytical predictions. The other three compare their computations with the app's numbers in `_generated/math/*.json`, which `node --test crates/drevezak-wasm/tests/manual.test.mjs` rewrites when stale, and fails. That test also checks the numbers the first-design tutorial quotes.

Commit the rewritten files. Other hand-written pages are not checked: update them with the app.

```sh
make docs                             # -W: a warning fails the build; runs the math notebooks
make screenshots                      # retake docs/sphinx/_static/screenshots, then look at them
```

**App:**

```sh
cd app && npm run check && npm run build   # types, then the production bundle (needs make docs first)
```

After changing Rust code, rebuild before testing (`make wasm`, `maturin develop --release`). Regenerate the references, both from the Python venv:
- after changing the solver's physics: `python crates/drevezak-wasm/tests/make_fixture.py`;
- after changing a prototype model: `python crates/drevezak-cabinets/tests/make_fixture.py`.

## The network model

A cabinet is a network: nodes hold acoustic pressures, elements join them. Each element carries one flow (m³/s), in the direction given below.

| Element | Model | Flow |
|---|---|---|
| chamber (node, volume) | Lumped compliance V/(ρc²) | into the volume |
| branch (a, b, resistance, mass, compliance) | Lumped series R + jωM + 1/(jωC): leaks, lumped ports, passive radiators | a → b |
| duct (a, b, area, length) | Exact lossless tube | out of b |
| par (a, b, area at a, area at b, length) | Exact segment with area linear in length (Par horn, 2D wedge) | out of b |
| radiator (node, area, name, count, side) | `count` flanged pistons sharing `area`, half-space: circles, or rectangles `side` high | out of the cabinet |
| driver (driver, front, rear, count) | Thiele-Small, `Le` as a plain inductor; `count` in parallel | into front |

- SI units, rms. Charts use dB (SPL at 1 m, half-space), °, ms, mm peak and m/s.
- Port end corrections are up to the caller: lengthen the duct. A radiator already models the outer end, as a flanged piston, so only the inner end belongs in the duct. Give a slot's radiator its height (`side`): a long slot's end correction is far below a circle's of its area (`acoustics::flange_end`). `drevezak-cabinets` adds 0.614 × the opening's radius (unflanged end). The prototypes add 1.46 × the radius, counting the outer end twice: their tunings sit up to ~14 % lower than they display.
- The isolated network API reports total impedance. The Cabinet tab shows the first cabinet's impedance under mutual loading.
- Limits: small-signal and lossless (add a branch for damping or leakage: `drevezak-cabinets` adds Small's Ql and Qp losses that way), no port compression, outlets summed as if at the same point.

## From JavaScript (the GUI)

Nodes are named by strings; `"ground"` is the ambient air. Each call is self-contained, so the GUI can call `charts()` on every slider move. TypeScript types are in `pkg/drevezak_wasm.d.ts`.

```ts
import init, { charts, driverFromThieleSmall, logFrequencies, type NetworkSpec } from "drevezak-wasm";

await init();
const driver = driverFromThieleSmall({ fs: 33, re: 4.8, le: 1.8e-3, qes: 0.30, qms: 7.6, vas: 0.268,
                                       sd: 0.122, xmax: 9e-3, pRated: 900 });
const spec: NetworkSpec = { elements: [
  { type: "driver", front: "front", rear: "box", driver },
  { type: "radiator", node: "front", area: driver.sd, name: "cone" },
  { type: "chamber", node: "box", volume: 0.120 },
  { type: "duct", a: "box", b: "mouth", area: 0.02, length: 0.30 },
  { type: "radiator", node: "mouth", area: 0.02, name: "port" },
] };
const c = charts(spec, logFrequencies(10, 500, 500), 2.83);
c.spl, c.outlets[1].spl, c.excursion[0], c.impedance;   // Float64Arrays
```

Invalid specs throw an `Error` naming the problem, such as `element 3: duct area and length must be > 0` or ``unknown field `lenght` ``.

The enclosure types sit on top: a project in, everything the app draws out.

```ts
import { builtinDrivers, drag, enclosureTypes, evaluate } from "drevezak-wasm";

const project = { enclosure: "vented", values: { volume: 0.12, fb: 32 }, driver: builtinDrivers()[0],
                  frequencies: { min: 10, max: 500, points: 400 } };
const ev = evaluate(project);    // network, section, handles, readouts, warnings, charts
const moved = drag(project, "port", -0.3, 0.05);   // the values a drop there changes: merge them into values
```

- `enclosureTypes()` gives each type's parameter schema (units, limits, defaults, help) and presets.
- Values are SI; missing ones take their defaults. `drive` (default 2.83 V, 1 cabinet) and `losses` (default Ql 7, Qp 100) are optional.
- `evaluate` builds one cabinet and solves `drive.cabinets` copies together on rigid ground, packed along the extrusion. SPL uses a ground mic 10 m ahead, normalized to 1 m (+20 dB). Excursion and vent speed take the largest value across the array. Read-outs describe one cabinet.
- `evaluate` does not throw on an unsolvable design: `charts` is then null and `error` says why.

An enclosure written in the description language goes in the project's `source`; `enclosure` is then only a name.

```ts
import { analyze, enclosureTemplates, evaluate } from "drevezak-wasm";

const source = enclosureTemplates()[0].source;
const { diagnostics, schema, parts } = analyze(source);   // located errors (UTF-16 offsets), schema or null, part declarations
const ev = evaluate({ ...project, enclosure: schema.id, source, values: schema.presets[0].values });
```

- A source with errors gives an empty build, null `charts`, and its first error in `error`.
- `drag` works the same with a `source`.
- Network elements, section shapes and mounts carry a `part`: the declaration that made them (`rear_chamber`, `port`, `woofer`), named the same in the built-in Rust types. `parts` gives each declaration's span, so an editor can link the text to the views.

A stack is several cabinets, each a placement of one of a list of projects. Each project is solved alone, at one cabinet, and its openings add up as point sources over the ground; or, with `coupled`, every design is reduced to its radiators and all of them are solved together, each opening loading every other one (`drevezak_core::coupling`).

```ts
import { roomAcoustics, stackCabinets, stackField, stackResponse, stackScale } from "drevezak-wasm";

const designs = [project];                                    // built-in types run through their language ports
const [box] = stackCabinets(designs);                         // outer size (m) and openings, in the cabinet's frame; its section, and the frame mapping it there
const placements = [{ design: 0, x: 0, y: 0, setback: 0, reversed: false },
                    { design: 0, x: 0, y: 0, setback: 1, reversed: true }];   // a rear cabinet, turned round
const plane = { frequency: 63, height: 1.2, ground: "rigid", x: [-20, 20], z: [-5, 30], nx: 200, nz: 175, coupled: true };
const map = stackField(designs, placements, plane);
map.spl;                                                      // Float32Array of dB, nz rows of nx
const top = stackScale(designs, placements, plane, Float64Array.of(20, 40, 80), Float64Array.of(0, 1.2));   // the highest map top over those frequencies and heights
const mics = stackResponse(designs, placements, [[0, 1.2, 10], [5, 1.2, 10]], "rigid", project.frequencies, true);
mics.points[0].spl;                                           // and .phase, .groupDelay, .flight
```

- Stack frame: X to the right seen from the front, Y up from the ground, Z forward, towards the audience. `x` and `y` place the bottom-left corner of a cabinet's box seen from the front; `setback` puts its frontmost face behind Z = 0. `reversed` turns it round; `rotation` (quarter turns clockwise seen from the front, optional) then lays it on its side or upside down. `highpass` and `lowpass` (optional) filter its drive: `{ kind: "linkwitz-riley" | "butterworth", order, frequency }`, order 1 to 8 (even for Linkwitz–Riley). `muted` (optional) leaves the cabinet out of the field and the responses; it keeps its footprint.
- `ground` is `"rigid"` (an image source under the ground: a cabinet on the ground then matches the single-cabinet charts), `"none"` (free field), or a room: `{ x: [left, right], z: [front, back], height, rotation, absorption: { floor, ceiling, left, right, front, back } }`, coefficients 0 to 1. The walls lie along the room's own axes: the stack frame turned by `rotation` (°, clockwise seen from above, optional) about the vertical through its origin. Every opening and point must be inside the room. In a room, the map's grid (`x`, `z` of the plane) is in the room's frame, and cells outside it are NaN. `roomAcoustics(room)` gives its volume, Sabine reverberation time and Schroeder frequency.
- `coupled` (the plane's field, `stackResponse`'s sixth argument; optional, default false; the app sets it): solve the cabinets together, outdoors or in a room. A muted cabinet then gets no drive but still moves with the others.
- Coupled responses include `cabinets` with the placement index, peak excursion per driver element (mm) and impedance magnitude (Ω, null when muted). Select a cabinet in Stack to display its curves.
- Room mics use a denser internal grid. The optional seventh argument `refine` defaults to true. Pass false for an exact input grid. Use `smoothPhase(freqs, point.unwrapped, how, true)` when the response includes `unwrapped` (degrees).
- `stackResponse` solves the designs once for all its points. Phase and group delay leave out each point's `flight`: the time (ms) sound takes from the nearest opening.
- A design that does not build gets an `error` from `stackCabinets` and is left out of the field.

## From Python (scripting, tests)

Same model, as a builder: nodes are integers (`GROUND` = 0), and every element method returns the element's index.

```python
import numpy as np
import drevezak as dz

d = dz.Driver.from_thiele_small(fs=33, re=4.8, le=1.8e-3, qes=0.30, qms=7.6, vas=0.268,
                                sd=0.122, xmax=9e-3, p_rated=900)
net = dz.Network()
front, box, mouth = net.node(), net.node(), net.node()
net.driver(d, front, box)
net.radiator(front, d.sd, "cone")
net.chamber(box, 0.120)
net.duct(box, mouth, 0.02, 0.30)
net.radiator(mouth, 0.02, "port")

c = net.solve(np.geomspace(10, 500, 500), eg=2.83).charts()
c.spl["combined"], c.spl["port"], c.excursion[0], abs(c.impedance)
```

## Licence

[MIT-0](LICENSE): use, change and redistribute freely, no attribution required.
