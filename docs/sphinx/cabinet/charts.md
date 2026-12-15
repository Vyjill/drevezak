# Charts

What each of the Cabinet tab's eight charts shows, and how to zoom into one. For anyone reading a response.

All eight share the frequency axis, on a log scale, over the [frequency range](drive.md#frequency-range). Hover one: a crosshair follows on every chart, and each legend shows its curves' values at that frequency. Hover a chart's title for a one-line reminder of what it shows.

## The eight charts

| Chart | Shows | Read it for |
|---|---|---|
| **SPL at 1 m (dB)** | Sound pressure at 1 m in half-space, for the drive level set: **combined**, then each opening alone (cone, port, mouth…) | The response's shape and level. The openings add up as if they sat at one point. |
| **Acoustic power (dB, as SPL at 1 m)** | Power radiated by each opening, as the SPL it would give at 1 m in half-space | Where each opening does the work. **combined** is the sum of their powers: it ignores how their pressures add or cancel, which the SPL chart shows. |
| **Phase (°)** | Phase of the combined pressure, wrapped to ±180° | Phase turns: one full turn per resonance a signal passes through |
| **Group delay (ms)** | How late each frequency arrives, from the combined pressure | Bass that lags. Spikes at deep nulls are clipped. |
| **Impedance per channel (Ω)** | The impedance one cabinet's amplifier channel sees | Tunings (the dips between peaks of a vented box), the minimum the amplifier must drive |
| **Cone excursion (mm peak)** | Peak excursion of one driver's cone; the red line is the driver's Xmax | Where the cone runs out of travel, usually below the tuning |
| **Air velocity in the vents (m/s rms)** | Mean air speed in each vent; the line marks 17 m/s | Port noise and compression set in above about 17 m/s |
| **Max SPL (dB)** | The SPL at which the cone reaches Xmax (**Xmax limit**), and the SPL at the driver's rated power (**Thermal limit**) | The lower curve is what the cabinet can play, frequency by frequency |

Curves follow a fixed colour order: the combined curve first, then each opening, then [snapshots](compare.md) dashed in their own colours, and the 1 / 2 / 4 / 8-cabinet overlay in grays.

Notes:
- **SPL and power scale with the drive level**; excursion and air velocity too. Max SPL does not: it is the level each limit allows.
- **Phase and group delay** are those of the combined pressure, at 1 m, with no time of flight.
- **A type with one opening** (a sealed box) has a single SPL curve. **A type without vents** has an empty air-velocity chart.

## Full screen

Any chart opens over the main area: press the button in its corner, or double-click it. The controls on the left stay usable and the chart follows them live.

| Gesture | Does |
|---|---|
| Drag a box | Zooms to it; a drag along one axis zooms that axis only |
| Wheel | Zooms the frequency |
| {kbd}`Shift` + wheel | Zooms the level |
| Right drag | Pans |
| Double-click, or **Fit** | Shows everything |
| {kbd}`Esc`, or **Close** | Back to the eight charts |

A frequency zoom refits the level to the curves on screen. The zoom resets each time a chart opens.

The Stack tab's [mic charts](../stack/mics.md) work the same way.
