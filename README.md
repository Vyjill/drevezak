# drevezak

A loudspeaker-cabinet simulator in the spirit of Hornresp. This page is for anyone opening the repo: what the project aims at, where it stands, how to build and test the solver, and how to call it from JavaScript or Python.

## Status

| Part | Where | State |
|---|---|---|
| Solver | `crates/drevezak-core` (Rust) | Done. Matches the prototypes to ~1e-13. |
| WASM bindings, for the GUI | `crates/drevezak-wasm` | Done. ~1 ms per full solve at 500 frequencies. |
| Python bindings, for scripting and tests | `crates/drevezak-py`, package `drevezak` | Done. |
| GUI | Tauri v2 + web frontend, solver in WASM | Not started. |
| Prototypes | `prototypes/` (numpy, PySide6) | Numerical reference: `tests/` checks the solver against them. |

## Layout

```
crates/drevezak-core/   solver: elements, driver, network (MNA), charts; pure Rust
crates/drevezak-wasm/   wasm-bindgen bindings: stateless, NetworkSpec in, Float64Arrays out
crates/drevezak-py/     PyO3 bindings, built by maturin as drevezak._solver
python/drevezak/        the Python package (scripting, notebooks, tests)
scripts/build-wasm.sh   builds crates/drevezak-wasm/pkg, an ES module the frontend imports
tests/                  solver vs prototypes, every cabinet × driver × 1/2/4 cabinets
prototypes/             the numpy simulators: see prototypes/README.md
docs/                   build notes (transparent-front.md: infinity-mirror front)
```

## Build and test

Needs Rust ≥ 1.85, Python ≥ 3.10 and Node ≥ 18. Run everything from the repo root.

**Rust:**

```sh
cargo test                            # solver physics: closed forms, special functions
```

**WASM.** One-time setup: the wasm-bindgen CLI must be exactly the `wasm-bindgen` version in `Cargo.lock` (0.2.130 today).

```sh
rustup target add wasm32-unknown-unknown
cargo binstall wasm-bindgen-cli@0.2.130
```

Then:

```sh
scripts/build-wasm.sh
node --test crates/drevezak-wasm/tests/   # WASM vs native solver, errors, memory
```

**Python.** Use a Linux venv: the `.venv/` in the root is a Windows one and does not work here.

```sh
python -m venv venv && . venv/bin/activate
pip install maturin numpy scipy pytest
maturin develop --release             # builds and installs drevezak into the venv
pytest                                # solver vs prototypes (210 cases)
```

After changing Rust code, rebuild before testing (`scripts/build-wasm.sh`, `maturin develop --release`). After changing the physics, also regenerate the WASM reference: `python crates/drevezak-wasm/tests/make_fixture.py`.

## The network model

A cabinet is a network: nodes hold acoustic pressures, elements join them. Each element carries one flow (m³/s), in the direction given below.

| Element | Model | Flow |
|---|---|---|
| chamber (node, volume) | Lumped compliance V/(ρc²) | into the volume |
| branch (a, b, resistance, mass, compliance) | Lumped series R + jωM + 1/(jωC): leaks, lumped ports, passive radiators | a → b |
| duct (a, b, area, length) | Exact lossless tube | out of b |
| par (a, b, area at a, area at b, length) | Exact segment with area linear in length (Par horn, 2D wedge) | out of b |
| radiator (node, area, name, count) | `count` flanged pistons sharing `area`, half-space | out of the cabinet |
| driver (driver, front, rear, count) | Thiele-Small, `Le` as a plain inductor; `count` in parallel | into front |

- SI units, rms. Charts use dB (SPL at 1 m, half-space), °, ms, mm peak and m/s.
- Port end corrections are up to the caller: lengthen the duct (the prototypes use 1.46 × the equivalent radius of one slot).
- The impedance is the whole network's: multiply it by the cabinet count for one amplifier channel of an array.
- Limits: small-signal and lossless (add a branch for damping or leakage), no port compression, outlets summed as if at the same point.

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
