# drevezak

drevezak simulates loudspeaker cabinets, in the spirit of Hornresp: pick an enclosure type and a driver, shape the cabinet, and read its response. This manual is for anyone using the app. It explains every panel, what the charts mean, how to place cabinets together in the Stack tab, and how to write your own enclosure types.

| To… | Read |
|---|---|
| Open the app for the first time | [Run drevezak](getting-started/install.md), then [Your first design](getting-started/first-design.md) |
| Find your way around the window | [The window](getting-started/window.md) |
| Understand a chart, a read-out or a warning | [Charts](cabinet/charts.md), [Section, read-outs and warnings](cabinet/enclosure.md) |
| Compare designs | [Snapshots and the overlay](cabinet/compare.md) |
| Simulate several cabinets together, outdoors or in a room | [The Stack tab](stack/index.md) |
| Write your own enclosure type | [The enclosure editor](editor/index.md), then [the tutorial](editor/tutorial.md) |
| Look up a parameter of a built-in type | [Enclosure types](enclosures/index.md) |
| Know what is simulated, and what is not | [The model](reference/model.md) |
| See the formulas and the computations behind every chart | [The mathematics](math/index.md) |
| Find a keyboard shortcut | [Keyboard and mouse](reference/shortcuts.md) |

What drevezak is good at:
- **Bass cabinets.** The model is meant for subwoofers and bass bins, where cabinets are small against the wavelength. See [the model's limits](reference/model.md#limits).
- **Exploring.** Every slider, typed value and handle drag re-solves the cabinet at once; charts, diagram, section and 3D view follow live.
- **Exotic shapes.** Beyond sealed, vented and bandpass boxes, it ships folded horns, paraflex and X1-style designs, and lets you write any network of chambers, ducts and tapered segments in a small [description language](editor/language.md).

```{toctree}
:caption: Getting started
:maxdepth: 2
:hidden:

getting-started/install
getting-started/first-design
getting-started/window
```

```{toctree}
:caption: Cabinet tab
:maxdepth: 2
:hidden:

cabinet/enclosure
cabinet/driver
cabinet/drive
cabinet/views
cabinet/charts
cabinet/compare
```

```{toctree}
:caption: Stack tab
:maxdepth: 2
:hidden:

stack/index
stack/designs
stack/placing
stack/filters
stack/map
stack/room
stack/mics
```

```{toctree}
:caption: Your own enclosures
:maxdepth: 2
:hidden:

editor/index
editor/tutorial
editor/language
editor/reference
```

```{toctree}
:caption: Enclosure types
:maxdepth: 1
:hidden:

enclosures/index
enclosures/sealed
enclosures/vented
enclosures/bandpass4
enclosures/bandpass6
enclosures/rlh
enclosures/paraflex
enclosures/x1
enclosures/mirrored
enclosures/mtb
enclosures/f1
```

```{toctree}
:caption: The mathematics
:maxdepth: 2
:hidden:

math/index
math/cabinet
math/stack
```

```{toctree}
:caption: Reference
:maxdepth: 2
:hidden:

reference/model
reference/drivers
reference/files
reference/shortcuts
reference/troubleshooting
reference/glossary
reference/licence
```
