# Language guide

Everything drevezak's enclosure language does, by topic, with examples. For anyone writing or reading an enclosure file; the [reference](reference.md) lists every word on its own.

An enclosure file describes **one cabinet**: its parameters, its drawing and its acoustic network, in one text. The app turns it into sliders, a section, a 3D view, a network to solve, read-outs, warnings and handles, exactly as for the built-in types. Every built-in type is written in it too: **Start from… → Built-in: …** in the editor shows its source.

The language is safe to open from anyone: it reads no files, and every file finishes evaluating.

## A file

```dvz
drevezak 1

## A closed box. This doc comment is the type's description.
enclosure my_box "My box"

group "Box"
## Internal depth. This doc comment is the slider's help.
param depth "Depth" = 500 mm in 150..1200
```

- **The first line** is the language version, `drevezak 1`. **The second declaration** is `enclosure ID "Name"`.
- **A keyword at column 0 starts a declaration; indented lines continue it.** A broken declaration never spills into the next, so the rest of the preview keeps working while you type.
- **Declarations come in any order.** Each is evaluated when something needs it; a cycle is an error.
- **`##` is a doc comment**: it documents the next declaration, and shows as help text and on hover. **`#`** is a plain comment.
- **Names** are `snake_case`. The acoustic diagram labels elements by their names, `_` as spaces (`bottom_slot` → "bottom slot"), unless a `label "…"` clause gives one.

## Values and units

A number carries its unit, and values are SI inside: `764 mm` is 0.764.

| Dimension | Units |
|---|---|
| Length | `mm`, `cm`, `m` |
| Area | `cm2`, `m2` |
| Volume | `L`, `m3` |
| Frequency | `Hz`, `kHz` |
| Time | `ms`, `s` |
| Mass, pressure | `g`, `kg`, `Pa` |
| Plain numbers | `%` (0.01), `deg`, `rad`, none |

- **Dimensions are checked.** Adding a length to a volume is an error, located on the `+`. A bare `0` fits any dimension.
- **Angles are plain numbers, in radians.** Write `30 deg` for degrees; show one in degrees with `{a:deg}`.
- **`%` is a unit, not an operator**: `50 %` is 0.5. There is no modulo.
- **Other values**: whole numbers (counts), `true` and `false`, strings, points and vectors `(x, y)`, lists `[a, b]`, shapes, and the elements you declare.

## Parameters

```dvz
group "Slot"
## Length of the slot duct, from the front face.
param slot_l "Length" = 300 mm in 18 mm..depth - 50 mm step 1 mm
```

- **Parts**: name, label, default, range, and an optional step. The `##` comment is the help text.
- **`group "…"`** gathers every parameter after it, up to the next `group`, in a card of its own, in the left panel's **Parameters**.
- **The default's unit is the unit shown**: `150 L` gets a slider in litres. Bare numbers in the range take it: `in 200..1000` reads as millimetres after `= 500 mm`.
- **Counts**: a default and bounds written as whole numbers without a unit (`= 2 in 1..4`) make a count, rounded and at least 1.
- **Default steps** by unit: 1 mm, 0.5 L, 0.1 Hz, 0.1°, 1 %, 0.01 for plain numbers, 1 for counts.
- **Bounds can be expressions** of other parameters: `in 0 mm..length - 60 mm`. Sliders take their range from the bounds at the default values; handle drags stay within the bounds at the current ones. A value outside its bounds, say from an older project, gets a warning.

## Expressions

The syntax is close to Python's:

| Write | For |
|---|---|
| `+ - * / **` | Arithmetic; `**` is a power |
| `a < b`, `a <= x <= b` | Comparisons, which chain |
| `and`, `or`, `not` | Logic |
| `x if c else y` | A conditional |
| `slot(r, per=width)` | A call, arguments by position or by name |
| `p.x`, `baffle.length`, `list[0]` | Fields and indexing |
| `a..b` | The whole numbers from a up to b, b excluded: `1..4` is 1, 2, 3 |
| `[f(i) for i in 0..n]`, `[p for p in pts if p.y > 0]` | Lists built from a range or a list; at most 10 000 items |
| `all(p.x < depth for p in woofer.body)` | Any or all of a comprehension |
| `"{x}"`, `"{x:.1 Hz}"`, `"{a:+.1 deg}"` | Strings with values: format, precision, sign |

**Names:**
- `let NAME = EXPR` names a derived value.
- `fn NAME(a, b) = EXPR` names a helper function: `fn ratio(a, b) = a / b if b > 0 else 0`. It cannot call itself.

**Formats in strings.** `{x}` shows a value in its dimension's usual unit: mm with no decimals, litres (one decimal below 10 L), Hz and degrees with one, cm² with none. `{x:.2}` sets the decimals, `{x:.1 Hz}` the unit too, `{x:+.1}` shows the sign. Divide by a unit for a plain number: `{width / 1 mm:.0}`.

## The section

Coordinates: x and y in the drawing's plane, y up, in metres. z runs along the extrusion, from 0 to `extrusion`.

| Declaration | Does |
|---|---|
| `extrude EXPR` | The cabinet's extent across the drawing, available as `extrusion`. Areas become volumes by it. |
| `box RECT panels T` | The outer panels, of thickness T, around RECT, the inside. Vents opening through a face cut it. |
| `panels T` | The panel thickness, when there is no `box` |
| `panel PATH` | A panel drawn along a path |
| `wall [NAME =] PATH` | An inner wall; a named one can be marked by a warning |
| `text "…" at P [anchor (fx, fy)]` | A label; `anchor` says which point of the text sits at P, (0, 0) its top left |
| `view "…" [plan] [front DIR]` | The caption. `plan`: a view from above, which the 3D view stands up. `front`: where the cabinet's front is (see [Openings in a stack](#openings-in-a-stack)). |
| `bounds RECT` | What the drawing frames; by default every shape plus a margin |

**Shapes:**

| Function | Is |
|---|---|
| `rect(a, b)` | A rectangle from two opposite corners. Fields: `area`, `width`, `height`, `x0`, `y0`, `x1`, `y1`, `centre`, `points`. |
| `poly(a, b, c, …)` | A closed polygon. Fields: `area`, `points`. |
| `path(a, b, …)` | An open polyline: a wall or a panel. Fields: `length`, `start`, `end`, `points`, `at(t)`. |
| `segment(a, b)` | A straight segment. Fields: `length`, `dir`, `normal` (`dir` turned left), `start`, `end`, `at(t)`, the point a fraction t along. |
| `channel(points, heights=[…])` | A duct folded along a centre line, for a `line`: see [Lines](#lines). |
| `[s1, s2]` | A list of shapes is one shape: its area is the sum, each part is drawn. |

`mirror(value, x=c)` reflects points and shapes about the vertical line x = c (`y=c` for a horizontal one), and flips directions; `translate(value, by)` moves them.

**Air is coloured from the network**, not from the drawing: chambers on the cones' side are front air, on the magnets' side rear air, ducts and lines port air. A `fill "front" | "rear" | "port"` clause overrides it.

## The network

**Nodes** are where elements meet:
- every chamber is a node;
- `node NAME` declares a junction without volume;
- `air` is the outside air;
- `open`, as a driver's front or at a duct's, a `par`'s or a line's end, radiates into the room.

A name used as a node but never declared is an error, so a typo cannot become a silently closed end.

**Elements**:

| Declaration | Element | Values, unless clauses give them |
|---|---|---|
| `chamber NAME = SHAPE` | A lumped volume | `volume`: the shape's area × `extrusion`, less the displacement of the drivers whose rear is in it |
| `duct NAME from A to B = RECT` | A straight tube | `area` and `length` from the rectangle; or give `area S length L` |
| `par NAME from A to B area_from S1 area_to S2 length L` | A tapered tube | — |
| `branch NAME from A to B` | Resistance, mass and compliance in series | `resistance`, `mass`, `compliance`: a loss, or a passive radiator's membrane |
| `radiator NAME at NODE area S` | An opening radiating into half-space | `count`, `joined`; a second `at P` for its position |
| `driver NAME front A rear B` | The project's driver | `at`, `along`, `normal`, `count` |
| `vent NAME from NODE = slot(…)` | A ported opening | See [Vents](#vents) |
| `line NAME = A -> … -> B` | Tubes in series | See [Lines](#lines) |

**Explicit values win over derived ones.** A chamber can be drawn as a polygon yet take `volume 2 * back_each`: the drawing stays honest, the volume follows your formula.

A passive radiator, as a branch and a radiator:

```dvz
node pr_out
## The membrane: its mass and compliance as the air sees them.
branch membrane from cavity to pr_out
  mass mmp / sd_pr ** 2
  compliance cms * 1e-3 * (sd_pr / 1 m2) ** 2
  label "passive radiator"
radiator pr at pr_out area sd_pr
  at (depth + t, height * 0.25)
  label "passive radiator"
```

A branch's values take their acoustic dimension (Pa·s/m³, kg/m⁴, m³/Pa) or plain SI numbers: there are no units for those.

## Drivers

`driver` is the project's driver, in SI: `driver.sd`, `driver.fs`, `driver.cutout`, `driver.depth`, `driver.displacement`, and so on. A file has one driver model; a declaration places it:

```dvz
driver woofer front open rear cavity
  count drivers
  at baffle.at(50 %) normal (-1, 0)
```

- **`front`** is the node the cones push into (`open` to radiate outside); **`rear`** the magnet side.
- **`at`** is the mounting face's centre; a list of points places drivers at each.
- **`normal`** points from the cone to the magnet; **`along`** is the mounting face's direction, by default the normal turned a quarter turn.
- **`count`** drivers sit at each place, spread across the extrusion in 3D, wired in parallel.

It draws itself (basket, magnet, cone), adds its 3D mounts, and gives the fields `count`, `displacement` (of all of them), `centre`, `normal`, `along` and `body`, the four points that fit checks use.

## Vents

```dvz
vent port from cavity = slot(rect((slot_x, 0), (depth + t, slot_h)))
vent ports from box = round(tubes, count=ports)
```

- **`slot(RECT)`**: a slot across the whole extrusion. **`round(RECT, count=N)`**: N round tubes, spread across the extrusion; the rectangle's size across the duct is their diameter.
- **The rectangle is the whole duct, panel included.** Its side on the box's outer face is the mouth, and the duct runs inwards from it; `out=(1, 0)` says which way the mouth faces instead. A list of rectangles makes several ducts of one size.
- **`per=W`**: the slot is made of units of width W, one per driver (as the built-in X1's "width per driver"), joined across drivers and cabinets.
- **From a chamber**, a vent adds the duct, its radiating mouth, the vent loss in series and the chamber's leakage, both defined at the tuning. **From a bare node**, there is no leakage, and `volume V` gives the volume it tunes.
- **End corrections**: the duct gets the inner one, 0.614·a; the mouth, a flanged piston, is the outer one. The tuning counts both.
- **Clauses**: `tuned F` defines the losses at another frequency, `length L` overrides the duct's length, `volume V`, `label`.
- **Fields**: `.tuning`, `.area` (all ducts), `.area_one`, `.count`, `.length`, `.mass`, `.volume`, `.shape`.

`vent_length(volume, fb, area_one, count)` gives the length that tunes a volume, for volume-first files.

## Lines

A line is tubes in series, solved exactly, so its pipe resonances show:

```dvz
line pipe = cavity
  -> par(throat * w, mouth_h * w, half, label="taper")
  -> duct(mouth_h * w, half)
  -> open "mouth"
```

- **Segments**: `duct(area, length)`, `par(area_from, area_to, length)`, or `channel(points, heights=[…])`, one segment per leg. Each takes `label=`.
- **Ends**: `closed`, a chamber or node, or `open "name"`, a radiating mouth named for the charts.
- **`channel`** folds a duct along a centre line: each leg is a segment, its length the leg's centre-line length, its area its height × `extrusion`. It draws its own outline, mitred at the corners.
- **From a chamber**: the inner end correction at the throat (`inner_end false` leaves it out), and the leakage and line loss at the chamber's resonance with the line. **From a node**: no loss, unless `tuned F` gives the frequency to define it at.
- **Lines run on**: a line ending at a node where exactly one other line starts continues through it, so a shared mouth counts in both paths' lengths and tunings.
- **Fields**: `.tuning`, `.quarter_wave`, `.length` (its own segments), `.acoustic_length` (through what it runs on into, end corrections included).
- **Clauses**: `tuned`, `inner_end`, `joined false`, `at`, `shape` (what it draws besides its channels), `fill`, `label`.

A vent is the lumped case of a line. The two stay distinct: their tunings differ by about 1 %.

## Arrays of cabinets

A file describes one cabinet; the app builds the array of the **Cabinets** count. Every element becomes n in parallel: volumes and areas × n, drivers × n, branches n in parallel.

**Joined openings** are the exception: packed cabinets merge them into one opening of n times the area. A slot spanning the whole extrusion is joined by default; `joined true` on a radiator, or a line's `open` mouth, does the same.

Volumes, areas, read-outs and warnings are per cabinet. **Tunings are the array's**: a joined opening tunes lower as the array grows.

## Read-outs and warnings

```dvz
readout "Cone chamber" = "{cone.volume:L}, tuned {bottom_slot.tuning:Hz}"

warn slope.length < woofer.cutout + 40 mm: "Slope too short for the {woofer.cutout:mm} cutout"
  else off_slope: "Driver cutout runs off the slope"
```

- A **read-out** is a line under the views. The app adds the drive per cabinet.
- A **warning** shows its message when its condition holds. **`else`** lines are tried in order, only when the conditions before them are false. **`on NAME`** draws that wall or element in red.
- When a volume or a duct closes up, the solver floors it (0.1 L, 0.1 cm², 0.1 mm) and warns, unless one of your warnings already fired.

## Handles

```dvz
## Inner top corner of the slot duct: its length and height.
handle slot_corner at (slot_x, slot_h + t / 2) moves slot_l, slot_h

## Inner end of the port: its length, which sets the tuning.
handle port at (front + t - port_l, port_y + port_d / 2) along x moves front_volume, fb keeping gross_front
```

- **`at`**: where the red dot is, an expression of the parameters.
- **`along x`** or **`along y`**: it moves on one axis only.
- **`moves`**: the parameters a drag changes; **`keeping`**: expressions it holds constant. There must be as many moved parameters as free axes plus kept expressions.
- **How a drag is solved**: the handle follows the pointer while every kept expression keeps its value; drevezak solves for the moved parameters (Newton's method, at most 20 steps), then holds them within their bounds. If it does not converge, nothing moves.
- **Dimension-first handles** (a corner, a shelf) are direct. **Volume-first handles need `keeping`**: the bandpass port handle keeps the gross volume, so the box stays put while the tuning and the net volume change.

The `##` comment above a handle is its tooltip.

## Presets

```dvz
preset "Defaults"
preset "Small"
  depth = 400 mm, height = 540 mm, width = 540 mm
```

The first preset is the defaults. A preset lists only what differs from them. The Enclosure panel's **Preset** menu offers them.

## Openings in a stack

The [Stack tab](../stack/index.md) needs to know where each opening is in its cabinet. Most positions come from the drawing:

| Opening | Placed at |
|---|---|
| A cone | Its mount's centre |
| A driver's rear, when it radiates | Behind the cone by the driver's depth |
| A vent's mouth | The middle of its mouth face; each round tube on its own |
| A line's open end | The last point of its channel |

For an opening the drawing cannot place, add `at P` to the `duct`, `par`, `line` or `radiator`, or `at [P, …]` for several (the flow splits equally). z is then the middle of the extrusion. Without either, the stack puts the opening at the front's centre, and the Designs panel says so.

**`view … front DIR`** says where the cabinet's front is in the drawing, so the stack can turn the drawing into the cabinet's own frame:

| `front` | The drawing is | Front faces |
|---|---|---|
| `right` (default) | A side section | +x |
| `left` | A side section, seen from the other side | −x |
| `up` | Seen from above | +y |
| `down` | Seen from above | −y |
| `out` | Seen from the front | Towards you |

## Limits

Not in the language yet:
- stations along a line (`NAME[k]`), `spread`, a root solver (`solve`), functions as arguments;
- several driver models in one cabinet (a two-way, a coupled-cavity with two sizes);
- imports between files: a file stands alone.

`vent` and `line` are built into the app rather than written in the language.
