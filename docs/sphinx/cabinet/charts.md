# Charts

What each of the Cabinet tab's eight charts shows, and how to zoom into one. For anyone reading a response.

All eight share the frequency axis, on a log scale, over the [frequency range](drive.md#frequency-range). Hover one: a crosshair follows on every chart, and each legend shows its curves' values at that frequency. Hover a chart's title for a one-line reminder of what it shows.

## The eight charts

| Chart | Shows | Read it for |
|---|---|---|
| **SPL at 1 m (dB)** | Centred ground mic 10 m ahead, normalized to 1 m (+20 dB). **combined**, then each opening alone (cone, port, mouth…) | The response's shape and level. Path differences follow the actual opening positions. |
| **Acoustic power (dB, as SPL at 1 m)** | Power radiated by each opening, as the SPL it would give at 1 m in half-space | Where each opening does the work. **combined** is the sum of their powers: it ignores how their pressures add or cancel, which the SPL chart shows. |
| **Phase (°)** | Phase after removing travel time from the closest opening, wrapped to ±180° | Phase turns: one full turn per resonance a signal passes through |
| **Group delay (ms)** | How late each frequency arrives, from the combined pressure | Bass that lags. Spikes at deep nulls are clipped. |
| **First cabinet impedance (Ω)** | The first cabinet's amplifier load | Tunings (the dips between peaks of a vented box), the minimum the amplifier must drive |
| **Cone excursion (mm peak)** | Largest cone excursion across cabinets; the red line is the driver's Xmax | Where the cone runs out of travel, usually below the tuning |
| **Air velocity in the vents (m/s rms)** | Highest mean vent speed across cabinets; the line marks 17 m/s | Port noise and compression set in above about 17 m/s |
| **Max SPL (dB)** | The SPL at which the cone reaches Xmax (**Xmax limit**), and the SPL at the driver's rated power (**Thermal limit**) | The lower curve is what the cabinet can play, frequency by frequency |

Curves follow a fixed colour order: the combined curve first, then each opening, then [snapshots](compare.md) dashed in their own colours, and the 1 / 2 / 4 / 8-cabinet overlay in grays.

Notes:
- **SPL and power scale with the drive level**; excursion and air velocity too. Max SPL does not: it is the level each limit allows.
- **Phase and group delay** are those of the combined pressure, at 1 m, with no time of flight.
- **A type with one opening** (a sealed box) has a single SPL curve. **A type without vents** has an empty air-velocity chart.

## Smoothing

The SPL, power, phase and group delay charts, and the Stack tab's mic charts, have a smoothing menu in their header. One choice applies to all of them, and the app remembers it.

| Choice | Width | Use |
|---|---|---|
| **Unsmoothed** | — | The model's exact curves |
| **1/48 to 1/1 oct** | That fraction of an octave, at every frequency | 1/3 or 1/6 to compare with a smoothed measurement |
| **Psychoacoustic** | 1/3 octave below 100 Hz, narrowing to 1/6 above 1 kHz; peaks weigh more | Close to how the response sounds |
| **ERB** | The ear's bandwidth: about an octave at 50 Hz, 1/3 at 200 Hz | Heavy smoothing in the bass, as the ear resolves it |

These are REW's choices. What drevezak does where REW's documentation says nothing:
- **The window** is a Gaussian in log frequency, with the area of a rectangle of the chosen width.
- **Levels** (SPL, power) average the power (pressure squared), so a narrow dip fills in and a peak stays. Psychoacoustic takes a cubic mean of the pressure instead.
- **Phase** is unwrapped, then fitted with a straight line under the window, read at its centre. It keeps its turns: count them on the smoothed curve as on the raw one. Group delay follows from its slope.
- **At the ends** of the frequency range the window is cut short: the levels' mean is over what is left, and the phase's line keeps the trend.

Averaging the complex pressure instead, as some tools do, would cancel late sound, whose phase turns quickly with frequency: the turns of a horn's delayed path or of a room's reflections would go with it.

The other charts are never smoothed.

## Full screen

Any chart opens over the main area: press the button in its corner, or double-click it. The controls on the left stay usable and the chart follows them live.

| Gesture | Does |
|---|---|
| Drag a box | Zooms to it; a drag along one axis zooms that axis only |
| Wheel | Zooms the frequency |
| {kbd}`Shift` + wheel | Zooms the level |
| Right drag | Pans |
| Double-click, or **Fit** | Shows everything |
| **Save PNG** | Saves the chart as zoomed, with its title and legend |
| {kbd}`Esc`, or **Close** | Back to the eight charts |

A frequency zoom refits the level to the curves on screen. The zoom resets each time a chart opens.

The Stack tab's [mic charts](../stack/mics.md) work the same way.
