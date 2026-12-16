//! What an enclosure build returns (network, section, handles, read-outs), the drive and
//! loss settings it takes, and the network helpers every enclosure type shares.

use std::f64::consts::PI;

use drevezak_core::Air;
use drevezak_core::acoustics::flange_end;
use serde::{Deserialize, Serialize};

use crate::driver::DriverSpec;
use crate::geometry::P;
use crate::spec::{ElementSpec, NetworkSpec};

/// End correction of a vent's inner end (unflanged), × the radius of a circle of one vent's
/// area. The outer end needs none: its radiator (a flanged piston) carries that mass.
pub const INNER_END: f64 = 0.614;
/// The flanged circular piston's mass end correction at low frequency, 8 / (3π) × its
/// radius. Only used to compute tunings: the solver gets the exact radiation impedance.
/// Slots use `acoustics::flange_end`, a rectangle's.
pub const OUTER_END: f64 = 8.0 / (3.0 * PI);

/// Everything the frontend shows for one enclosure, derived from its parameters.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Build {
    pub network: NetworkSpec,
    /// Volts rms per cabinet, from the drive settings.
    pub voltage: f64,
    pub section: Section,
    pub handles: Vec<Handle>,
    pub readouts: Vec<Readout>,
    pub warnings: Vec<String>,
}

/// A section of one cabinet, SI, y up. The 3D view extrudes it by `depth` along z.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Section {
    /// What the section shows and from where, e.g. "Side section, front on the right".
    pub view: String,
    /// Drawn in order; panels and walls are polylines of thickness `thickness`.
    pub shapes: Vec<Shape>,
    pub texts: Vec<Text>,
    /// Drivers, for the 3D view.
    pub mounts: Vec<Mount>,
    pub thickness: f64,
    pub depth: f64,
    /// x0, y0, x1, y1: the region to frame.
    pub bounds: [f64; 4],
    /// A top view: the 3D view stands the extrusion up (z becomes the height) instead of
    /// laying it along the width.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub plan: bool,
    /// Where the cabinet's front is in the section: how the section maps onto the real
    /// cabinet, for the stack view.
    pub front: Front,
}

/// Where the cabinet's front faces in its section, which also sets which way is up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Front {
    /// A vertical section, front towards +x: y is up, z runs across.
    #[default]
    Right,
    /// A vertical section, front towards −x: y is up, z runs across.
    Left,
    /// A horizontal section seen from above, front towards +y: z is up.
    Up,
    /// A horizontal section seen from above, front towards −y: z is up.
    Down,
    /// A vertical section seen from the front: the front faces the reader (+z), y is up.
    Out,
}

impl Front {
    /// Returns the cabinet's forward and up directions in section coordinates (x, y, z).
    pub fn axes(self) -> ([f64; 3], [f64; 3]) {
        let (y, z) = ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        match self {
            Self::Right => ([1.0, 0.0, 0.0], y),
            Self::Left => ([-1.0, 0.0, 0.0], y),
            Self::Up => (y, z),
            Self::Down => ([0.0, -1.0, 0.0], z),
            Self::Out => (z, y),
        }
    }
}

/// A polygon (air, driver parts) or a polyline (panels, walls).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Shape {
    pub kind: ShapeKind,
    pub points: Vec<P>,
    /// Drawn as a problem: the part does not fit.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub warn: bool,
    /// Lies off the section plane (e.g. the panel between round ports): drawn in 3D only.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub behind: bool,
    /// z ranges the shape spans in 3D, e.g. one per round port. Empty: the whole depth.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub z: Vec<[f64; 2]>,
    /// The part of the cabinet the shape draws: see [`ElementSpec::part`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
}

impl Shape {
    /// Returns the shape, drawing part `part` of the cabinet.
    #[must_use]
    pub fn of(mut self, part: &str) -> Self {
        self.part = Some(part.into());
        self
    }
}

/// What a shape is. `Front` and `Rear` are air on the cone and the magnet side of the drivers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ShapeKind {
    Front,
    Rear,
    Port,
    Panel,
    Wall,
    Basket,
    Magnet,
    Cone,
}

/// A text placed at `at`. `anchor` is the point of the text box put there: [0, 0] its top
/// left, [0.5, 1] the middle of its bottom edge.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Text {
    pub text: String,
    pub at: P,
    pub anchor: P,
}

/// A driver for the 3D view: mounting face centre, unit normal towards the magnet, cutout
/// diameter and depth, and the z of each driver sharing this section position.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Mount {
    pub centre: P,
    pub normal: P,
    pub cutout: f64,
    pub depth: f64,
    pub z: Vec<f64>,
    /// The part of the cabinet the drivers are: see [`ElementSpec::part`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
}

/// A drag handle in section coordinates. `axis` restricts how it moves.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Handle {
    pub id: String,
    pub at: P,
    pub axis: HandleAxis,
    pub help: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HandleAxis {
    Free,
    Horizontal,
    Vertical,
}

/// A read-out line, formatted for display, e.g. ("Cone chamber", "118 L, tuned 32.4 Hz").
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Readout {
    pub label: String,
    pub value: String,
}

/// How hard the cabinets are driven, and how many there are.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drive {
    pub mode: DriveMode,
    /// Volts rms, or watts, per cabinet.
    pub level: f64,
    /// Identical cabinets packed together, every one driven at `level`.
    pub cabinets: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DriveMode {
    Volts,
    /// Power into the DC resistance of one cabinet's drivers in parallel.
    Watts,
}

impl Default for Drive {
    fn default() -> Self {
        Self { mode: DriveMode::Volts, level: 2.83, cabinets: 1 }
    }
}

impl Drive {
    /// Returns the voltage per cabinet. In watts mode, that is sqrt(P · Re / `drivers`) for
    /// `drivers` per cabinet of `driver`, wired in parallel.
    pub fn voltage(&self, driver: &DriverSpec, drivers: u32) -> f64 {
        match self.mode {
            DriveMode::Volts => self.level,
            DriveMode::Watts => (self.level * driver.re / f64::from(drivers)).sqrt(),
        }
    }
}

/// Small's box losses. `None` leaves that loss out.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Losses {
    /// Leakage Q of every vented chamber, at its tuning.
    pub ql: Option<f64>,
    /// Loss Q of every vent, at its chamber's tuning.
    pub qp: Option<f64>,
}

impl Default for Losses {
    fn default() -> Self {
        Self { ql: Some(7.0), qp: Some(100.0) }
    }
}

impl Losses {
    pub const NONE: Self = Self { ql: None, qp: None };
}

/// `count` identical vents of area `area_one` and length `length` in parallel, radiating as
/// `count / group` separate openings (packed cabinets join their slots into one opening).
/// Round or square vents have no `side`; a slot's is its height, across the direction its
/// openings join in, so each opening radiates as a rectangle (`acoustics::rect_piston`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vent {
    pub area_one: f64,
    pub count: u32,
    pub length: f64,
    pub group: u32,
    pub side: Option<f64>,
}

impl Vent {
    /// Returns the total open area.
    pub fn area(&self) -> f64 {
        f64::from(self.count) * self.area_one
    }

    /// Returns the duct length the solver gets: the length plus the inner end correction.
    pub fn duct_length(&self) -> f64 {
        self.length + INNER_END * (self.area_one / PI).sqrt()
    }

    /// Returns the acoustic length: the duct length plus the low-frequency mass of the
    /// radiator, whose openings each join `group` vents.
    pub fn acoustic_length(&self) -> f64 {
        self.duct_length() + flange_end(f64::from(self.group.max(1)) * self.area_one, self.side)
    }

    /// Returns the Helmholtz tuning (Hz) of volume `volume` behind these vents.
    pub fn tuning(&self, air: &Air, volume: f64) -> f64 {
        air.c / (2.0 * PI) * (self.area() / (volume * self.acoustic_length())).sqrt()
    }
}

/// Returns the lowest frequency (Hz) at which chamber `volume` resonates with the line
/// `ducts`, given as (area, length) from the chamber to the mouth, end corrections included.
/// That is where the line's input reactance X equals the chamber's 1 / (ωC), with lossless
/// ducts and the mouth as a pressure release. Unlike a lumped Helmholtz estimate, it holds
/// when the line holds as much air as the chamber. If no resonance is found below 1 kHz,
/// it returns 1 kHz.
pub fn line_tuning(air: &Air, volume: f64, ducts: &[(f64, f64)]) -> f64 {
    let compliance = volume / (air.rho * air.c * air.c);
    let mismatch = |f: f64| {
        let w = 2.0 * PI * f;
        let x = ducts.iter().rev().fold(0.0, |x, &(area, length)| {
            let z0 = air.rho * air.c / area;
            let t = (w / air.c * length).tan();
            z0 * (x + z0 * t) / (z0 - x * t)
        });
        x - 1.0 / (w * compliance)
    };
    // mismatch rises from -∞ to +∞ below the line's first pole: the first sign change is the root
    let mut f = 1.0;
    while f < 1000.0 {
        let next = f * 1.01;
        if mismatch(next) >= 0.0 {
            let (mut lo, mut hi) = (f, next);
            for _ in 0..60 {
                let mid = 0.5 * (lo + hi);
                if mismatch(mid) < 0.0 { lo = mid } else { hi = mid }
            }
            return 0.5 * (lo + hi);
        }
        f = next;
    }
    1000.0
}

/// Returns the length of `count` separate round or square vents of area `area_one` that tunes
/// volume `volume` to `fb`; negative if the end corrections alone tune it lower.
pub fn vent_length(air: &Air, volume: f64, fb: f64, area_one: f64, count: u32) -> f64 {
    let w = 2.0 * PI * fb;
    air.c * air.c * f64::from(count) * area_one / (w * w * volume) - (INNER_END + OUTER_END) * (area_one / PI).sqrt()
}

/// Accumulates network elements, adding loss branches as `losses` asks.
pub struct Net {
    pub air: Air,
    losses: Losses,
    elements: Vec<ElementSpec>,
    /// The part the elements added from now on model.
    part: Option<String>,
}

impl Net {
    pub fn new(losses: &Losses) -> Self {
        Self { air: Air::default(), losses: *losses, elements: Vec::new(), part: None }
    }

    pub fn finish(self) -> NetworkSpec {
        NetworkSpec { air: None, elements: self.elements }
    }

    /// Makes the elements added from now on model part `part` of the cabinet (see
    /// [`ElementSpec::part`]), until the next call.
    pub fn part(&mut self, part: &str) {
        self.part = Some(part.into());
    }

    fn push(&mut self, mut e: ElementSpec) {
        e.set_part(self.part.clone());
        self.elements.push(e);
    }

    /// Adds `count` drivers `d` in parallel, cone on node `front`, magnet on node `rear`.
    pub fn driver(&mut self, front: &str, rear: &str, d: &DriverSpec, count: u32) {
        self.push(ElementSpec::Driver {
            front: front.into(),
            rear: rear.into(),
            driver: d.to_driver(&self.air).into(),
            count,
            label: Some(format!("{count} × {}", d.name)),
            part: None,
        });
    }

    /// Adds a lumped chamber of volume `volume` on node `node`.
    pub fn chamber(&mut self, node: &str, volume: f64, label: &str) {
        self.push(ElementSpec::Chamber { node: node.into(), volume, label: Some(label.into()), part: None });
    }

    /// Adds a Par segment from node `a` (area `area_a`) to node `b` (area `area_b`).
    pub fn par(&mut self, a: &str, b: &str, area_a: f64, area_b: f64, length: f64, label: &str) {
        self.push(ElementSpec::Par {
            a: a.into(),
            b: b.into(),
            area_a,
            area_b,
            length,
            label: Some(label.into()),
            part: None,
        });
    }

    /// Adds `count` separate openings of total area `area` on node `node`, charted as `name`:
    /// circles, or rectangles `side` high if given (see `ElementSpec::Radiator`).
    pub fn radiator(&mut self, node: &str, area: f64, count: u32, side: Option<f64>, name: &str) {
        self.push(ElementSpec::Radiator {
            node: node.into(),
            area,
            name: name.into(),
            count,
            side,
            at: Vec::new(),
            label: Some(name.into()),
            part: None,
        });
    }

    /// Puts the openings of the radiator added last at `at`, section coordinates (x, y, and
    /// z along the extrusion), one per opening of one cabinet. Does nothing if the last
    /// element is not a radiator.
    pub fn place(&mut self, at: Vec<[f64; 3]>) {
        if let Some(ElementSpec::Radiator { at: a, .. }) = self.elements.last_mut() {
            *a = at;
        }
    }

    /// Adds the leakage of a vented chamber of volume `volume` on node `node`, tuned to `fb`:
    /// R = Ql / (2π fb C) to ground. Does nothing if leakage is off.
    pub fn leak(&mut self, node: &str, volume: f64, fb: f64) {
        if let Some(ql) = self.losses.ql {
            let compliance = volume / (self.air.rho * self.air.c * self.air.c);
            self.push(ElementSpec::Branch {
                a: node.into(),
                b: "ground".into(),
                resistance: ql / (2.0 * PI * fb * compliance),
                mass: 0.0,
                compliance: None,
                label: Some(format!("leakage, Ql {ql}")),
                part: None,
            });
        }
    }

    /// Adds a branch from node `a` to node `b`: resistance, mass and, if given, compliance in
    /// series.
    pub fn branch(&mut self, a: &str, b: &str, resistance: f64, mass: f64, compliance: Option<f64>, label: &str) {
        self.push(ElementSpec::Branch {
            a: a.into(),
            b: b.into(),
            resistance,
            mass,
            compliance,
            label: Some(label.into()),
            part: None,
        });
    }

    /// Adds a lossless duct of area `area` and length `length` from node `a` to node `b`.
    pub fn duct(&mut self, a: &str, b: &str, area: f64, length: f64, label: &str) {
        self.push(ElementSpec::Duct { a: a.into(), b: b.into(), area, length, label: Some(label.into()), part: None });
    }

    /// Adds the loss of opening `name`, of acoustic mass `mass`, leaving node `node`:
    /// R = 2π `fb` M / Qp in series, into node "{name} inlet". Returns the node the opening
    /// continues from: that inlet, or `node` itself if vent loss is off.
    pub fn vent_loss(&mut self, node: &str, mass: f64, fb: f64, name: &str) -> String {
        let Some(qp) = self.losses.qp else { return node.to_owned() };
        let inlet = format!("{name} inlet");
        self.push(ElementSpec::Branch {
            a: node.into(),
            b: inlet.clone(),
            resistance: 2.0 * PI * fb * mass / qp,
            mass: 0.0,
            compliance: None,
            label: Some(format!("{name} loss, Qp {qp}")),
            part: None,
        });
        inlet
    }

    /// Adds vents `v` from node `node`, radiating as `name`; `fb` is the tuning their loss
    /// is defined at: R = 2π fb M / Qp in series, M the vents' acoustic mass.
    pub fn vent(&mut self, node: &str, v: &Vent, fb: f64, name: &str) {
        let mouth = format!("{name} mouth");
        let inlet = self.vent_loss(node, self.air.rho * v.acoustic_length() / v.area(), fb, name);
        self.duct(&inlet, &mouth, v.area(), v.duct_length(), name);
        self.radiator(&mouth, v.area(), v.count / v.group.max(1), v.side, name);
    }
}

/// Formats a volume `v` (m³) in litres.
pub fn litres(v: f64) -> String {
    if v.abs() < 0.01 { format!("{:.1} L", v * 1e3) } else { format!("{:.0} L", v * 1e3) }
}

/// Formats a length `x` (m) in mm.
pub fn mm(x: f64) -> String {
    format!("{:.0} mm", x * 1e3)
}

/// Formats a frequency `f` in Hz.
pub fn hz(f: f64) -> String {
    format!("{f:.1} Hz")
}

/// Formats an area `a` (m²) in cm².
pub fn cm2(a: f64) -> String {
    format!("{:.0} cm²", a * 1e4)
}

/// Returns the drive read-out: `voltage` per cabinet of `drivers` drivers `d` in parallel,
/// and the power that puts into their DC resistance.
pub fn drive_readout(voltage: f64, d: &DriverSpec, drivers: u32) -> Readout {
    let watts = voltage * voltage * f64::from(drivers) / d.re;
    readout("Drive per cabinet", format!("{voltage:.2} V, {watts:.1} W into Re"))
}

/// Returns a read-out line.
pub fn readout(label: &str, value: String) -> Readout {
    Readout { label: label.to_owned(), value }
}
