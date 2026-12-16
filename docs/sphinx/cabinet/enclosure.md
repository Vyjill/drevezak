# Section, read-outs and warnings

How to choose an enclosure type, set its parameters, shape it by its handles, and read what it reports. For anyone designing a cabinet in the Cabinet tab.

## Enclosure type

Pick it in the **Enclosure** card, at the top of the left panel's **General** group; its description shows under it. The built-in types come in two families:

| Family | Types | You set |
|---|---|---|
| Volume-first | Sealed, vented, 4th- and 6th-order bandpass | Net volumes and tunings, as in WinISD or Hornresp. drevezak derives the box's dimensions from adjustable proportions, so the section and the 3D view still show a real box. Ports are round. |
| Dimension-first | Folded rear-loaded horn, folded tapped horn, split-path paraflex, X1, mirrored double X1, MTB, F1 | Dimensions. Their shape defines them; volumes and tunings are read-outs. |

Your own types, written in the [enclosure editor](../editor/index.md), appear under **Yours** in the same menu.

The project keeps one set of values per type: switching to another type and back loses nothing. See [Enclosure types](../enclosures/index.md) for each type's parameters.

## Browsing designs

**Browse…**, next to the type ({kbd}`Ctrl+P`), opens every design in one window: a design is a type with its values, and sometimes its own driver.

```{figure} ../_static/screenshots/designs.png
:alt: The design browser: a tree of designs grouped by type on the left, the selected design's section, read-outs and SPL on the right.

The design browser, an X1 preset selected: its SPL is drawn against the current design's, dashed.
```

| Origin | Designs |
|---|---|
| Built-in | Each preset of each built-in type |
| Yours | Each preset of your own types |
| Private | Your private project files, in builds that have them |
| This project | The project's snapshots |

- **With the search empty**, designs show as a tree, grouped by type. **Group by** also offers origin, then type, and driver, then type. **Recent** lists the last designs you opened or added.
- **Type to search**: designs matching every word, in their name, type, driver or origin, best first, shown as "type › name". Letters may be skipped: "vntd" finds "Vented".
- **The preview** draws the design's section, its read-outs, and its SPL against the current design's (dashed).
- **Open**, {kbd}`Enter` or a double-click makes it the current design: its type, its values, and its own driver, drive and losses if it brings them. One {kbd}`Ctrl+Z` takes it back.
- **Keep the current driver and drive** opens a design with your driver instead of its own.
- **From a project file…** takes just the design of a saved project, leaving the rest of this project as it is.

The size next to each design is its outside width × height × depth, in mm.

## Parameters and presets

The left panel's **Parameters** group lists the type's parameters, one card per group of the type. Each parameter has:
- a **label**: hover it, or the **?** next to it, for what the parameter does;
- a **slider**, within the parameter's range;
- a **typed value**, in the unit shown (mm, L, Hz, %, °). Typed values are not held to the slider's range: stay within it unless you know what the type does beyond.

A slider drag, a typed value or a handle drag is one step for **Undo**.

**Preset**, in the Enclosure panel, sets every parameter of the type at once. Each type has at least one preset, its defaults. The menu shows the preset the values match, or "Custom values" once you change one.

## The section and its handles

The section draws one cabinet to scale, panels at their real thickness. Its caption says how it is drawn: most types as a side section, the mirrored double X1 as a front section, the MTB, the F1 and the paraflex seen from above.

| Colour | Is |
|---|---|
| Light blue | Air on the cone side of the drivers (front air) |
| Green | Air on the magnet side (rear air) |
| Orange | Air in ports, slots and lines |
| Wood | Panels |
| Gray | Inner walls |
| Red | A panel or wall a warning is about |
| Red and dark shapes | Drivers: basket, magnet, cone |

**Handles** are the red dots. Drag one to reshape the cabinet; hover it for what it moves. Some move along one axis only. A handle moves every parameter it controls at once, and keeps the cabinet consistent: dragging the end of the X1's slope also moves the bottom duct's inner corner. The parameters stay within their ranges.

**Hover a part** (a chamber, a port, a driver) to light up the elements that simulate it in the acoustic diagram, and the part in the 3D view. See [Linked views](views.md#linked-views).

## Read-outs and warnings

The row under the views reports the design, live:
- **Read-outs**: inside and outside sizes, net volumes, tunings, port and line lengths, and the drive per cabinet (volts, and watts into Re). Each type has its own; see [Enclosure types](../enclosures/index.md).
- **Warnings**, with a red **!**: things that make the cabinet impossible or unwise to build, such as a driver that does not fit its baffle, a port longer than the box is deep, or a volume closed up to nothing. The section draws the part concerned in red when it can.

Warnings never stop the simulation. Where a volume or area has closed up, the solver floors it (0.1 L, 0.1 cm², 0.1 mm) so that the network still solves, and a warning says why.

**"Cannot solve: …"** means the network itself has no solution. The charts then go blank, and the message names the problem. See [Troubleshooting](../reference/troubleshooting.md).
