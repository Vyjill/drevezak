# Tutorial: a slot-vented box

The slot-vented template, read declaration by declaration, then changed three ways and saved. For anyone writing their first enclosure; about twenty minutes.

## 1. Open the template

1. Press **New…** in the Enclosure panel, top left.
2. In **Start from…**, choose **Slot-vented box**.

The whole file:

```{literalinclude} /../../crates/drevezak-lang/templates/slot.dvz
:language: dvz
:linenos:
```

## 2. Read it

**Header** (lines 1–4). `drevezak 1` is the language version. `##` lines are doc comments: the one before `enclosure` becomes the type's description. `slot_box` is the id, "Slot-vented box" the name in the menu.

**View** (line 6): the section's caption. Without `front`, the cabinet's front is on the right of the drawing.

**Parameters** (lines 8–24). Each `param` becomes a slider, in the group above it. `= 600 mm in 200..1200` is the default and the range: bare numbers in the range take the default's unit. A bound can be an expression: the slot is at most `depth` long. The `##` line above a parameter is its help text.

**Geometry** (lines 26–37). `extrude width` makes the section a box `width` deep into the page: every shape's area becomes a volume by it. `box … panels t` draws the outer panels around the inside rectangle. `text` places the labels. `let` names a value: `slot_x`, where the slot starts inside the box, and `baffle`, the segment of the front panel above the slot. `wall shelf` draws the wall that closes the slot's top.

**The driver** (lines 39–40). `front open`: the cone radiates outside. `rear cavity`: the magnet side is the chamber. `at baffle.at(50 %)` puts its mounting face half-way up the baffle; `normal (-1, 0)` points from the cone to the magnet, into the box.

**The chamber** (lines 42–43): the polygon of the box minus the slot. Its volume is its area × `width`, minus the driver's displacement, since the driver's rear is in it.

**The vent** (line 45). `slot(rect(…))` is the whole duct, panel included; its mouth is the side on the box's outer face. The vent adds the duct, its radiating mouth, the vent loss and the chamber's leakage. It knows its tuning: `port.tuning`.

**Read-outs and warnings** (lines 47–52). Strings show values in braces, in their natural unit: `{cavity.volume}` shows litres. A `warn` shows its message when its condition holds; `on cavity` marks the chamber in the section.

**The handle** (lines 54–55): a red dot at the slot's inner top corner. Dragging it solves for the two parameters it `moves`.

## 3. Name it

Change the second line's id and name, so it cannot be confused with the template:

```dvz
enclosure my_slot "My slot box"
```

The id is what a project stores; keep it short, lower case, with underscores.

## 4. Add a driver count

Let the box hold one or two drivers. Add a group and a count parameter before `group "Construction"`:

```dvz
group "Drivers"
## Drivers per cabinet, side by side across the width.
param drivers "Drivers" = 1 in 1..2
```

A default and bounds that are plain integers make a count: its slider steps by one. Then give the driver a `count`:

```dvz
driver woofer front open rear cavity
  count drivers
  at baffle.at(50 %) normal (-1, 0)
```

The drivers spread across the width in the 3D view; the network gets two drivers in parallel; the chamber loses the displacement of both.

## 5. Report the slot's area

Slot area against cone area is a rule of thumb for port noise. Add a read-out:

```dvz
readout "Port area" = "{port.area / 1 cm2:.0} cm², {100 * port.area / driver.sd:.0} % of one cone"
```

- `port.area` is the vent's total area; `driver.sd` the project driver's cone area.
- Dividing by `1 cm2` gives a plain number; `:.0` shows it without decimals.

And a warning that marks the slot in red:

```dvz
warn port.area < 0.15 * drivers * driver.sd on port: "Slot smaller than 15 % of the cone area: expect port noise"
```

Lower **Height** in the **Slot** group until the warning shows. Better still, check the **Air velocity in the vents** chart at full power: the rule of thumb only guesses at it.

## 6. Save and use it

1. Press **Save** ({kbd}`Ctrl+S`). The project switches to "My slot box", listed under **Yours** in the **Enclosure** menu.
2. Close the editor: the section, charts and handles now run your type.
3. In the Stack tab, place a few: the cone and the slot's mouth are where the file put them, with no extra work.

## Where next

- [Language guide](language.md): lines, tapered segments, passive radiators, mirrored halves, handles that keep a volume.
- The built-in types, as **Built-in: …** in **Start from…**: complete, tested examples of every feature.
