# simu-caissons

Real-time simulators for X1-style 6th-order bandpass subwoofer cabinets. This page is for whoever runs the apps to explore a design, or changes the models: what each simulator models, how to run it, how to read the charts, and where the code lives.

These are the Python prototypes of drevezak (see `../README.md`). They stay as the numerical reference for the Rust solver: its results must match `charts()` here.

![X1 simulator](docs/img/x1.png)

## The three simulators

| Command | Cabinet | Driver | Handles on the section |
|---|---|---|---|
| `x1-app` | Rog Mogale's X1: a sloped baffle splits the box; cone chamber vents through a bottom slot, magnet chamber through a top slot. 1 or 2 drivers side by side. | any, from the library | shelf corner; lower end of the slope (= inner corner of the bottom duct) |
| `mirrored-app` | Mirrored double X1: two facing baffles, cones into a reversed-horn centre chamber, magnets in two vented back chambers. | LF18G401 only | top and bottom of the right baffle |
| `mtb-app` | X1 physics in the MTB-246 layout: cones into a V-shaped chamber that funnels into a centre slot; magnet chambers vent through outer slots. | any, from the library | back end of the baffle; top corner of the centre duct |

Every app has sliders for the geometry, a cabinet count for packed arrays (with an optional 1 / 2 / 4 / 8-cabinet overlay), and a read-out of volumes, tunings and fit warnings. The baffle (dividing wall in the X1) turns red when something does not fit.

Comparison curves on the SPL chart:
- `x1-app`: the mirrored design (1440 × 824 × 600 mm, LF18G401).
- `mtb-app`: the double X1 ("most output" preset, same driver) and the mirrored design.

| `mirrored-app` | `mtb-app` |
|---|---|
| ![Mirrored double X1](docs/img/mirrored.png) | ![MTB layout](docs/img/mtb.png) |

## Run

Needs Python 3.10–3.14 and a display (WSLg works). From this folder (`prototypes/`):

```sh
poetry install
poetry run x1-app            # or mirrored-app, mtb-app
```

Without Poetry: `pip install -e .`, or without installing, `python -m simu_caissons.ui.x1_app`.

The F1 InfraBass (4th-order bandpass, two drivers on facing baffles) is not ported to the package yet: `python3 legacy/f1_app.py`. See [Legacy scripts](#legacy-scripts).

## Reading the charts

All charts span 10–500 Hz. SPL, power and limits are for the whole array at the chosen voltage per cabinet.

| Chart | What it shows |
|---|---|
| SPL at 1 m | Combined output and each vent's contribution, half-space. Shaded: the 30–80 Hz band the read-out summarises (`x1-app`, `mtb-app`). |
| Acoustical power | Radiated power, expressed as the SPL it would give at 1 m in half-space. |
| Phase, group delay | Of the combined output. |
| Electrical impedance | As seen by one cabinet's amplifier channel. |
| Cone excursion | Peak. Dashed line: the driver's Xmax. |
| Air velocity | rms, in each vent. Dashed line: 17 m/s, a common rule of thumb for audible port noise. |
| Max SPL | "Xmax limit": SPL when the cone reaches Xmax. "Thermal limit": SPL at the driver's rated power. The lower of the two is the usable maximum. |

## Driver library

`x1-app` and `mtb-app` share a driver drop-down: 12 built-in drivers (manufacturer datasheets, except the box 15LB100-8W: a published measurement), plus your own.

- **New…** starts from the selected driver; **Edit…** on a built-in saves a copy named "(custom)". Built-ins never change.
- Values are entered as on a datasheet (Fs, Re, Le, Qes, Qms, Vas, Sd, Xmax, power, cutout, mounting depth, volume behind the baffle). The dialog shows the derived Mms, Bl, Cms, Rms, Qts, Vd and EBP to check against the datasheet.
- Saved drivers go to `prototypes/drivers.json`, rewritten on every change. The legacy scripts share it. Keep it under version control if it matters.

## How the model works

Each cabinet is an acoustic circuit solved at every frequency:

- The driver is a pressure source with its electrical and mechanical impedance (Thiele-Small, `Le` as a plain inductor). Identical drivers in parallel merge into one equivalent driver.
- Chambers are lumped compliances, except the mirrored centre chamber and the MTB cone chamber. Those are 2D wedges whose area changes linearly, solved exactly as Par (Bessel) horn segments.
- Vents are lossless tubes with an end correction of 1.46 × the equivalent radius of one slot, and radiate as a flanged circular piston of the same area.
- N packed cabinets are modelled as one cabinet N times wider or deeper. By symmetry no air crosses the shared panels, and joined slots radiate as one opening.

Limits to keep in mind:
- **Small-signal and lossless**: no box damping or leakage, no port compression or turbulence, no driver non-linearity or power compression. Real peaks are lower and broader.
- **Vents add as if they were at the same point**: path differences between vents, baffle step and room are ignored. This matters once the vent spacing nears a quarter wavelength, from roughly 150 Hz for a typical box.
- The X1 chambers are lumped, so their internal standing waves are not predicted.

## Code layout

```
simu_caissons/
├── acoustics.py        driver, acoustic elements (tubes, Par horns, ports, radiation),
│                       driver source, the Charts every model returns
├── drivers.py          datasheet specs, built-in drivers, drivers.json I/O
├── models/             one module per cabinet, pure functions, SI units
│   ├── x1.py           Rog Mogale X1 layout (+ presets)
│   ├── mirrored.py     mirrored double X1 (+ REFERENCE design used in comparisons)
│   └── mtb.py          MTB-246 layout (+ presets)
└── ui/                 PySide6 / pyqtgraph
    ├── common.py       chart grid, slider groups, section-view base, layout, run()
    ├── driver_widgets.py  driver drop-down and editor dialog
    └── x1_app.py, mirrored_app.py, mtb_app.py
```

Every model follows the same pipeline: `Geometry` + `Drive` + `Driver` → `volumes()` (net volumes and fit warnings) → `solve()` (volume velocities and current) → `charts()` (an `acoustics.Charts`, built by `charts_from_flows`) → `ChartGrid.update_charts()`.

To add a cabinet: write `models/<name>.py` following that pipeline, then `ui/<name>_app.py` with a `SectionView` subclass, a `SLIDERS` list and a `MainWindow` (copy the closest existing app), and register it under `[project.scripts]` in `pyproject.toml`.

## Legacy scripts

`legacy/` holds the F1 InfraBass simulator (`f1_model.py`, `f1_app.py`) and the pre-cleanup flat modules it still imports. Run the scripts from any folder: each one imports its neighbours.

| Legacy module | Package equivalent |
|---|---|
| `x1_model.py` | `models/mirrored.py` (the old name predates the real X1 model) |
| `x1true_model.py`, `x1true_app.py` | `models/x1.py`, `ui/x1_app.py` |
| `driver_library.py` | `drivers.py`, `ui/driver_widgets.py` |

Once F1 is ported to `models/f1.py` and `ui/f1_app.py`, delete `legacy/`. The other pre-cleanup scripts (`x1_app.py`, `mtbx1_*.py`, old screenshots) were removed: the package replaces them.
