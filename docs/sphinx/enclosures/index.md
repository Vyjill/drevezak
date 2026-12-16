# Enclosure types

The eleven built-in enclosure types: what each is, and how to choose. For anyone picking a starting point; each type's page lists its parameters, presets, handles and network.

| Type | Family | Radiating | In short |
|---|---|---|---|
| [Sealed](sealed.md) | Volume-first | Cones | Compact, gentle 12 dB/octave roll-off, least group delay |
| [Vented](vented.md) | Volume-first | Cones and round ports | Deeper bass from the same box; the common subwoofer |
| [4th-order bandpass](bandpass4.md) | Volume-first | Front ports only | Sealed rear, vented front: output over a band |
| [6th-order bandpass](bandpass6.md) | Volume-first | Front and rear ports | Two vented chambers: a wider band |
| [Folded rear-loaded horn](rlh.md) | Dimension-first | Cone and mouth | Rear chamber loaded by a folded line |
| [Folded tapped horn](th.md) | Dimension-first | Mouth only | A horn closed at its throat, fed by both sides of the cone |
| [Split-path paraflex](paraflex.md) | Dimension-first | One shared mouth | Two quarter-wave paths, one from each side of the cone |
| [X1](x1.md) | Dimension-first | Two slots | Sloped wall: cone and magnet chambers, each with a full-width slot |
| [Mirrored double X1](mirrored.md) | Dimension-first | Mouth and two slots | Two tilted baffles around a reversed-horn centre chamber |
| [MTB](mtb.md) | Dimension-first | Centre slot and two outer slots | Baffles converging on a centre slot duct |
| [F1](f1.md) | Dimension-first | Front slot only | Tapered cone chamber, sealed magnet chambers |

## Volume-first and dimension-first

- **Volume-first** types take net volumes and tunings, as WinISD or Hornresp do. drevezak derives the box's dimensions from adjustable proportions (height and depth against width), so the section and the 3D view still show a buildable box. Their ports are round.
- **Dimension-first** types take dimensions: their shape is what defines them. Volumes, tunings and path lengths are read-outs.

## Choosing

- **Start simple.** A sealed and a vented box of the same driver, as two snapshots, show what a port buys.
- **Look at the driver's Qts.** Low-Qts drivers (about 0.2 to 0.35) suit vented boxes and bandpasses; higher ones suit sealed boxes and lines.
- **Mind the limits.** Horns and long lines rely on the model's exact tubes; in the Stack tab their mouths load each other as point sources, a rough model for large mouths packed together. See [The model](../reference/model.md).

## Your own types

Every built-in type is also written in the [enclosure language](../editor/language.md): choose it, press **Edit a copy…** in the Enclosure panel, change it and save it. It then appears under **Yours**. A new enclosure can also start from one, with **Start from… → Built-in: …**. See [The enclosure editor](../editor/index.md).

The built-in types the Cabinet tab runs are written in Rust; their language versions are checked against them, so both give the same results.

```{toctree}
:hidden:

sealed
vented
bandpass4
bandpass6
rlh
th
paraflex
x1
mirrored
mtb
f1
```
