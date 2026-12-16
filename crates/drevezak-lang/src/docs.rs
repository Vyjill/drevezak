//! What every built-in name means, for the editor's completions and hover: functions with
//! their arguments, declaration keywords, clauses and other words, units, inputs and fields.
//! Tests check that every name the language knows has an entry here.

use crate::ast::ElemKind;

/// An argument of a built-in function.
pub struct Arg {
    pub name: &'static str,
    pub doc: &'static str,
    /// May be left out.
    pub optional: bool,
}

/// A built-in function. `args` are positional, and can also be given by name (`per=W`).
pub struct Function {
    pub name: &'static str,
    pub args: &'static [Arg],
    /// Takes any number of items, or one list, in place of `args`.
    pub variadic: bool,
    pub doc: &'static str,
}

impl Function {
    /// Returns the arguments as the signature shows them: `rect`, `per=…`, `…` for more items.
    pub fn shown_args(&self) -> Vec<String> {
        let mut out: Vec<String> =
            self.args.iter().map(|a| if a.optional { format!("{}=…", a.name) } else { a.name.to_owned() }).collect();
        if self.variadic {
            out.push("…".to_owned());
        }
        out
    }

    /// Returns the signature, e.g. `slot(rect, per=…, out=…)`.
    pub fn signature(&self) -> String {
        format!("{}({})", self.name, self.shown_args().join(", "))
    }
}

const fn req(name: &'static str, doc: &'static str) -> Arg {
    Arg { name, doc, optional: false }
}

const fn opt(name: &'static str, doc: &'static str) -> Arg {
    Arg { name, doc, optional: true }
}

const fn func(name: &'static str, args: &'static [Arg], doc: &'static str) -> Function {
    Function { name, args, variadic: false, doc }
}

const fn many(name: &'static str, args: &'static [Arg], doc: &'static str) -> Function {
    Function { name, args, variadic: true, doc }
}

const X: &[Arg] = &[req("x", "A plain number.")];
const ANGLE: &[Arg] = &[req("x", "An angle, in radians: write `30 deg` for degrees.")];
const ITEMS: &[Arg] = &[req("a", "A number, or a list of them."), req("b", "Another number, of the same dimension.")];
const BOOLS: &[Arg] = &[req("a", "A truth value, or a list of them.")];
const SHAPE: &[Arg] = &[req("shape", "A shape.")];
const AREA: &[Arg] = &[req("area", "The opening's area.")];

/// Built-in functions. `round` has two entries: the number and the vent shape.
pub static FUNCTIONS: &[Function] = &[
    func(
        "sqrt",
        &[req("x", "A number; its dimension's exponents must be even.")],
        "Square root. Units follow: the root of an area is a length.",
    ),
    func(
        "cbrt",
        &[req("x", "A number; its dimension's exponents must divide by 3.")],
        "Cube root: the cube root of a volume is a length.",
    ),
    func("sin", ANGLE, "Sine of an angle in radians."),
    func("cos", ANGLE, "Cosine of an angle in radians."),
    func("tan", ANGLE, "Tangent of an angle in radians."),
    func(
        "atan2",
        &[req("y", "The vector's y."), req("x", "The vector's x, of the same dimension.")],
        "Angle of the vector (x, y) from the x axis, in radians, from −π to π. Show it in degrees with `{a:deg}`.",
    ),
    func(
        "hypot",
        &[req("y", "One side."), req("x", "The other side, of the same dimension.")],
        "√(x² + y²), in their dimension.",
    ),
    func("abs", &[req("x", "A number of any dimension.")], "Absolute value."),
    many("min", ITEMS, "Smallest of numbers of one dimension: `min(a, b)` or `min(list)`."),
    many(
        "max",
        ITEMS,
        "Largest of numbers of one dimension: `max(a, b)` or `max(list)`. `max(x, 0.1 L)` floors a value.",
    ),
    func(
        "clamp",
        &[
            req("x", "The value."),
            req("lo", "Lowest result, same dimension."),
            req("hi", "Highest result, same dimension."),
        ],
        "`x` kept between `lo` and `hi`.",
    ),
    func("round", X, "Nearest integer. With a rectangle, `round(rect, count=N)` is a vent of round tubes instead."),
    func(
        "round",
        &[
            req(
                "rect",
                "Each tube, as its rectangle in the section, panel included: its size across the duct is the diameter.",
            ),
            opt("count", "Tubes side by side along z; default 1."),
            opt(
                "out",
                "The way the mouth faces, along x or y, e.g. (1, 0); default: the box face the rectangle reaches.",
            ),
        ],
        "A vent of round tubes, for `vent NAME from CHAMBER = round(…)`. The tubes are spread evenly along z.",
    ),
    func("floor", X, "Largest integer not above `x`."),
    func("ceil", X, "Smallest integer not below `x`."),
    func("exp", X, "e to the power `x`."),
    func("log", X, "Natural logarithm."),
    many("sum", ITEMS, "Sum of numbers of one dimension: `sum(list)` or `sum(a, b, …)`. The sum of nothing is 0."),
    many("any", BOOLS, "True if any value is true: `any(p.y > h for p in pts)`."),
    many("all", BOOLS, "True if every value is true: `all(p.x < depth for p in woofer.body)`."),
    func("len", &[req("list", "A list or a string.")], "Number of items in a list, or of characters in a string."),
    func(
        "rect",
        &[req("a", "A corner."), req("b", "The opposite corner.")],
        "Rectangle from two opposite corners. Fields: `area`, `width`, `height`, `x0`, `y0`, `x1`, `y1`, `centre`, `points`.",
    ),
    many(
        "poly",
        &[req("a", "A point, or a list of points."), req("b", "The next point.")],
        "Closed polygon through at least three points. Fields: `area`, `points`.",
    ),
    many(
        "path",
        &[req("a", "A point, or a list of points."), req("b", "The next point.")],
        "Open polyline through at least two points: a wall or a panel. Fields: `length`, `start`, `end`, `points`, `at(t)`.",
    ),
    func(
        "segment",
        &[req("a", "Its start."), req("b", "Its end.")],
        "Straight segment. Fields: `length`, `dir` (unit vector a → b), `normal` (`dir` turned a quarter turn left), `start`, `end`, `at(t)` (the point a fraction `t` along).",
    ),
    func("area", SHAPE, "Area of a closed shape: a rectangle, a polygon, or a list of them."),
    func("length", SHAPE, "Length of a segment or a path."),
    func(
        "mirror",
        &[
            req("value", "A point, a direction, a shape, or a list of them."),
            opt("x", "Mirror about the vertical line x = this; default 0."),
            opt("y", "Mirror about the horizontal line y = this instead."),
        ],
        "Mirror image. Points and shapes are reflected about the line; a direction (a vector of plain numbers) has that component flipped; lists item by item. The wedge types describe the right half and mirror it.",
    ),
    func(
        "translate",
        &[req("value", "A point, a shape, or a list of them."), req("by", "The displacement, a vector of lengths.")],
        "Moved by `by`.",
    ),
    func(
        "duct",
        &[
            req("area", "Its cross-section, the whole array's share for one cabinet."),
            req("length", "Its length."),
            opt("label", "Its name in the acoustic diagram."),
        ],
        "A straight segment of a `line`: an exact lossless tube.",
    ),
    func(
        "par",
        &[
            req("from", "Area at its start."),
            req("to", "Area at its end."),
            req("length", "Its length."),
            opt("label", "Its name in the acoustic diagram."),
        ],
        "A tapered segment of a `line`: area linear along its length (a 2D wedge), solved exactly.",
    ),
    func(
        "channel",
        &[
            req("points", "The centre line, a list of at least two points."),
            req("heights", "The channel's height on each leg, one per leg."),
            opt("labels", "Each leg's name in the acoustic diagram."),
        ],
        "A duct folded along a centre line, for a `line`: one segment per leg, of area height × extrusion. It draws its own outline, mitred at the corners.",
    ),
    func(
        "slot",
        &[
            req("rect", "The duct as a rectangle in the section, panel included; or a list of same-size rectangles."),
            opt(
                "per",
                "Width of one unit along z, like the built-in types' \"width per driver\": the units of every driver and cabinet join into one opening.",
            ),
            opt(
                "out",
                "The way the mouth faces, along x or y, e.g. (0, -1); default: the box face the rectangle reaches.",
            ),
        ],
        "A slot vent spanning the extrusion, for `vent NAME from CHAMBER = slot(…)`. Its opening radiates as a rectangle, as high as the slot, joined with the other cabinets' along the extrusion.",
    ),
    func(
        "helmholtz",
        &[
            req("volume", "The box volume."),
            req("area", "The vent area."),
            req("length", "The vent's acoustic length, end corrections included."),
        ],
        "Helmholtz resonance c / 2π · √(S / (V L)).",
    ),
    func(
        "vent_length",
        &[
            req("volume", "The box volume."),
            req("fb", "The wanted tuning."),
            req("area_one", "Area of one vent."),
            opt("count", "Vents; default 1."),
        ],
        "Physical length of `count` vents of `area_one` each that tune `volume` to `fb`, with the built-in types' end corrections (inner 0.614·a, outer 8/3π·a).",
    ),
    func(
        "sealed_resonance",
        &[req("volume", "The sealed volume behind the driver.")],
        "The project driver's resonance in a sealed `volume`: a record with `fc` and `qtc`.",
    ),
    func("inner_end", AREA, "Unflanged end correction 0.614 · √(S/π): what a vent's inner end adds to its length."),
    func(
        "outer_end",
        &[
            req("area", "The opening's area."),
            opt("side", "A slot's height: the end correction of a rectangle `side` high and area / side long."),
        ],
        "Flanged end correction: what a radiating mouth adds to its length, for tunings. A circle's, 8/(3π) · √(S/π), or a rectangle's with `side`.",
    ),
];

/// Returns the entries for function `name`: two for `round`, else one or none.
pub fn functions(name: &str) -> impl Iterator<Item = &'static Function> {
    let name = name.to_owned();
    FUNCTIONS.iter().filter(move |f| f.name == name)
}

/// A keyword or word: how it is written, and what it does.
pub struct Word {
    pub word: &'static str,
    pub syntax: &'static str,
    pub doc: &'static str,
}

const fn word(word: &'static str, syntax: &'static str, doc: &'static str) -> Word {
    Word { word, syntax, doc }
}

/// The declaration keywords, at column 0.
pub static DECLARATIONS: &[Word] = &[
    word("drevezak", "drevezak 1", "The language version: the file's first line."),
    word(
        "enclosure",
        "enclosure ID \"Name\"",
        "The type's id (a project's `enclosure`) and its name in the menu. Its `##` comment is the type's description.",
    ),
    word(
        "view",
        "view \"Caption\" [plan] [front right | left | up | down | out]",
        "What the section shows. `plan`: a top view, whose 3D view stands the extrusion up. `front`: where the cabinet's front is in the section, which places its openings in a stack: right (the default) or left in a vertical section, up or down in a section seen from above, out (towards you) in a section seen from the front.",
    ),
    word("group", "group \"Title\"", "Groups the parameters after it, up to the next `group`, under a title."),
    word(
        "param",
        "param NAME \"Label\" = DEFAULT in LOW..HIGH [step STEP]",
        "A slider. The unit of the default is the unit shown; bare numbers in the range take it. Integers without a unit make a count. The `##` comment is its help.",
    ),
    word("let", "let NAME = EXPR", "A derived value, computed when used."),
    word("fn", "fn NAME(a, b) = EXPR", "A helper function. No recursion."),
    word(
        "extrude",
        "extrude EXPR",
        "The cabinet's extent along z, available as `extrusion`: areas of shapes become volumes by it.",
    ),
    word(
        "box",
        "box RECT panels T",
        "The outer panels of thickness T around RECT, the inside. Vents through a face open it.",
    ),
    word("panel", "panel PATH", "A panel, drawn as a polyline of the panel thickness."),
    word("panels", "panels T", "The thickness panels and walls are drawn with, when there is no `box`."),
    word(
        "wall",
        "wall [NAME =] PATH",
        "An inner wall, drawn as a polyline of the panel thickness. A named wall can be marked by a warning (`on NAME`).",
    ),
    word(
        "text",
        "text \"…\" at POINT [anchor (fx, fy)]",
        "A label in the section. `anchor`: the point of the text box put at POINT, (0, 0) its top left.",
    ),
    word("bounds", "bounds RECT", "The region the section frames; default: every shape plus a margin."),
    word("node", "node NAME", "A junction with no volume: lines and vents can start or end there."),
    word(
        "chamber",
        "chamber NAME = SHAPE [volume V] [label \"…\"] [fill \"front\"|\"rear\"]",
        "A lumped volume of air. Default volume: the shape's area × extrusion, less the displacement of the drivers whose rear is in it.",
    ),
    word(
        "duct",
        "duct NAME from A to B = RECT | area S length L",
        "A straight lossless tube between two nodes; `open` at an end radiates there.",
    ),
    word(
        "par",
        "par NAME from A to B area_from S1 area_to S2 length L",
        "A tapered segment between two nodes: area linear along its length, solved exactly.",
    ),
    word(
        "branch",
        "branch NAME from A to B [resistance R] [mass M] [compliance C]",
        "A lumped series R, M and C between two nodes: a loss, or a passive radiator's membrane.",
    ),
    word(
        "radiator",
        "radiator NAME at NODE area S [count N] [joined true]",
        "An opening radiating into half-space, as a flanged piston.",
    ),
    word(
        "driver",
        "driver NAME front NODE rear NODE [count N] at POINT [along U] normal N",
        "Places `count` of the project's driver at each point of `at`: cone on `front` (or `open`), magnet on `rear`. `normal` points to the magnet; `along` defaults to it turned a quarter turn.",
    ),
    word(
        "vent",
        "vent NAME from NODE = slot(…) | round(…) [tuned F] [length L] [volume V]",
        "A ported opening: duct, radiator, and the vent loss in series. From a chamber, also its leakage; both losses are defined at the tuning.",
    ),
    word(
        "line",
        "line NAME = START -> SEGMENT -> … -> END",
        "Segments in series (`duct`, `par`, `channel`). START and END are `closed`, a node, or `open \"name\"` (a radiating mouth). From a chamber: the inner end correction, its leakage and the line's loss, at the chamber's resonance with the line.",
    ),
    word(
        "handle",
        "handle NAME at POINT [along x|y] moves P1, P2 [keeping EXPR, …]",
        "A drag handle in the section: a drag solves for the parameters it moves, holding the `keeping` expressions.",
    ),
    word(
        "readout",
        "readout \"Label\" = \"text {expr:format}\"",
        "A line under the views. `{x:.1 Hz}` sets the precision and unit, `{a:+.1 deg}` shows the sign.",
    ),
    word(
        "warn",
        "warn COND [on NAME]: \"message\" [else COND: \"…\"]",
        "A warning shown when COND holds; `on NAME` draws that wall or element in red. `else` branches are tried in order.",
    ),
    word(
        "preset",
        "preset \"Name\" [p = VALUE, …]",
        "A named set of values; parameters not given keep their defaults. The first preset is the default.",
    ),
];

/// The `at` of an element with an open end.
const AT_OPENING: &str = "Where its open end is in the section, for the stack view.";

/// Clauses of the elements, by element keyword.
pub static CLAUSES: &[(&str, Word)] = &[
    ("node", word("label", "label \"…\"", "Its name in the acoustic diagram.")),
    ("chamber", word("volume", "volume V", "The net volume, in place of area × extrusion − displacement.")),
    ("chamber", word("label", "label \"…\"", "Its name in the acoustic diagram; default: the name, `_` as spaces.")),
    (
        "chamber",
        word(
            "fill",
            "fill \"front\" | \"rear\" | \"port\"",
            "Its colour in the section; default: from the drivers' side.",
        ),
    ),
    ("duct", word("area", "area S", "Its cross-section, in place of the shape's height × extrusion.")),
    ("duct", word("length", "length L", "Its length, in place of the shape's width.")),
    ("duct", word("at", "at POINT", AT_OPENING)),
    ("duct", word("label", "label \"…\"", "Its name in the acoustic diagram.")),
    ("duct", word("fill", "fill \"front\" | \"rear\" | \"port\"", "Its colour in the section; default: port air.")),
    ("par", word("area_from", "area_from S", "Its area at its `from` end.")),
    ("par", word("area_to", "area_to S", "Its area at its `to` end.")),
    ("par", word("length", "length L", "Its length.")),
    ("par", word("at", "at POINT", AT_OPENING)),
    ("par", word("label", "label \"…\"", "Its name in the acoustic diagram.")),
    ("branch", word("resistance", "resistance R", "Acoustic resistance, Pa·s/m³.")),
    ("branch", word("mass", "mass M", "Acoustic mass, kg/m⁴.")),
    ("branch", word("compliance", "compliance C", "Acoustic compliance, m³/Pa: makes the branch a membrane.")),
    ("branch", word("label", "label \"…\"", "Its name in the acoustic diagram.")),
    ("radiator", word("area", "area S", "The opening's total area.")),
    ("radiator", word("count", "count N", "Separate openings sharing the area.")),
    (
        "radiator",
        word(
            "joined",
            "joined true",
            "The openings of packed cabinets merge into one. Each spans the extrusion: a rectangle, its area over the extrusion high.",
        ),
    ),
    (
        "radiator",
        word(
            "at",
            "at POINT | [POINT, …]",
            "Where its openings are in the section, for the stack view; the flow splits equally between the points.",
        ),
    ),
    ("radiator", word("label", "label \"…\"", "Its name in the acoustic diagram and the charts.")),
    (
        "driver",
        word(
            "at",
            "at POINT | [POINT, …]",
            "Where the mounting face's centre is; a list places them at several points.",
        ),
    ),
    (
        "driver",
        word(
            "normal",
            "normal N | [N, …]",
            "Unit vector from the cone to the magnet, one for all places or one per place.",
        ),
    ),
    (
        "driver",
        word(
            "along",
            "along U | [U, …]",
            "The mounting face's direction in the section; default: `normal` turned a quarter turn.",
        ),
    ),
    ("driver", word("count", "count N", "Drivers at each place, spread along z, wired in parallel.")),
    ("driver", word("label", "label \"…\"", "Its name in the acoustic diagram.")),
    ("vent", word("tuned", "tuned F", "The frequency its losses are defined at, in place of its tuning.")),
    ("vent", word("length", "length L", "The duct's length, in place of the rectangle's extent across the box face.")),
    ("vent", word("volume", "volume V", "The volume it tunes with; needed when it starts at a node.")),
    ("vent", word("label", "label \"…\"", "Its name in the acoustic diagram and the charts.")),
    ("line", word("tuned", "tuned F", "The frequency its loss is defined at: gives a line from a node a loss.")),
    ("line", word("inner_end", "inner_end false", "Leaves out the inner end correction at a chamber's throat.")),
    (
        "line",
        word(
            "joined",
            "joined false",
            "The mouths of packed cabinets stay separate openings, each a circle. Joined (the default), the mouth spans the extrusion: a rectangle, its area over the extrusion high.",
        ),
    ),
    (
        "line",
        word(
            "at",
            "at POINT",
            "Where its open end is in the section, for the stack view; default: a channel's last point.",
        ),
    ),
    (
        "line",
        word("shape", "shape SHAPE | [SHAPE, …]", "What it draws in the section, besides its channels' outlines."),
    ),
    ("line", word("fill", "fill \"front\" | \"rear\" | \"port\"", "Its colour in the section; default: port air.")),
    ("line", word("label", "label \"…\"", "Its name in the acoustic diagram.")),
];

/// Returns the doc of clause `word` of an element of kind `kind`.
pub fn clause(kind: ElemKind, word: &str) -> Option<&'static Word> {
    CLAUSES.iter().find(|(k, w)| *k == kind.keyword() && w.word == word).map(|(_, w)| w)
}

/// The other words: connections, declaration parts, expression keywords.
pub static WORDS: &[Word] = &[
    word("from", "from NODE", "The node it starts at."),
    word("to", "to NODE", "The node it ends at."),
    word(
        "front",
        "front NODE | open",
        "The node the cones push into; `open` radiates into the room. After `view`: where the cabinet's front is in the section.",
    ),
    word("rear", "rear NODE", "The node behind the cones, on the magnet side."),
    word("at", "at …", "Where: a radiator's node, a driver's or a handle's point, a text's position."),
    word(
        "open",
        "open | open \"name\"",
        "Radiates into half-space: a driver's front, a duct's end, a line's mouth (named for the charts).",
    ),
    word("closed", "closed", "A line's closed end."),
    word("air", "air", "The ambient air: the solver's ground."),
    word("in", "in LOW..HIGH | for x in LIST", "A parameter's range, or what a comprehension runs over."),
    word("step", "step STEP", "The slider step; default by unit: 1 mm, 0.5 L, 0.1 Hz, 0.1°, 1 %, 0.01."),
    word("panels", "panels T", "The panel thickness."),
    word("plan", "plan", "A top view: the 3D view stands the extrusion up."),
    word("right", "front right", "The cabinet's front faces +x, y is up: a side section. The default."),
    word("left", "front left", "The cabinet's front faces −x, y is up: a side section seen from the other side."),
    word("up", "front up", "The cabinet's front faces +y in a section seen from above: z is up."),
    word("down", "front down", "The cabinet's front faces −y in a section seen from above: z is up."),
    word("out", "front out", "The cabinet's front faces you, y is up: a section seen from the front."),
    word(
        "anchor",
        "anchor (fx, fy)",
        "The point of the text box put at the position, (0, 0) its top left, (0.5, 1) its bottom middle.",
    ),
    word("along", "along x | along y", "A handle that moves along one axis only."),
    word("moves", "moves P1, P2", "The parameters a drag changes: one per free direction."),
    word(
        "keeping",
        "keeping EXPR, …",
        "Expressions a drag holds constant, for handles that move more parameters than directions.",
    ),
    word("on", "on NAME", "The wall or element a warning draws in red."),
    word("else", "x if c else y | warn … else …", "The other branch."),
    word("if", "x if c else y | [x for v in l if c]", "A conditional, or a comprehension's filter."),
    word("for", "[x for v in LIST]", "A comprehension: one item per element of the list or range."),
    word("and", "a and b", "True if both are."),
    word("or", "a or b", "True if either is."),
    word("not", "not a", "True if `a` is false."),
    word("true", "true", "Truth value."),
    word("false", "false", "Truth value."),
];

/// The inputs every file can read.
pub static INPUTS: &[Word] = &[
    word("pi", "pi", "π."),
    word(
        "driver",
        "driver",
        "The project's driver, in SI: `driver.sd`, `driver.fs`, `driver.cutout`, `driver.displacement`, …",
    ),
    word("air", "air", "The air: `air.rho` (density) and `air.c` (speed of sound)."),
    word("extrusion", "extrusion", "The cabinet's extent along z, from `extrude`."),
];

/// Fields of `driver`.
pub static DRIVER_FIELDS: &[(&str, &str)] = &[
    ("name", "Its name."),
    ("fs", "Free-air resonance."),
    ("re", "Voice-coil DC resistance, Ω."),
    ("le", "Voice-coil inductance, H."),
    ("qes", "Electrical Q."),
    ("qms", "Mechanical Q."),
    ("qts", "Total Q."),
    ("vas", "Equivalent compliance volume."),
    ("sd", "Cone area."),
    ("xmax", "Peak linear excursion."),
    ("pe", "Rated power, W."),
    ("cutout", "Baffle cutout diameter."),
    ("depth", "Mounting depth."),
    ("displacement", "Volume the driver takes inside the box."),
];

/// Fields of `air`.
pub static AIR_FIELDS: &[(&str, &str)] = &[("rho", "Density."), ("c", "Speed of sound.")];

/// Fields of the elements, by element keyword.
pub static ELEMENT_FIELDS: &[(&str, &str, &str)] = &[
    ("chamber", "volume", "Its net volume, per cabinet."),
    ("chamber", "shape", "Its shape."),
    ("chamber", "area", "Its shape's area."),
    ("duct", "area", "Its cross-section."),
    ("duct", "length", "Its length."),
    ("duct", "shape", "Its shape."),
    ("par", "area_from", "Its area at its `from` end."),
    ("par", "area_to", "Its area at its `to` end."),
    ("par", "length", "Its length."),
    ("branch", "resistance", "Its acoustic resistance."),
    ("branch", "mass", "Its acoustic mass."),
    ("branch", "compliance", "Its acoustic compliance."),
    ("radiator", "area", "Its total area."),
    ("radiator", "count", "Its openings."),
    ("driver", "count", "Drivers, over every place."),
    ("driver", "centre", "The mounting face's centre, at the first place."),
    ("driver", "normal", "Unit vector to the magnet, at the first place."),
    ("driver", "along", "The mounting face's direction, at the first place."),
    ("driver", "displacement", "Volume all of them take inside the box."),
    ("driver", "cutout", "Baffle cutout diameter."),
    ("driver", "depth", "Mounting depth."),
    ("driver", "body", "The four points the fit checks use (face and magnet corners), at the first place."),
    ("vent", "tuning", "Helmholtz tuning with its volume, for the whole array, end corrections included."),
    ("vent", "area", "Total area of its openings, per cabinet."),
    ("vent", "area_one", "Area of one duct (or one unit of `per`)."),
    ("vent", "count", "Ducts, or units of `per`, per cabinet."),
    ("vent", "length", "Its duct length."),
    ("vent", "mass", "Acoustic mass of its ducts, end corrections included, per cabinet."),
    ("vent", "volume", "The volume it tunes with."),
    ("vent", "shape", "Its `slot` or `round` shape."),
    ("line", "tuning", "Resonance of its chamber with the line, for the whole array; or its `tuned` frequency."),
    ("line", "quarter_wave", "c / (4 × its acoustic length)."),
    ("line", "length", "Physical length of its own segments."),
    ("line", "acoustic_length", "Length through what it runs on into, end corrections included."),
];

/// Returns the doc of field `field` of an element of kind `kind`.
pub fn element_field(kind: ElemKind, field: &str) -> Option<&'static str> {
    ELEMENT_FIELDS.iter().find(|(k, f, _)| *k == kind.keyword() && *f == field).map(|(.., d)| *d)
}

/// Fields of shapes and points.
pub static VALUE_FIELDS: &[(&str, &str)] = &[
    ("x", "Its x."),
    ("y", "Its y."),
    ("area", "Area of a closed shape."),
    ("length", "Length of a segment or path; a vector's norm."),
    ("points", "Its corners or points, a list."),
    ("x0", "Left edge."),
    ("y0", "Bottom edge."),
    ("x1", "Right edge."),
    ("y1", "Top edge."),
    ("width", "Extent along x."),
    ("height", "Extent along y."),
    ("centre", "Centre point."),
    ("start", "First point."),
    ("end", "Last point."),
    ("dir", "Unit vector from start to end."),
    ("normal", "`dir` turned a quarter turn left."),
    ("at", "`at(t)`: the point a fraction `t` along it."),
    ("fc", "Resonance in the sealed volume."),
    ("qtc", "Total Q in the sealed volume."),
];

/// Full names of the units.
pub static UNIT_NAMES: &[(&str, &str)] = &[
    ("mm", "Millimetre, a length."),
    ("cm", "Centimetre, a length."),
    ("m", "Metre, a length."),
    ("cm2", "Square centimetre, an area."),
    ("m2", "Square metre, an area."),
    ("L", "Litre, a volume."),
    ("m3", "Cubic metre, a volume."),
    ("Hz", "Hertz, a frequency."),
    ("kHz", "Kilohertz, a frequency."),
    ("ms", "Millisecond, a time."),
    ("s", "Second, a time."),
    ("deg", "Degree. Angles are plain numbers in radians: 30 deg is 0.524."),
    ("rad", "Radian. Angles are plain numbers in radians: 1 rad is 1."),
    ("%", "Percent: 50 % is 0.5."),
    ("g", "Gram, a mass."),
    ("kg", "Kilogram, a mass."),
    ("Pa", "Pascal, a pressure."),
];

/// Returns `doc` of the word `w` in `list`.
pub fn find<'a>(list: &'a [Word], w: &str) -> Option<&'a Word> {
    list.iter().find(|x| x.word == w)
}

/// Returns the doc in pairs `list` for `key`.
pub fn lookup(list: &[(&str, &'static str)], key: &str) -> Option<&'static str> {
    list.iter().find(|(k, _)| *k == key).map(|(_, d)| *d)
}
