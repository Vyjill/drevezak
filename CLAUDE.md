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

drevezak: a loudspeaker-cabinet simulator in the spirit of Hornresp. Rust solver (done); GUI decided on 2026-12-14: Tauri v2 with a web frontend that runs the solver as WASM (not started). README.md has the overview and both APIs.

Layout:
- `crates/drevezak-core/`: the solver. Pure Rust, no bindings. Modules: `special` (Bessel via libm, Struve H1), `acoustics` (Air, ABCD two-ports, radiation), `driver`, `network` (elements + MNA solve), `charts` (display curves), `linalg` (dense complex LU).
- `crates/drevezak-wasm/`: wasm-bindgen bindings for the GUI. Stateless on purpose: `NetworkSpec` (string node names, "ground") in, plain objects of `Float64Array`s out, no class handles, so nothing leaks when solving on every slider move. TS types live in its `TS_TYPES` section. Built by `scripts/build-wasm.sh` into `pkg/` (gitignored).
- `crates/drevezak-py/`: PyO3 0.30 bindings (builder API, integer nodes), built by maturin (root `pyproject.toml`) as `drevezak._solver`. For scripting and tests. Update `python/drevezak/_solver.pyi` with any API change.
- Both binding crates are thin: keep physics in core.
- `tests/test_prototypes.py`: rebuilds each prototype cabinet as a `Network` and compares every chart curve (rtol 1e-9; actual ~1e-13). `crates/drevezak-wasm/tests/`: Node test of WASM vs `fixture.json`, which `make_fixture.py` generates from the Python bindings (regenerate after physics changes).
- `prototypes/`: the numpy simulators (own `pyproject.toml`, package `simu_caissons`), the numerical reference. README: `prototypes/README.md`.
- `prototypes/legacy/`: the F1 InfraBass app plus the pre-cleanup flat modules it imports. Delete once F1 is ported into `simu_caissons`.
- `docs/`: build notes not tied to the code (`transparent-front.md`: infinity-mirror front).

Solver:
- Not pure LEM: chambers, branches and drivers are lumped; ducts and Par segments are exact ABCD two-ports; radiators are exact flanged pistons. Every element gets a flow unknown (MNA), so two-ports stay regular where B = 0 (half-wave ducts).
- SI everywhere except charts (dB, °, ms, mm, m/s). The charts' impedance is the whole network's: multiply by the cabinet count for one channel.
- Checks after any change: `cargo fmt`, `cargo clippy --workspace --all-targets` and `cargo clippy -p drevezak-wasm --target wasm32-unknown-unknown`, `cargo test`; then `scripts/build-wasm.sh` + `node --test crates/drevezak-wasm/tests/`, and `maturin develop --release` + `pytest` in a Linux venv (the root `.venv/` is a dead Windows venv). wasm-bindgen-cli must match the `wasm-bindgen` version in Cargo.lock. Code style: `rustfmt.toml` (120 columns).

Prototypes (paths relative to `prototypes/`):
- Run: `poetry install`, then `poetry run x1-app | mirrored-app | mtb-app`, or `python -m simu_caissons.ui.<name>_app` from `prototypes/`. F1: `python3 legacy/f1_app.py`.
- `simu_caissons/acoustics.py` holds every shared physics block; `models/*.py` are pure (SI units, frozen dataclasses, no Qt); all Qt code is under `ui/`. Every model's `charts()` returns `acoustics.Charts` via `charts_from_flows`.
- Names: `models/x1.py` is Rog Mogale's real X1 layout; `models/mirrored.py` is the user's mirrored double X1 (reversed-horn centre chamber), not the X1; `models/mtb.py` is X1 physics in the MTB-246 layout. In `legacy/`, `x1_model.py` is the mirrored design and `x1true_*` the real X1.
- `prototypes/drivers.json` is user data written by the apps (package and legacy share it): never overwrite it in tests.
- No test suite of their own (`tests/` compares them to the solver). After a physics or UI refactor, check for regressions: dump `charts()` for every model × built-in driver × 1/2/4 cabinets before and after, and compare with `np.allclose(rtol=1e-12)`. For the UI, grab windows offscreen (`QT_QPA_PLATFORM=offscreen`, `QWidget.grab()`) and pixel-diff them.
