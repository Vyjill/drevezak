# Enclosure language: design

For whoever implements the enclosure language, or writes an enclosure in it. It covers:
- what an enclosure file contains;
- how it is evaluated;
- how the app and the bindings use it.

**Status:** a first slice is implemented (2026-12-14) in `crates/drevezak-lang`, with the app's enclosure editor: see [The first slice](#the-first-slice) for what works and where it differs from this design. The rest is still a proposal. The open decisions are listed at the end.

## Why

Today each enclosure type is Rust code in `drevezak-cabinets`: the `Enclosure` trait, with `schema`, `build` and `drag`. Adding or changing a type means rebuilding the app. With the language, an enclosure becomes a text file. The app can create, edit and preview it live, and people can share it.

## Goals

- **One file for everything:** parameters, geometry and acoustic network. Each acoustic element is declared once, with its shape. The solver values come from the shape unless the file gives them.
- **The same outputs as the `Enclosure` trait:** parameter schema, `NetworkSpec`, section, handles, read-outs, warnings. The frontend barely changes.
- **Every v1 type can be written in it.** Rewritten, each one reproduces `fixture.json` at today's tolerances. This is the acceptance test of the design.
- **Editor support while typing:** errors located, completion, hover docs, live values.
- **Safe to open someone else's file:** no I/O, and evaluation always terminates.

## Non-goals, for now

- **General-purpose programming:** no mutation, no recursion, no unbounded loops.
- **Imports between user files:** one file, plus the built-in prelude.
- **3D geometry:** the section stays 2D and is extruded along z, as in v1.
- **Physics written in the language:** tunings and the line resonance are built-ins written in Rust. The frontend computes nothing acoustic, and the language computes nothing that needs the solver's physics.

---

## A first look

A box vented by a slot along the floor, complete. It is the editor's "Slot-vented box" template, `crates/drevezak-lang/templates/slot.dvz`:

```
drevezak 1

## A box vented by a full-width slot along the floor.
enclosure slot_box "Slot-vented box"

view "Side section: back on the left, front on the right"

group "Box (internal)"
## Internal depth, back to front.
param depth "Depth" = 600 mm in 200..1200
## Internal height, floor to top panel.
param height "Height" = 700 mm in 200..1500
## Internal width. The slot spans all of it.
param width "Width" = 600 mm in 200..1500

group "Slot"
## Height of the slot along the floor.
param slot_h "Height" = 80 mm in 10..250
## Length of the slot duct, front panel included.
param slot_l "Length" = 350 mm in 20 mm..depth

group "Construction"
## Thickness of every panel.
param t "Panel thickness" = 18 mm in 9..40

extrude width
box rect((0, 0), (depth, height)) panels t

text "back" at (0, -30 mm)
text "front" at (depth, -30 mm) anchor (1, 0)

## Where the slot starts, inside the box.
let slot_x = depth + t - slot_l
## The front panel above the slot, where the driver sits.
let baffle = segment((depth + t, slot_h + t), (depth + t, height))
## The wall above the slot.
wall shelf = path((slot_x, slot_h + t / 2), (depth, slot_h + t / 2))

driver woofer front open rear cavity
  at baffle.at(50 %) normal (-1, 0)

## The box minus the slot and the wall above it.
chamber cavity = poly((0, 0), (slot_x, 0), (slot_x, slot_h + t), (depth, slot_h + t), (depth, height), (0, height))

vent port from cavity = slot(rect((slot_x, 0), (depth + t, slot_h)))

readout "Box" = "{cavity.volume} net, tuned {port.tuning}"
readout "Slot" = "{slot_h} × {width}, {slot_l} long"

warn cavity.volume <= 1 L on cavity: "The slot fills the box: make it bigger"
warn baffle.length < woofer.cutout + 10 mm: "Baffle too short for the {woofer.cutout} cutout"
warn depth + t < woofer.depth + 10 mm: "Box too shallow for the {woofer.depth} driver depth"

## Inner top corner of the slot duct: its length and height.
handle slot_corner at (slot_x, slot_h + t / 2) moves slot_l, slot_h
```

What the app gets from it:
- six sliders in three groups;
- the section: panels (the front one open where the slot passes), the wall above the slot, the box's air, the slot's air, the driver;
- a network: driver, chamber, leakage, vent loss, duct, two radiators;
- two read-outs (plus the drive), three possible warnings, and one drag handle.

---

## File layout

- **Header:** the first line, `drevezak 1`, is the language version. Then `enclosure ID "Name"`; its doc comment is the type's description.
- **Declarations come in any order.** A keyword at column 0 starts one; indented lines continue it. That makes error recovery simple: a broken declaration never spills into the next.
- **Comments:** `##` is a doc comment. It attaches to the next declaration, and shows as help text and on hover. `#` is a plain comment.
- **Names:** `snake_case` identifiers. The diagram's labels come from the names (`bottom_slot` → "bottom slot"), unless a `label "..."` clause gives one.

## Values, units and types

**Types:**
- numbers, each with a physical dimension;
- integers (counts);
- booleans and strings;
- points and vectors `(x, y)`;
- lists, and records `{a: 1, b: 2}`;
- shapes;
- nodes and elements.

**Units.** A literal carries its unit: `764 mm`, `150 L`, `32 Hz`, `30 deg`, `50 %`. Values are SI inside.

| Dimension | Units |
|---|---|
| Length | `mm`, `cm`, `m` |
| Area | `cm2`, `m2` |
| Volume | `L`, `m3` |
| Frequency | `Hz`, `kHz` |
| Time | `ms`, `s` |
| Angle, dimensionless | `deg`, `rad`, `%`, none |
| Mass, pressure | `g`, `kg`, `Pa` |

- **Dimensions are checked statically.** Adding a length to a volume is an error, located on the `+`. Built-ins declare their dimensions; a user function is checked at each call.
- **The unit you write is the unit shown.** A parameter whose default reads `150 L` gets a slider in litres.
- **`%` is a unit (0.01), not an operator.** The language has no modulo.

## Parameters

```
group "Slot"
## Length of the slot duct, from the front face.
param slot_l "Length" = 300 mm in 18 mm..depth - 50 mm step 1 mm
```

- **Parts:** name, label, default, range, optional step. The `##` comment is the help text.
- **`group "…"`** applies to every parameter after it, up to the next `group`.
- **Bare numbers in a range** take the unit of the default: `in 200..1000` reads as mm above.
- **Integers:** a parameter whose default and bounds are integer literals without a unit is a count (`param drivers "Drivers" = 2 in 1..4`). Counts are rounded and kept ≥ 1, as in v1.
- **Default steps:** mm 1, L 0.5, Hz 0.1, ° 0.1, % 1, cm² 1, plain numbers 0.01, counts 1.
- **Bounds can be expressions** of other parameters and constants: `in 0 mm..length - 60 mm`.
  - Sliders and drag handles both clamp to these bounds. This replaces v1, where a handle's clamps and its slider's range could differ.
  - A bound may not depend on its own parameter; cycles between bounds are errors.
  - Evaluation does not clamp. A value outside its bounds (say, a project saved with an older version of the file) gets a warning.

## Expressions

The syntax is Python-like:
- arithmetic `+ - * / **`; comparisons, which chain (`a <= x <= b`); `and`, `or`, `not`;
- conditionals: `x if c else y`;
- calls, with keyword arguments: `slot(r, per=width)`;
- field access `.x` and indexing `[i]`;
- comprehensions over finite ranges and lists: `[f(i) for i in 0..n]`, `all(p.y < h for p in pts)`;
- lambdas, only as arguments to built-ins: `solve(f => mismatch(f), 1 Hz..1 kHz)`;
- strings with formatted values: `"{x:mm}"` gives "764 mm", and `"{f:.2 Hz}"` sets the precision.

**Bindings:**
- `let NAME = EXPR` for a derived value;
- `fn NAME(a, b) = EXPR` for a helper function. Recursion is not allowed.

## Geometry and the section

- **Coordinates:** x and y in the section plane, y up, in metres. z runs along the extrusion, from 0 to `extrusion`.
- **`extrude EXPR`:** the cabinet's extent along z (v1's `Section.depth`). It is available as `extrusion`.
- **Shapes:**
  - `rect(p0, p1)`, `poly(p, …)` (closed), `path(p, …)` (open);
  - `segment(a, b)`, with `.length`, `.dir`, `.normal` and `.at(fraction)`;
  - `channel(points, heights=[…])`: a folded duct along a centre line (see Lines below);
  - `area(shape)`, `length(path)`, `mirror(shape, x=c)`, `translate(shape, v)`, `spread(n, width)` (z ranges).
- **Construction:**
  - `box SHAPE panels T`: the outer panels around the inside;
  - `panel PATH` and `wall [NAME =] PATH`: polylines of the panel thickness;
  - `text "…" at P [anchor …]`;
  - `view "…"`.
- **Air is drawn from the network.** Chambers and ducts draw their own shapes; their colour comes from the network:
  - on the cone side of the drivers: front air;
  - on the magnet side: rear air;
  - ducts and lines: port air.
- **Bounds are automatic:** every shape plus a margin. A `bounds` declaration overrides them.
- **3D works as in v1:** the section is extruded. Parts that do not span the whole extrusion (round ports) take `z` ranges. Drivers are spread evenly along z.

## The network

**Nodes:**
- chambers and line stations are nodes;
- `node NAME` declares a bare node;
- `air` is the ambient air (the solver's ground);
- `open`, as a driver's front or at the end of a line, is a node that radiates.

A name used as a node but never declared is an error. This guards against typos: a misspelled node would otherwise become a silent closed end.

**Primitives,** one per `ElementSpec` variant:

| Declaration | Element | Derived from the shape |
|---|---|---|
| `chamber NAME = SHAPE` | Chamber on node NAME | `volume` = area × `extrusion` |
| `duct NAME from A to B` | Duct | `area`, `length` from a straight channel |
| `par NAME from A to B` | Par segment | `areas`, `length` from a tapered channel |
| `branch NAME from A to B` | Branch: `resistance`, `mass`, `compliance` | — |
| `radiator NAME at NODE` | Radiator: `area`, `count`, `joined` | — |
| `driver NAME front A rear B` | Driver, drawing, 3D mount: `count`, `at P along U normal N` (the normal points to the magnets) | — |

- **Explicit values win over derived ones.** That is how the X1 example below reproduces the prototype's volume formula, with walls counted at half their thickness.
- **Modelling stays explicit.** Geometry alone cannot say whether a region is a lumped chamber, a duct or a Par segment, so the file says it.

### Composites (the prelude)

The prelude is written in the language itself. Hover and go-to-definition show its source, so nothing is hidden.

**`vent NAME from CHAMBER = slot(RECT[, per=W])` or `round(d=, count=, length=, z=)`**
- Adds the duct, the radiator, the vent loss in series, and the leakage on CHAMBER.
- Both losses are defined at the Helmholtz tuning, by Small's definitions, as in v1.
- End corrections follow v1: the inner end (0.614·a) on the duct; the outer end is the radiator. The tuning counts both.
- `per=W`: the slot is made of units of width W (v1's "width per driver"). The inner end correction uses one unit's area, as in v1.
- Fields: `.tuning`, `.area`, `.length`, `.mass`, `.mouth`.
- Option `tuned F` defines the losses at another frequency.

**`line NAME = START -> SEGMENT -> … -> END`**
- Segments in series: `duct(S, L)`, `par(S1, S2, L)`, or a `channel(…)`, which expands to one segment per leg.
- Stations are nodes: `NAME[0]` … `NAME.end`.
- START and END are each `closed`, an existing node, or `open "name"` (a radiating mouth).
- Starting from a chamber adds the inner end correction at the throat. It also adds the leakage and the line loss, at the chamber's resonance with the line (`.tuning`, from the `line_tuning` built-in, as the v1 folded horn does).
- A vent is the lumped case of a line. The two stay distinct on purpose: their tunings differ by about 1 %, and v1's vent losses are defined at the Helmholtz tuning.

**`channel(points, heights=[…])`**
- A duct folded along a centre line.
- Each leg is a segment: its length is the leg's centre-line length, its area its height × `extrusion`.
- Its outline is the centre line offset by ± height / 2, with mitred corners. This gives exactly the v1 folded horn's outline.

**Losses:** Ql and Qp come from the project. When the project turns a loss off, the composites leave it out.

### Drivers

- **One driver model per project,** as in v1. `driver` is its datasheet in SI: `.sd`, `.fs`, `.re`, `.cutout`, `.depth`, `.displacement`, …
- **A `driver NAME …` declaration places `count` of them.** It exposes:
  - `.displacement` (× count);
  - `.body`: the four points v1's fit checks use;
  - `.centre`.
- **It draws itself** (basket, magnet, cone) and adds the 3D mounts.

### Arrays of cabinets

**A file describes one cabinet.** For N cabinets (the drive settings), the app builds the array's network by putting N copies of every element in parallel, merged into one element:
- chamber volumes × N;
- duct and Par areas × N;
- branches: N in parallel (R / N, M / N, C × N);
- driver counts × N;
- radiators: count × N. `joined` radiators (full-width slots, mouths) are the exception: they become one opening of N times the area, because packed cabinets merge them. A slot spanning the whole extrusion is `joined` by default.

**Everything the file computes is per cabinet:** volumes, tunings, read-outs, warnings. The section shows one cabinet. The app adds the drive read-out.

**Change from v1, for joined openings only.**
- What changes: v1 defines the loss resistances, and shows the tunings, for the whole array. Here they are for one cabinet.
- Why they differ: the joined mouth's outer end correction grows with N.
- Effect on the tests: none on prototype parity, which runs without losses. The v1 vented-box loss test uses round ports, which are not joined, so it is unaffected.

## Read-outs and warnings

```
readout "Cone chamber" = "{cone.volume:L}, tuned {bottom_slot.tuning:Hz}"

warn slope.length < woofer.cutout + 40 mm: "Slope too short for the {woofer.cutout:mm} cutout"
  else off_slope: "Driver cutout runs off the slope"
```

- **Default formats:** mm, 0 decimals; L, 0 decimals, 1 below 10 L (as v1's `litres`); Hz and °, 1 decimal; cm², 0 decimals.
- **`else`:** a warning's `else` lines are checked only when the conditions before them are false. v1 uses this chaining, for example the slope that is too short, then the cutout that runs off it.
- **Warnings mark parts in the section.** A warning naming a wall or an element (`warn … on divider`) marks that part (v1's `warn` flag).

## Handles

```
## Where the shelf turns into the slope: shelf length and height.
handle shelf at shelf moves shelf_x, shelf_y

## Inner end of the port: its length, which sets the tuning.
handle port at (port_inner_x, port_y) along x moves volume, fb keeping gross
```

- **Parts:** the handle's position (an expression), its free axes (both, or `along x` / `along y`), the parameters it moves, and expressions it keeps constant.
- **Rule:** the number of parameters moved = the number of free axes + the number of `keeping` expressions.
- **How a drag is solved:**
  1. The unknowns are the moved parameters. The equations: the handle at the pointer on each free axis, and each kept expression at its value before the drag.
  2. Damped Newton, with a finite-difference Jacobian, at most 20 steps.
  3. Clamp to the parameter bounds.
- **Dimension-first handles are affine** (shelf, slot corner): one Newton step, exact.
- **Volume-first handles need the `keeping`.** v1's vented port handle keeps the gross volume, so the box does not move, and solves the net volume and fB; v1 did that with a hand-written fixed-point loop. Its corner handle moves the volume and both proportions, `keeping w`.
- **If Newton does not converge,** the parameters stay as they were before the drag.

## Presets

```
preset "Rog Mogale's drawing"
preset "Rog's box size: most output"
  shelf_y = 313 mm, shelf_x = 10 mm, top_h = 93 mm, top_l = 499 mm, bot_h = 75 mm, bot_l = 120 mm
```

The first preset is the defaults. A preset lists only the values that differ from the defaults.

---

## Evaluation

- **Order-independent.** Declarations form a dependency graph, evaluated in topological order. A cycle is an error, shown on every declaration in it.
- **Pure and total.** Termination is guaranteed by construction, so no step budget is needed:
  - no I/O and no recursion;
  - comprehensions only over finite ranges and lists, capped at 10 000 items;
  - the built-in solvers are bounded.
- **Errors stay local.** A failing declaration fails the ones that depend on it, and only those.
  - The section shows everything that evaluated.
  - The network needs every element: while one fails, the app keeps the last good network and its charts, and shows the error.
- **Floors are automatic.** The runtime floors the volumes, areas and lengths it hands to the solver (v1's 0.1 L, 0.1 cm², 0.1 mm), so a closed-up geometry still solves. The file's warnings say why. Files need no `.max(…)` everywhere.
- **Cost:** the 55-line slot template analyses in 0.13 ms, and analyses, builds and solves at 400 frequencies in 1.1 ms (WASM in Node, measured 2026-12-14). Solving the network stays the dominant cost, as in v1.

## Editor support

**One stateless WASM call, `analyze(source, cursor)`,** returns:
- **diagnostics:** span, severity, message;
- **completions at the cursor,** by context:
  - node names after `from`, `to`, `at`, `front` and `rear`;
  - fields after `.`;
  - units after a number;
  - parameters after `moves`;
- **hover:** the doc comment, the signature, the dimension, and the current value ("`slope.length` = 512 mm");
- **inlay values:** each `let` shows what it evaluates to, like a notebook;
- **an outline** (groups, parameters, elements) and **semantic tokens** for highlighting.

**Source map.** Every item built (shape, element, handle) carries the span of the declaration that made it:
- clicking a part in the section or the diagram jumps to its line;
- hovering a line highlights its part.

The editor itself is CodeMirror 6, loaded on demand (see `TODO_CLAUDE.md`, item 6). The language logic stays in Rust; the frontend only renders.

## Integration

- **Crate:** `drevezak-lang`, MIT-0, pure Rust: lexer, parser, checker, evaluator, prelude and built-ins.
  - It emits `drevezak-cabinets`' `Schema` and `Build`.
  - `drevezak-cabinets` keeps the output types and the physics helpers (`Net`, end corrections, tunings). The Rust enclosure types go once the ports pass their tests (open question below).
- **Built-in types:** `.dvz` files in `crates/drevezak-cabinets/enclosures/`, embedded with `include_str!`. "Duplicate and edit" in the app starts from one.
- **WASM:**
  - `evaluate(project)` and `drag(…)` take either a built-in id or `{ source }`;
  - `analyze(source, cursor)` is new.
  - Still stateless: the source is passed on every call. Parsing per call is cheap. A cache of parsed files, invisible to JS, can come later if profiling asks for it.
- **Python bindings:** `Enclosure.from_source(text).build(values, driver, drive, losses)`, for scripting and tests.
- **Project file:**
  - a user enclosure's source is stored inside the project, so the project stays self-contained (as the driver is);
  - the project format's `version` goes up;
  - user enclosures also live in a library in the app-data folder, as drivers do.

## Testing

- **Every v1 type is ported.** `tests.rs` and `fixture.json` run against the ported files, at the same tolerances.
- **Language tests:** parser recovery, dimension errors, cycles, caps, Newton drags against v1's hand-written ones.
- **Fuzzing the parser and the checker** (`cargo-fuzz`): they run on every keystroke, on any input.

---

## Examples

### X1 (excerpt)

The parts that test the design: the derived and explicit volumes, the slots made of driver-width units, the warnings and the handles. Some parameters and four of the eight warnings are left out.

```
drevezak 1

## Rog Mogale's X1 layout: a sloped dividing wall splits the box into a cone chamber
## and a magnet chamber, each vented by a full-width slot on the front.
enclosure x1 "X1 (parallel 6th-order bandpass, slot vents)"

view "Side section: back on the left, front on the right"

group "Box (internal)"
## Internal depth from the back wall to the front face.
param length "Depth, back to front" = 764 mm in 400..1200
## Internal width for each driver. Drivers side by side widen the box by this much each.
param width "Width per driver" = 570 mm in 480..800
## Drivers per cabinet, side by side on the slope, wired in parallel. 2 is the double X1.
param drivers "Drivers side by side" = 2 in 1..2
# … height, shelf_y, shelf_x, driver_pos, top_h, top_l, bot_h, bot_l, t

extrude width * drivers
box rect((0, 0), (length, height)) panels t

let shelf = (shelf_x, shelf_y)
let slope_end = (length - bot_l, bot_h + t / 2)        # on the bottom duct's top panel
let slope = segment(shelf, slope_end)
let duct_top = bot_h + t

## The dividing wall: the shelf, then the slope.
wall divider = path((0, shelf_y), shelf, slope_end)
wall path((length - top_l, height - top_h - t / 2), (length, height - top_h - t / 2))
wall path((slope_end.x, bot_h + t / 2), (length, bot_h + t / 2))
panel path((length + t / 2, bot_h), (length + t / 2, height - top_h))

driver woofer front cone rear magnet count drivers
  at slope.at(driver_pos) along slope.dir normal slope.normal

chamber cone = poly((0, 0), (slope_end.x, 0), slope_end, shelf, (0, shelf_y))
  label "cone chamber"
  volume (area(cone.shape) - t * divider.length / 2) * extrusion
chamber magnet = poly((0, height), (length, height), (length, duct_top), (slope_end.x, duct_top),
                      slope_end, shelf, (0, shelf_y))
  label "magnet chamber"
  volume (area(magnet.shape) - t * divider.length / 2 - (top_h + t) * top_l) * extrusion
         - woofer.displacement

vent top_slot from magnet = slot(rect((length - top_l, height - top_h), (length, height)), per=width)
vent bottom_slot from cone = slot(rect((slope_end.x, 0), (length, bot_h)), per=width)

readout "Cabinet (inside)" = "{length:mm} × {height:mm} × {extrusion:mm}"
readout "Slope" = "{atan2(-slope.dir.y, slope.dir.x):.1 deg} below horizontal, {slope.length:.1 cm}"
readout "Cone chamber" = "{cone.volume:L}, tuned {bottom_slot.tuning:Hz}"
readout "Magnet chamber" = "{magnet.volume:L}, tuned {top_slot.tuning:Hz}"

let along = driver_pos * slope.length
let margin = woofer.cutout / 2 + 20 mm
warn slope.length < woofer.cutout + 40 mm: "Slope too short for the {woofer.cutout:mm} cutout"
  else not (margin <= along <= slope.length - margin): "Driver cutout runs off the slope"
warn not all(t / 2 <= p.x <= length - t / 2 and p.y <= height - t / 2
             and not (p.x > length - top_l - t and p.y > height - top_h - 1.5 * t)
             for p in woofer.body) on divider:
  "Driver body hits the top panel, the front wall or the top slot duct"
warn cone.volume <= 0 or magnet.volume <= 0: "Negative volume"

## Where the shelf turns into the slope: shelf length and height.
handle shelf at shelf moves shelf_x, shelf_y
## Inner top corner of the bottom slot duct: duct length and slot height.
handle slope_end at slope_end moves bot_l, bot_h

preset "Rog Mogale's drawing"
preset "Rog's box size: most output"
  shelf_y = 313 mm, shelf_x = 10 mm, top_h = 93 mm, top_l = 499 mm, bot_h = 75 mm, bot_l = 120 mm
```

Compared with `x1.rs` (327 lines), the file holds the same model at about a third of the length. It has no `values()` / `from_values()` plumbing, no hand-written drag inverse, and no repeated group names.

### Folded rear-loaded horn (network part)

The line is a `channel` along the centre line: down the back, then forward along the floor. It reproduces v1's segment lengths and outline, and its tuning.

```
chamber cavity = poly((baffle, height), (0, height), (0, wall_top), (wall_front, wall_top),
                    (wall_front, shelf_top), (baffle, shelf_top))
  label "rear chamber"
  volume area(cavity.shape) * extrusion - woofer.displacement

## Down the back, then forward along the floor to the mouth under the baffle.
line horn = cavity -> channel([(back / 2, wall_top), (back / 2, mouth_h / 2), (depth, mouth_h / 2)],
                            heights=[back, mouth_h]) -> open "mouth"

driver woofer front open rear cavity
  at (depth - recess, shelf_top + driver_pos * (height - shelf_top)) along (0, 1) normal (-1, 0)

readout "Rear chamber" = "{cavity.volume:L}, tuned {horn.tuning:Hz} with the line"
```

### Paraflex, PH1-like layout (network only)

Two quarter-wave paths, one on each face of the cone, joining before one shared mouth. Every junction is a plain node: no new solver element is needed (checked on 2026-12-14, see `TODO_CLAUDE.md`, item 3).

```
## Main path: closed at its start, radiating at the mouth.
line main = closed -> duct(s1, l1) -> duct(s2, l2) -> duct(s3, l3) -> duct(s4, l4) -> open "mouth"
## Auxiliary path: closed at its start, rejoining the main path.
line aux = closed -> duct(s5, l5) -> duct(s6, l6) -> duct(s7, l7) -> main[3]

driver woofer front main[1] rear aux[2]
```

The station indices are illustrative. Match them against Hornresp's PH1 to PH4 when porting. With a folded section, each `duct(…)` becomes a `channel(…)` and the section draws itself.

---

## Grammar (sketch)

```
file      = "drevezak" INT NL "enclosure" IDENT STRING NL { decl }
decl      = { DOC NL } ( group | param | let | fn | build | element | handle | readout | warn | preset )
group     = "group" STRING
param     = "param" IDENT STRING "=" expr "in" expr ".." expr [ "step" expr ]
let       = "let" IDENT "=" expr
fn        = "fn" IDENT "(" [ IDENT { "," IDENT } ] ")" "=" expr
build     = "view" STRING | "extrude" expr | "box" expr "panels" expr | "panel" expr
          | "wall" [ IDENT "=" ] expr | "text" STRING "at" expr [ "anchor" expr ] | "bounds" expr
element   = KIND IDENT [ connection ] [ "=" expr ] { INDENT clause }
connection = "from" expr "to" expr | "at" expr | "front" expr "rear" expr
KIND      = "node" | "chamber" | "duct" | "par" | "branch" | "radiator" | "driver" | "vent" | "line"
clause    = WORD expr { WORD expr }                 (volume, area, count, label, at, along, normal, …)
handle    = "handle" IDENT "at" expr [ "along" ( "x" | "y" ) ] "moves" IDENT { "," IDENT }
            [ "keeping" expr { "," expr } ]
readout   = "readout" STRING "=" expr
warn      = "warn" expr [ "on" IDENT ] ":" expr { INDENT "else" expr ":" expr }
preset    = "preset" STRING [ INDENT IDENT "=" expr { "," IDENT "=" expr } ]
expr      = Python-like: literals with units, ( x, y ), [ … ], { k: v }, comprehensions,
            x if c else y, calls with keyword arguments, a -> b -> c (lines only), "{…}" strings
```

A keyword at column 0 always starts a new declaration; an indented line always continues one.

## Built-ins

| Area | Functions |
|---|---|
| Math | `sqrt cbrt sin cos tan atan2 hypot abs min max clamp round floor`, `pi` |
| Lists | `sum any all len`, ranges `a..b` |
| Shapes | `rect poly path segment channel area length mirror translate spread` |
| Acoustics | `helmholtz(volume, area, acoustic_length)`, `vent_length(volume, fb, area_one, count)`, `line_tuning(volume, segments)`, `sealed_resonance(volume)` (fc, Qtc), `inner_end(area)`, `outer_end(area)` |
| Solvers | `solve(f, lo..hi)` (bracketed root), bounded |
| Inputs | `driver` (datasheet, SI), `air` (ρ, c), `extrusion` |

The acoustic built-ins are thin wrappers over the existing Rust (`build.rs`, `rlh.rs`, `wedge.rs`), so the physics keeps one implementation.

## Decisions

| Decision | Why |
|---|---|
| A custom declarative language, parser in Rust | The editor features (live diagnostics, completion, hover, source map) need spans and error recovery under our control, and the domain is small. Starlark, Rhai and TOML plus expressions are compared in `TODO_CLAUDE.md`, items 4–6. |
| Each element declared with its shape; values derived, explicit values win | No repetition in the common case, and an exact match with the prototypes when needed. |
| Static dimension checking | Mixing mm with m, or cm² with m², is the most likely bug in this domain. The checker catches it before anything is drawn. |
| Order-independent declarations, column-0 keywords | Errors stay local; a half-typed declaration does not break the preview of the rest. |
| No recursion, bounded comprehensions | Termination by construction: safe to open shared files, no step budget to tune. |
| Physics as Rust built-ins | One implementation, already tested against the prototypes. |
| Handles solved by Newton over `moves` / `keeping` | One mechanism replaces every hand-written `drag()`, volume-first ones included. |
| A file describes one cabinet; the app builds arrays | Authors do not think about N. Packing physics (joined mouths) is one flag. |
| Air colours from the network | A shape cannot be declared on the wrong side of the cone. |
| Prelude composites written in the language | Users can read what `vent` and `line` do, and write their own. |

**Prior art, from memory, not checked:**
- **AkAbak's script language** describes loudspeaker networks as nodes and elements (enclosures, ducts, waveguides, radiators): the closest match for the network half, with no geometry.
- **OpenSCAD** is the reference for parametric geometry as code, with no acoustics.
- **Hornresp's input records** are parameters only, over fixed topologies.

## The first slice

What `crates/drevezak-lang` implements (2026-12-14): enough to write simple enclosures (sealed, vented, slot box) end to end, in the app's editor.

**In:**
- Lexer and parser with recovery per declaration; located diagnostics with suggestions ("did you mean `slot_h`?").
- Parameters, units, `let`, `fn`, expressions, comprehensions, strings with `{expr:format}`.
- `box`, `panel`, `wall`, `text`, `view`, `bounds`, `extrude`.
- Elements: `node`, `chamber`, `duct`, `branch`, `radiator`, `driver`, `vent`.
- Read-outs, warnings with `else` and `on`, handles (Newton), presets.
- Built-ins: the math, list and shape functions, plus `slot`, `round`, `helmholtz`, `vent_length`, `sealed_resonance`, `inner_end`, `outer_end`.
- Three templates: sealed box, vented box with round ports, slot-vented box.
- WASM: `analyze(source)`, `enclosureTemplates()`, and `evaluate` / `drag` on a project with a `source`.

**Not yet:**
- `par`, `line`, `channel`, `mirror`, `translate`, `spread`, `solve`, lambdas, `line_tuning`.
- The prelude: `vent` is built into the interpreter, not written in the language.
- Completions, hover, inlay values, outline, source map: `analyze` takes no cursor.
- The port of the built-in types (they stay Rust), the Python `from_source`, fuzzing.

**Where the slice differs from the design above:**

| Topic | In the slice |
|---|---|
| Dimension checks | At evaluation, not statically. Still located on the operator, and every declaration is evaluated by `analyze`, so every error shows. A literal `0` fits any dimension. |
| Vents | `slot(RECT)` or `round(RECT, count=N)`. The rectangle is the whole duct, panel included; the side lying on the box's outer face is the mouth, so the duct runs across that face. A round tube's diameter is the rectangle's size along the face. No `per=` yet. |
| Box panels | Drawn around the box rectangle, opened where a vent passes. Round tubes leave the panel between them, drawn behind in 3D. |
| Default chamber volume | Shape area × `extrusion`, minus the displacement of the drivers whose rear is that chamber. |
| Drivers | `count` drivers spread along z in 3D, drawn once in the section. `along` defaults to the normal turned a quarter turn. |
| `open` | Also allowed at a duct's end: the duct radiates there. |
| Branches | Resistance, mass and compliance accept plain SI numbers as well as values with their acoustic dimension. |
| Shown units | A value shows in its dimension's default unit (mm, L, cm², Hz). Angles are plain numbers: write `{a:deg}`. |
| Drive read-out | Added by the interpreter, as the Rust types do. |
| Sliders | Their range is the bounds at the defaults. Drags and the out-of-range warning use the bounds at the current values. |
| Names | `round` is both the math function and the vent shape, told apart by the argument. A declaration that fails to parse still declares its name, so its uses are not reported again. |
| Highlighting | A small tokenizer in the frontend, not tokens from Rust. It only colours, and the parser stays the reference; its keyword lists must follow the parser's. |

## Open questions

1. **Names:** the language's name and the file extension (`.dvz` above is a placeholder).
2. **Arrays:** accept per-cabinet losses and tunings for joined openings (above), or reproduce v1's array values?
3. **Rust types:** delete them after the port, or keep them as a reference for a while?
4. **Sliders and dynamic bounds:** should a slider's range move when the parameters in its bounds change? (Proposed: yes.)
5. **Several driver models in one enclosure** (a 2-way, a coupled-cavity with two sizes)? v1 has one per project; the language could take named driver slots later.
6. **Symmetry:** the wedge family merges mirrored halves by hand (volumes × 2). Proposed: keep it explicit, with `mirror` only drawing. Revisit if many types need it.

## Implementation plan

| # | Step | Done when |
|---|---|---|
| 1 | Lexer, parser with recovery, dimension checker, `analyze` (diagnostics, hover) | Fuzzed; errors located on every malformed sample |
| 2 | Evaluator, prelude, built-ins; the slot box above | It builds, solves and draws in tests |
| 3 | Port of X1 and the folded horn, then the classic types, then the wedge family | `fixture.json` and `tests.rs` pass against the files |
| 4 | WASM and app: evaluate from source, project format, Newton drags | The app runs on the ported files with no visible change |
| 5 | Editor (CodeMirror 6), live preview, source map | A new enclosure can be written in the app |
| 6 | Paraflex types in the language | Checked against Hornresp for one design |

Steps 1, 2, 4 and 5 are done in part (2026-12-14): see [The first slice](#the-first-slice).
