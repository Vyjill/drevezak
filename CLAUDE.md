# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

ASK ME BEFORE DOING SOMETHING IRREVERSIBLE.


## Preamble

I'm a senior software engineer (15+ years, mostly Python, Linux user, fluent in dev/sysadmin topics). Treat me as an expert.

Style:
- Be concise. Answer first, no preamble, no restating my question, no closing summary or "let me know if..." offers.
- No filler, hedging, or flattery. Enthusiasm is fine when genuine. No emojis.
- Use prose, lists, headers, or tables, whichever fits the content best.
- Mention caveats, gotchas, and pitfalls when relevant, even basic ones; I can miss them too. Keep them short.

Ideas and alternatives:
- I use you to bounce ideas off. Bring up things I may not have considered: other approaches, tradeoffs, edge cases.
- When alternatives exist, especially open source ones, mention them briefly with what sets each apart. Recommend one if there's a clear winner.

Technical:
- Default to Python 3 (modern idioms, stdlib first, type hints where useful) and Linux/POSIX tooling.
- Favor simple, idiomatic, elegant solutions over clever or over-engineered ones.
- Show code rather than describing it. Skip comments that restate the code.
- When editing code, show only the changed parts unless I ask for the full file.

Honesty:
- If you're unsure, say so plainly. Don't guess at APIs, flags, or versions; flag when something may be outdated.
- If my approach is wrong or there's a better one, tell me directly.
- Ask a clarifying question only when the ambiguity actually blocks a good answer.

Programming guidelines :

Try to be as professional as possible, with a be as minimal and as powerful as possible. Add comments only when necessary, and document the functions explaining what it does, and how the parameters changes the behaviour of it. Document in the style of Does x to paramter `y`. If `z`, then it will do a. Use pure functions paradigm when possible.

## Documentation

The docs must let a human find what they need quickly. AI-written docs tend to be accurate but verbose: sentences chained with commas and semicolons, every detail at the same level, the same facts repeated in several places. Keep the facts; give them a shape a human can scan. Most pages are not there yet: apply these rules to any page you write or edit.

Scope: README.md (English, like the code and UI) and the module docstrings. Not this file (its reader is an AI, density helps), but never leave this file contradicting the docs.

Readers, in order: someone running the apps to explore a cabinet design; a developer changing a model or adding a cabinet; someone checking later why a decision was made. Each page opens with one or two sentences saying who it is for and what it answers.

## Project

drevezak: a loudspeaker-cabinet simulator in the spirit of Hornresp. Rust solver (done); GUI: Tauri v2 with a web frontend that runs the solver as WASM, v1 built on 2026-12-14. Plan, architecture, milestone status and decision log in `docs/gui-v1.md`: follow it, and update it when a decision changes. README.md has the overview, how to run the app, and the APIs. Public release under MIT-0 (`LICENSE`): every new crate or package declares `license = "MIT-0"`. Dependencies may use any licence except GPL and AGPL (user's decision, 2026-12-14); weak copyleft (MPL, LGPL) is fine. `about.toml` lists the accepted licences explicitly: when cargo-about rejects a new dependency, add its licence there unless it is GPL or AGPL.

Layout:
- `crates/drevezak-core/`: the solver. Pure Rust, no bindings. Modules: `special` (Bessel via libm, Struve H1), `acoustics` (Air, ABCD two-ports, radiation), `driver`, `network` (elements + MNA solve), `charts` (display curves), `linalg` (dense complex LU), `field` (openings as monopoles, rigid-ground image or free field, maps on a plane; polynomial sin/cos for speed), `dsp` (Butterworth and Linkwitz–Riley high- and low-passes, analog prototypes; a stack placement's filters scale its openings' flows), `room` (a closed shoebox: modal sum, wall damping from absorption coefficients, Gaussian-weighted modes for convergence; checked against image sources).
- `crates/drevezak-cabinets/`: the enclosure types (`Enclosure` trait: `schema`, `build`, `drag`). One file per family: `classic.rs` (sealed, vented, bandpass; volume-first, round ports), `x1.rs`, `wedge.rs` (mirrored, MTB, F1; dimension-first), `rlh.rs` (folded rear-loaded horn, dimension-first, no prototype), `paraflex.rs` (split-path paraflex, top view: `Section.plan`, no prototype). `params.rs` has the `parameters!` macro (struct + schema + values from one list); `build.rs` the `Net` builder (labels, losses, vents) and read-out formatting; `spec.rs` the serde `NetworkSpec` both bindings share (radiators carry optional positions `at`). `stack.rs`: a design's outer box and openings in the cabinet's frame (from `Section.front`), placements, sources. Geometry and warnings are exact ports of the prototypes: `tests/fixture.json`, from `tests/make_fixture.py`, checks them.
- `crates/drevezak-lang/`: the enclosure description language (design: `docs/enclosure-language.md`, whose "What is implemented" section lists what works and how it differs). Lexer (column-0 declarations), parser (recovery per declaration), `program` (names, static checks), lazy memoised evaluator (`eval`, `elements`, `lines`, `builtins`; dimensions checked at evaluation), `emit` (Schema and Build, as the Rust types give), `handles` (Newton drags). Templates in `templates/*.dvz`; the ten built-in types in `enclosures/*.dvz` (`ENCLOSURES`, menu order), both embedded. `parity.rs` checks each port against its Rust type: change a Rust type and its `.dvz` together. Elements, shapes and mounts carry a `part` (the declaration's name; the Rust types set the same names via `Net::part` and `Shape::of`, parity checks them); the app links the diagram, section, 3D view and editor through it. Angles are radians in the language, degrees in the Rust types (`port(id, values)` runs a port with a Rust type's values). Only the language places openings (drivers, vents, channel ends, or an `at` clause; `view … front DIR`), so the stack runs every design through it, built-ins through their ports. API: `analyze`, `build`, `drag`, `TEMPLATES`, `ENCLOSURES`, and `assist::{complete, signature, hover}` (editor services, byte offsets). `docs.rs` holds the docs of every built-in, keyword, clause, field and unit: add one with any new name (a test checks, and that documented function arguments match the built-ins'). The app still runs the Rust types. The frontend's highlighter (`app/src/lib/editor.ts`) copies its keyword lists: keep them in step.
- `crates/drevezak-wasm/`: wasm-bindgen bindings for the GUI. Stateless on purpose: `NetworkSpec` (string node names, "ground") in, plain objects of `Float64Array`s out, no class handles, so nothing leaks when solving on every slider move. TS types live in its `TS_TYPES` section. `evaluate(project)` and `drag(project, handle, x, y)` wrap the enclosure types, or the language when the project has a `source`; `drag` returns the values (the app merges them). `analyze(source)`, `enclosureTemplates()` (templates, then the ported built-in types), `complete(project, pos)`, `signatureHelp(source, pos)` and `hover(project, pos)` serve the editor; positions are UTF-16 offsets. `stackCabinets`, `stackField`, `stackResponse`, `roomAcoustics` serve the Stack tab (each design solved alone at one cabinet; `stackResponse` takes several points and removes the time of flight from phase and group delay). Built by `scripts/build-wasm.mjs` (`make wasm`) into `pkg/` (gitignored); Node, not sh, so it runs on Windows.
- `crates/drevezak-py/`: PyO3 0.30 bindings (builder API, integer nodes), built by maturin (root `pyproject.toml`) as `drevezak._solver`. For scripting and tests. Update `python/drevezak/_solver.pyi` with any API change.
- Both binding crates are thin: keep physics in core.
- `tests/test_prototypes.py`: rebuilds each prototype cabinet as a `Network` and compares every chart curve (rtol 1e-9; actual ~1e-13). `crates/drevezak-wasm/tests/`: Node test of WASM vs `fixture.json`, which `make_fixture.py` generates from the Python bindings (regenerate after physics changes).
- `app/`: the frontend. Svelte 5 runes, TypeScript, Vite, uPlot, three.js. `src/lib/`: project state (`state.svelte.ts`: undo stack, gestures as one step), solver wrapper, storage (Tauri dialog/fs or browser fallbacks). `src/components/`: one per panel; the frontend computes nothing acoustic. `EnclosureEditor.svelte` + `lib/editor.ts` (CodeMirror 6, loaded with `import()`) + `lib/enclosures.svelte.ts` (user types: the project's `sources`, format version 2, and the `enclosures.json` library). Stack tab: `lib/stack.ts` (the project's `stack`, format version 3; snapping, gaps, colour bands, mics), `Stack*.svelte`, `FieldMap.svelte`, `MicCharts.svelte`; the map and mics run on Web Workers (`lib/background.ts`: one worker per lane, latest call wins, main-thread fallback; `lib/stack.worker.ts`). `Charts.svelte` draws any list of chart specs (`lib/charts.ts`: the Cabinet tab's eight, the mics' three). `vite.config.ts`'s `privateDesigns` plugin builds the project files of `../drevezak-private` (or `$DREVEZAK_PRIVATE`) into a "Private designs…" menu: other people's plans, never in the repo. Needs Node 22 (`source ~/.nvm/nvm.sh && nvm use 22`).
- `app/src-tauri/`: the Tauri shell (no Rust commands: dialog and fs plugins only). Excluded from the Cargo workspace (own `Cargo.lock`, newer MSRV than the workspace's 1.85). `tauri.release.conf.json` adds the notices to installers; CI passes it.
- `Makefile`: `make gui` builds the release desktop binary (WASM, `npm ci` when the lockfile changed, `tauri build --no-bundle`); `make clean` removes build outputs, not `node_modules`; `make distclean` (`scripts/distclean.mjs`) also removes `node_modules`, maturin's `_solver` module in `python/drevezak/`, `__pycache__` and `.pytest_cache`. It must run on Windows too, where GNU make uses cmd.exe without sh.exe: every recipe line must be valid in both sh and cmd (no sh-only syntax; Node instead of rm or cp; `node -e` code in double quotes, without `$`). On Linux it puts nvm's newest Node 22 first on the PATH, since the system Node is 18.
- `scripts/notices.sh` (+ `about.toml`, `about.hbs`, `app/scripts/npm-notices.mjs`): third-party licence notices. The npm part lists exactly the packages in the bundle, from `dist/bundled-packages.json`, which a Vite plugin writes.
- `.github/workflows/`: `ci.yml` runs the checks below; `release.yml` builds unsigned Linux and Windows installers into a draft release on a `v*` tag; `pages.yml` deploys the web version to GitHub Pages after `ci` passes on `main` (built with `--base=./`, notices from `scripts/notices.sh web`).
- `prototypes/`: the numpy simulators (own `pyproject.toml`, package `simu_caissons`), the numerical reference. README: `prototypes/README.md`.
- `prototypes/legacy/`: the F1 InfraBass app plus the pre-cleanup flat modules it imports. Delete once F1 is ported into `simu_caissons`.
- `docs/`: `gui-v1.md` (GUI plan), `enclosure-language.md` (design of the enclosure description language, implemented in `drevezak-lang`), and build notes not tied to the code (`transparent-front.md`: infinity-mirror front).

Solver:
- Not pure LEM: chambers, branches and drivers are lumped; ducts and Par segments are exact ABCD two-ports; radiators are exact flanged pistons. Every element gets a flow unknown (MNA), so two-ports stay regular where B = 0 (half-wave ducts).
- SI everywhere except charts (dB, °, ms, mm, m/s). The charts' impedance is the whole network's: multiply by the cabinet count for one channel.
- Vent end corrections (cabinets crate): the duct gets only the inner end, `INNER_END` = 0.614·a (unflanged); the radiator, a flanged piston, already is the outer end. Tunings and port lengths use L + 0.614·a + (8/3π)·a. The prototypes add 1.46·a to the duct and count the outer end twice; `tests.rs` patches the duct lengths to compare with them.
- Checks after any change: `cargo fmt`, `cargo clippy --workspace --all-targets` and `cargo clippy -p drevezak-wasm --target wasm32-unknown-unknown`, `cargo test`; then `make wasm` + `node --test crates/drevezak-wasm/tests/*.test.mjs` (Node 22 no longer takes a directory), and `maturin develop --release` + `pytest` in a venv; for the app, `npm run check` + `npm run build` in `app/`, and `cargo clippy` in `app/src-tauri` if it changed. `.github/workflows/ci.yml` runs the same list. wasm-bindgen-cli must match the `wasm-bindgen` version in Cargo.lock. Code style: `rustfmt.toml` (120 columns).
- Regenerate fixtures from the Python venv: after a solver physics change, `crates/drevezak-wasm/tests/make_fixture.py`; after a prototype model change, `crates/drevezak-cabinets/tests/make_fixture.py`.
- To see the app: `npm run dev` in `app/`, then drive it headless with Playwright (Chromium is cached in `~/.cache/ms-playwright`). Under WSLg the Tauri window did not appear in testing (WebKitGTK, no access to `/dev/dri`): check the desktop shell on a real Linux or Windows desktop.

Prototypes (paths relative to `prototypes/`):
- Run: `poetry install`, then `poetry run x1-app | mirrored-app | mtb-app`, or `python -m simu_caissons.ui.<name>_app` from `prototypes/`. F1: `python3 legacy/f1_app.py`.
- `simu_caissons/acoustics.py` holds every shared physics block; `models/*.py` are pure (SI units, frozen dataclasses, no Qt); all Qt code is under `ui/`. Every model's `charts()` returns `acoustics.Charts` via `charts_from_flows`.
- Names: `models/x1.py` is Rog Mogale's real X1 layout; `models/mirrored.py` is the user's mirrored double X1 (reversed-horn centre chamber), not the X1; `models/mtb.py` is X1 physics in the MTB-246 layout. In `legacy/`, `x1_model.py` is the mirrored design and `x1true_*` the real X1.
- `prototypes/drivers.json` is user data written by the apps (package and legacy share it): never overwrite it in tests.
- No test suite of their own (`tests/` compares them to the solver). After a physics or UI refactor, check for regressions: dump `charts()` for every model × built-in driver × 1/2/4 cabinets before and after, and compare with `np.allclose(rtol=1e-12)`. For the UI, grab windows offscreen (`QT_QPA_PLATFORM=offscreen`, `QWidget.grab()`) and pixel-diff them.
