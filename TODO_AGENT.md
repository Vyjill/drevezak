# Development priorities

Use this backlog to choose the next task. Priorities and estimates are provisional. The [GUI decision log](docs/gui-v1.md) and [language design](docs/enclosure-language.md) track implementation history.

## P1 — Stack controls, exports and downloads

| Task | Scope | Estimate |
|---|---|---|
| Basic DSP | Gain, polarity and delay per cabinet. Validate a cardioid end to end with quarter-wavelength spacing and a quarter-period delay. | 1–2 days |
| Phase map | Use a cyclic colour scale at the selected frequency. Define the reference and handle a silent stack. | 1 day |
| EQ and amplifier channels | Peaking EQ, shelves, channel impedance and output limits. | 3–5 days |
| Open and save `.dvz` files | Import and export source directly in the enclosure editor. | Hours |
| Export results | CSV, FRD/ZMA and cabinet cut lists. | 1–3 days |
| Reduce download size | Measure the web assets, desktop binary and installers separately. | Hours |

### DSP and channels

Apply gain, polarity and delay to the drive in coupled mode and to opening flows in decoupled mode. Keep muted cabinets in the coupled solve. Store channel assignments in the stack document and migrate older projects. Compute maximum SPL at each mic from the first cabinet to reach its excursion or thermal limit after EQ.

If interactive EQ lags, reuse the matrix factorization to solve once per channel at 1 V. Combine the responses with the channel gains.

### Build size

The 3D views and editor already load on demand. Establish a fresh baseline before changing build settings.

- Test a separate Tauri release profile with LTO, one codegen unit, stripping, `panic = "abort"` and `opt-level = "s"`.
- Compare `wasm-opt -Oz` and a size-optimized Cargo profile. Benchmark a 500-frequency solve before and after. Include Binaryen in CI if adopted.

## P2 — Enclosures and language

### Make `.dvz` the sole source of built-in enclosures

Decided 2026-12-16. Both tabs now build through the language. Built-in handles and dragging still depend on Rust.

1. Capture regression fixtures while `parity.rs` can compare both implementations. Cover presets, geometry, warnings, drags and acoustic responses.
2. Migrate built-in handles and dragging to the language. Preserve saved projects whose `baffle_angle` is in degrees. The language uses radians.
3. Move remaining consumers, including reference generation, to the language. Remove the duplicate Rust enclosure implementations. Keep the Rust solver and shared model infrastructure.

### Models and tools

- Add PH1–PH4 as `.dvz` designs. Validate PH1's provisional dimensions against Hornresp or measurements. Draw loop-closing connections directly in the circuit diagram.
- Add conical and exponential segments where needed, stuffing losses and frequency-dependent duct friction.
- Extend the [language](docs/enclosure-language.md) with line stations, `spread`, `solve`, lambdas, `line_tuning` and a prelude. Add inlay values, outline, semantic tokens, Python `from_source` and fuzzing.

## P3 — Advanced simulation

### Crowds

Model outdoor scattering and indoor absorption. Draw people as green circles. Provide a small group, a random crowd and a group directly in front of the stack.

1. Save positions, sizes, preset and random seed in the stack document. Expose density, height, width and occupied area as live controls.
2. Outdoors, solve point scatterers and their ground images alongside the openings. Mask the circles on the map and draw people in the front view.
3. Indoors, start with extra modal damping from measured audience absorption. Consider room scattering later.

A thousand people add a thousand unknowns per frequency. Benchmark mic sweeps and consider grouping distant people.

### Rooms and ground

- Add octave-band wall absorption and open rooms using image sources for selected planes. Apply wall properties consistently to the field and the near images used for coupling.
- Model ground impedance from flow resistivity. Include spherical-wave corrections at grazing incidence and update the radiation matrix as well as the field.
- Compare shoebox rooms against pyroomacoustics and arrays against an independent simulator.

### Radiation and directivity

- Improve coupling between openings on different faces, currently treated as points.
- Quantify the infinite-flange approximation for finite faces. Compare a face-size taper with a boundary element reference.
- Subdivide large mouths automatically to capture directivity. A 0.6 m slot spans about 0.8 wavelengths at 450 Hz.

Check finite-baffle resistance against a reference case while preserving power conservation. Cabinet bodies currently cast no acoustic shadow. This matters most for rear and off-axis predictions at 150–450 Hz.

### Exploration and optimization

- Add parameter sweeps and optimization.
- Add third-octave power maps, mic snapshot overlays and sideways cabinet rotation.
- Explore polar plots, directivity versus frequency, impulse and step responses, and automatic delay alignment over a crossover band.

## P4 — Later

- Verify CI, licence notices, Linux and Windows installers, and the desktop app on both platforms.

- Expose diagnostics, completion, signatures and hover through a language server. Convert UTF-16 positions to byte offsets. Consider tree-sitter if Neovim's existing highlighting falls short.
- Visualize 3D standing waves with slices or isosurfaces. Animate cone and air motion.
- Export a field video synchronized to music. Precompute complex frequency responses on a grid and combine them with the music's short-time spectrum offline.
- Add desktop auto-update.
- Port F1 to `simu_caissons` before retiring `prototypes/legacy/`.

## Open decisions

- Which Paraflex variant comes first, and what Hornresp file or measurements can validate it?
- Which open-room geometry comes first, a stage with a back wall, a tent, or another layout?
