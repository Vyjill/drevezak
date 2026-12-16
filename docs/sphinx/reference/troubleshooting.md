# Troubleshooting

Messages you may meet, what they mean, and what to do. For anyone stuck; look up the message or the symptom.

## Warnings under the views

Warnings say the design cannot be built as drawn, or the simulation means little. The curves still show.

| Warning | Means | Do |
|---|---|---|
| Port … longer than its chamber is deep: it needs a bend | The port fits only with an elbow | Fine if you build the bend; or use fewer or smaller ports, or a higher tuning |
| Port …: too short to reach … | Even a port as short as the panel tunes too high | Smaller or fewer ports, a bigger box, or a higher tuning |
| Ports do not fit side by side across the width | Too many, or too wide, for the box | Fewer or smaller ports, or a wider box (proportions) |
| Baffle too short for the … cutout | The drivers do not fit on the front | Fewer drivers, a taller box, or a smaller driver |
| Box too shallow for the … driver depth | The magnet hits the back panel | A deeper box, or its proportions |
| A volume, area or length floored (0.1 L, 0.1 cm², 0.1 mm) | Something closed up to nothing | Undo, or move the handle back: the curves mean little |
| Value outside its range | An older project, or a typed value, is beyond the slider | Usually harmless; check the parameter |

Each type adds its own: see its page under [Enclosure types](../enclosures/index.md).

## Curves

**A spike or notch in the response, well above the bass.** A pipe resonance of a port or a line. It is real: drevezak solves ducts as tubes. A low-pass filter below it hides it, as the crossover would.

**Two snapshots look the same.** A snapshot is taken from the design at that moment: check its colour in the legend, and that the change you made was undone or redone as expected.

**The impedance does not change with the number of cabinets.** It is one cabinet's, as its amplifier channel sees it. See [The model](model.md#arrays-of-cabinets).

**Results differ from another simulator by a few percent.** Usually end corrections or losses. See [End corrections](model.md#end-corrections) and [Losses](model.md#losses); turn the losses off for a lossless comparison.

**Results differ a lot above 200 Hz.** The model leaves chamber standing waves, cone breakup and the voice coil's lossy inductance out. See [Limits](model.md#limits).

## Stack tab

**"The map failed: …".** The reason follows. The common one: a cabinet outside the room. Move it in, or the room around it.

**"The mics failed: …".** As for the map.

**A mic shows no curve.** It is outside the room: its name is listed, and it is left out until you move it in.

**A design's opening "at the front's centre".** The design's type does not say where that opening is. For your own types, add an `at` clause: see [Openings in a stack](../editor/language.md#openings-in-a-stack).

**The map is slow.** It draws coarse first, then fine when you stop. A room costs more as its size and the map's frequency grow; a smaller range or a lower frequency helps.

## Files

**"Project file version … is newer than this app".** The file was saved by a newer drevezak. Update the app.

**A type shows as "… (has errors)".** The project's copy of your enclosure's source has errors, perhaps from an older language. Open **Edit…** in the Enclosure panel and fix them.

**My drivers or enclosure types are gone.** In a browser, they live in the site's storage: clearing site data, a private window, or another browser profile shows none. On the desktop, check the data folder: see [Libraries](files.md#libraries).

## Enclosure editor

**Save is refused: the id is a built-in type's.** Change the word after `enclosure` on the second line.

**The preview is faded.** The code has errors: the preview keeps the last good build. Fix the first error listed: later ones often follow from it.

**"Expected `)`, found `,`" on a point.** Points are 2D, `(x, y)`: z comes from the extrusion.

**A dimension error on a `+`.** Both sides must have the same dimension: a bare number is not a length. Write `10 mm`, not `10`; the only exception is `0`.

**A handle does not move.** Its drag did not converge, or hit a bound. Check that it `moves` as many parameters as it has free axes plus `keeping` expressions.

## Debug options

The **debug** link, at the toolbar's right end, opens options for looking under the hood. Each is off, its box unchecked, in normal use. They are kept in this browser or app, not in projects. Esc or the link closes them.

| Option | Does |
|---|---|
| **Show generation times** | Under the link, each computation's last run time, then the median of its recent ones (ms): **Cabinet** (the Cabinet tab's solve), **Map, coarse** and **Map, fine**, **Mics**. The map and the mics are timed on their background thread. |
| **Show timing history** | A bar for each of a computation's last 60 runs, the newest at the right, scaled to the longest, whose time shows at the right. |
| **Disable coupling** | Solves each stack cabinet alone, with isolated half-space loads: see [Coupling](../stack/map.md#coupling). |

Run times are recorded only while one of the first two options is checked.

## Documentation

**The Documentation window is empty or says the docs were not built.** In a build from source, run `make docs` before `make web` or `make gui`. See [Install and run](../getting-started/install.md).
