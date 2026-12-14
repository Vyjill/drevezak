# drevezak

A loudspeaker-cabinet simulator in the spirit of Hornresp. This page is for anyone opening the repo: what the project aims at, where it stands, and where each part lives.

## Status

Prototype stage. The working simulators are Python/numpy scripts for a few subwoofer designs (X1, mirrored double X1, MTB layout, F1 InfraBass). They will be used to build the real simulator.

## Planned architecture

| Part | Language | Role |
|---|---|---|
| Solver | Rust | Frequency-domain acoustic network: driver (Thiele-Small), lumped chambers, distributed ducts and horns, radiation. |
| GUI | Python, PySide6 | Collects the design, calls the solver, draws the charts. |
| Prototypes | Python, numpy | Numerical reference: the Rust solver must reproduce their results. |

## Layout

```
prototypes/          current Python simulators: see prototypes/README.md
├── simu_caissons/   physics (acoustics.py), cabinet models, Qt apps
├── legacy/          F1 InfraBass and the flat modules it still imports
└── drivers.json     user driver library, written by the apps
docs/                build notes (transparent-front.md: infinity-mirror front)
```
