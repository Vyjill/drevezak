//! Two drivers facing each other on tilted baffles, firing into a shared 2D wedge (area
//! linear along its axis, solved exactly as Par segments). Ports of the prototypes
//! `models/mirrored.py`, `models/mtb.py` and `legacy/f1_model.py`.
//!
//! All three are symmetric about the centre line, so both halves merge: one equivalent pair
//! of drivers, one magnet chamber of twice the volume, vents of twice the area. N cabinets
//! packed along the extrusion depth make one cabinet N times deeper with N times the drivers;
//! slot end corrections stay those of one cabinet's slots.

use crate::Enclosure;
use crate::build::{
    Build, Drive, Front, Handle, HandleAxis, Losses, Mount, Net, Readout, Section, ShapeKind, Text, Vent,
};
use crate::build::{cm2, drive_readout, hz, litres, readout};
use crate::driver::{DriverSpec, Mounting};
use crate::geometry::{P, add, body_points, driver_shapes, mul, norm, rect, shape, sub};
use crate::params::{Preset, Schema, Values, parameters};

/// Smallest area and length handed to the solver, so a closed-up geometry still solves.
const MIN_AREA: f64 = 1e-5;
const MIN_LENGTH: f64 = 1e-4;

/// The distributed chamber: areas at the closed end, the drivers and the outlet, the lengths
/// between them, and its volume.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone {
    pub s_closed: f64,
    pub s_driver: f64,
    pub s_outlet: f64,
    pub l_stub: f64,
    pub l_taper: f64,
    pub volume: f64,
}

/// Returns the read-out of a distributed chamber `c` whose outlet is called `outlet`.
fn cone_readout(label: &str, c: &Cone, closed: &str, outlet: &str, tuning: Option<f64>) -> Readout {
    let tuned = tuning.map_or(String::new(), |f| format!(", tuned {}", hz(f)));
    readout(
        label,
        format!(
            "{}{tuned}: {closed} {} → drivers {} → {outlet} {}",
            litres(c.volume),
            cm2(c.s_closed),
            cm2(c.s_driver),
            cm2(c.s_outlet)
        ),
    )
}

/// Adds the pair of driver groups and the wedge: a closed Par stub from the drivers to the
/// closed end, a Par taper from the drivers to node `outlet`.
/// Leaves the part set to the taper.
fn wedge_net(net: &mut Net, c: &Cone, driver: &DriverSpec, drivers: u32, magnet: &str, outlet: &str) {
    net.part("woofers");
    net.driver("throat", magnet, driver, drivers);
    let s = |a: f64| a.max(MIN_AREA);
    net.part("stub");
    net.par("throat", "closed end", s(c.s_driver), s(c.s_closed), c.l_stub.max(MIN_LENGTH), "closed stub");
    net.part("taper");
    net.par("throat", outlet, s(c.s_driver), s(c.s_outlet), c.l_taper.max(MIN_LENGTH), "taper");
}

/// Returns the air between the baffles, from their closed ends at `closed` (right half) to the
/// opening at `open`: the stub above the drivers' centres `c`, then the taper.
fn wedge_air(closed: P, c: P, open: P) -> Vec<crate::build::Shape> {
    let m = |p: P| [-p[0], p[1]];
    vec![
        shape(ShapeKind::Front, vec![m(closed), closed, c, m(c)]).of("stub"),
        shape(ShapeKind::Front, vec![m(c), c, open, m(open)]).of("taper"),
    ]
}

/// Mounts for both drivers, at the middle of the depth `depth`, mirrored about x = 0.
fn mounts(c: P, n: P, m: &Mounting, depth: f64) -> Vec<Mount> {
    [1.0, -1.0]
        .map(|s| Mount {
            part: Some("woofers".into()),
            centre: [s * c[0], c[1]],
            normal: [s * n[0], n[1]],
            cutout: m.cutout,
            depth: m.depth,
            z: vec![depth / 2.0],
        })
        .into()
}

// ---------------------------------------------------------------------------------------------
// mirrored double X1
// ---------------------------------------------------------------------------------------------

parameters! {
    /// Internal dimensions and inner wall positions of the mirrored double X1 (m).
    MirroredGeometry {
        width: Mm [0.6, 1.6] = 1.216, "Outer box", "Width", "Internal width.";
        height: Mm [0.45, 1.0] = 0.717, "Outer box", "Height", "Internal height, top panel to the open bottom.";
        depth: Mm [0.25, 0.8] = 0.480, "Outer box", "Depth", "Internal depth, into the page.";
        baffle_x: Mm [0.03, 0.45] = 0.18, "Driver baffles", "Offset from centre",
            "Distance from the centre line to each baffle's centre line, at mid-height.";
        baffle_angle: Deg [-20.0, 30.0] = -10.0, "Driver baffles", "Angle",
            "Baffle angle from vertical. Negative: the tops lean outwards and the centre chamber narrows \
             towards the mouth (a reversed horn).";
        driver_pos: Percent [0.2, 0.8] = 0.45, "Driver baffles", "Driver height",
            "Driver centre height along the baffle, from the bottom.";
        rear_port_w: Mm [0.01, 0.2] = 0.06, "Rear ports (each side)", "Width", "Slot width of each rear port.";
        rear_port_l: Mm [0.02, 0.7] = 0.25, "Rear ports (each side)", "Length", "Duct length of each rear port.";
        t: Mm [0.009, 0.04] = 0.018, "Construction", "Panel thickness",
            "Thickness of every panel; it takes volume from the chambers.";
    }
}

type Mg = MirroredGeometry;

/// Net volumes of the mirrored geometry and what does not fit.
#[derive(Clone, Debug, PartialEq)]
pub struct MirroredVolumes {
    pub front: Cone,
    pub back_each: f64,
    pub baffle_len: f64,
    pub warnings: Vec<String>,
}

/// Returns x of the right baffle's centre line at the top and at the bottom of `g`.
fn baffle_ends(g: &Mg) -> (f64, f64) {
    let dx = 0.5 * g.height * g.baffle_angle.to_radians().tan();
    (g.baffle_x - dx, g.baffle_x + dx)
}

fn mirrored_thickness(g: &Mg) -> f64 {
    g.t / g.baffle_angle.to_radians().cos()
}

/// Returns the free width between the two baffles of `g` at height `y` (0 = bottom).
fn inner_width(g: &Mg, y: f64) -> f64 {
    let (top, bot) = baffle_ends(g);
    2.0 * (bot + (top - bot) * y / g.height - mirrored_thickness(g) / 2.0)
}

/// Returns the centre chamber of `g`: closed at the top, open at the bottom (the mouth).
fn front_horn(g: &Mg) -> Cone {
    let yd = g.driver_pos * g.height;
    let (wt, wd, wb) = (inner_width(g, g.height), inner_width(g, yd), inner_width(g, 0.0));
    Cone {
        s_closed: wt * g.depth,
        s_driver: wd * g.depth,
        s_outlet: wb * g.depth,
        l_stub: g.height - yd,
        l_taper: yd,
        volume: 0.5 * (wt + wb) * g.height * g.depth,
    }
}

/// Computes the net volumes of cabinet `g` holding drivers `m`. `pairs` is the number of
/// driver pairs whose displacement comes off the back chambers: pass the stack size with a
/// geometry that many times deeper. Volumes are floored at 0.1 L.
pub fn mirrored_volumes(g: &Mg, m: &Mounting, pairs: u32) -> MirroredVolumes {
    let th = g.baffle_angle.to_radians();
    let t_h = mirrored_thickness(g);
    let back_area = (g.width / 2.0 - g.baffle_x - t_h / 2.0) * g.height;
    let rear_port = (g.rear_port_w + g.t) * g.rear_port_l;
    let vb = (back_area - rear_port) * g.depth - m.displacement * f64::from(pairs);
    let baffle_len = g.height / th.cos();
    let front = front_horn(g);
    let (top, bottom) = baffle_ends(g);
    let r = m.cutout / 2.0 + 0.02;
    let along = g.driver_pos * baffle_len;

    let mut w = Vec::new();
    if front.s_closed.min(front.s_outlet) / g.depth < 0.02 {
        w.push("Centre chamber closes up (top or mouth < 2 cm)".to_owned());
    }
    if along - r < 0.0 || along + r > baffle_len {
        w.push("Driver cutout runs off the baffle: move the driver or lengthen the box".to_owned());
    }
    if (g.width / 2.0 - top.max(bottom) - t_h / 2.0) * th.cos() < m.depth {
        w.push(format!("Back chamber too narrow for the {:.0} mm driver depth", m.depth * 1e3));
    }
    if g.width / 2.0 - bottom - t_h / 2.0 < g.rear_port_w + g.t {
        w.push("Rear port does not fit in the back chamber".to_owned());
    }
    if g.rear_port_l > 0.9 * g.height {
        w.push("Rear port longer than the cabinet is tall".to_owned());
    }
    if vb <= 0.0 {
        w.push("Negative back-chamber volume".to_owned());
    }
    MirroredVolumes { front, back_each: vb.max(1e-4), baffle_len, warnings: w }
}

/// Returns the rear ports of `g` for `n` cabinets: 2n slots joined in two openings.
pub(crate) fn rear_ports(g: &Mg, n: u32) -> Vent {
    Vent { area_one: g.rear_port_w * g.depth, count: 2 * n, length: g.rear_port_l, group: n, side: Some(g.rear_port_w) }
}

fn mirrored_section(g: &Mg, m: &Mounting, warn: bool) -> Section {
    let (w2, h, t) = (g.width / 2.0, g.height, g.t);
    let (top, bot) = baffle_ends(g);
    let lb = h / g.baffle_angle.to_radians().cos();
    let (u, along) = ([(top - bot) / lb, h / lb], g.driver_pos * lb);
    let n = [u[1], -u[0]];
    let c = add([bot, 0.0], mul(u, along));
    let mut shapes = wedge_air([top, h], c, [bot, 0.0]);
    let (port_x, wall_x) = (w2 - g.rear_port_w, w2 - g.rear_port_w - t / 2.0);
    for s in [-1.0, 1.0] {
        shapes.push(
            shape(ShapeKind::Rear, vec![[s * top, h], [s * w2, h], [s * w2, 0.0], [s * bot, 0.0]]).of("back_chambers"),
        );
        shapes.push(shape(ShapeKind::Port, rect(s * port_x, 0.0, s * w2, g.rear_port_l)).of("rear_ports"));
        shapes.push(shape(ShapeKind::Wall, vec![[s * wall_x, -t], [s * wall_x, g.rear_port_l]]));
        shapes.push(shape(ShapeKind::Panel, vec![[s * bot, -t / 2.0], [s * port_x, -t / 2.0]]));
    }
    let x = w2 + t / 2.0;
    shapes.push(shape(ShapeKind::Panel, vec![[-x, -t], [-x, h + t / 2.0], [x, h + t / 2.0], [x, -t]]));
    for s in [1.0, -1.0] {
        let mut baffle = shape(ShapeKind::Wall, vec![[s * top, h], [s * bot, 0.0]]).of("baffles");
        baffle.warn = warn;
        shapes.push(baffle);
        let f = |p: P| [s * p[0], p[1]];
        shapes.extend(driver_shapes(f(c), f(u), f(n), m, true).into_iter().map(|s| s.of("woofers")));
    }
    Section {
        view: "Front section: the mouth is the open bottom between the baffles".into(),
        shapes,
        texts: vec![Text { text: "mouth".into(), at: [0.0, -0.03], anchor: [0.5, 0.0] }],
        mounts: mounts(c, n, m, g.depth),
        thickness: t,
        depth: g.depth,
        bounds: [-w2 - 0.05, -0.08, w2 + 0.05, h + 0.05],
        plan: false,
        front: Front::Out,
    }
}

/// The user's mirrored double X1: two drivers facing inwards into a centre chamber that works
/// as a reversed horn, with two vented back chambers.
pub struct Mirrored;

impl Enclosure for Mirrored {
    fn schema(&self) -> Schema {
        let reference = Mg {
            width: 1.440,
            height: 0.824,
            depth: 0.600,
            baffle_x: 0.154,
            baffle_angle: -8.2,
            driver_pos: 0.55,
            rear_port_w: 0.067,
            rear_port_l: 0.283,
            ..Mg::default()
        };
        Schema {
            id: "mirrored".into(),
            name: "Mirrored double X1 (reversed horn)".into(),
            description: "Two drivers on tilted baffles fire into a shared centre chamber, closed at the top and \
                          open at the bottom: a reversed (contracting) horn. Each magnet sits in a back \
                          chamber vented by a slot."
                .into(),
            params: Mg::schema(),
            presets: vec![
                Preset { name: "Default".into(), values: Mg::default().values() },
                Preset { name: "Reference (1440 × 824 × 600 mm)".into(), values: reference.values() },
            ],
        }
    }

    fn build(&self, values: &Values, driver: &DriverSpec, drive: &Drive, losses: &Losses) -> Build {
        let g = Mg::from_values(values);
        let m = driver.mounting();
        let n = drive.cabinets.max(1);
        let all = mirrored_volumes(&Mg { depth: g.depth * f64::from(n), ..g }, &m, n);
        let mut net = Net::new(losses);
        let ports = rear_ports(&g, n);
        let back = 2.0 * all.back_each;
        let f_rear = ports.tuning(&net.air, back);
        wedge_net(&mut net, &all.front, driver, 2 * n, "back chambers", "mouth");
        let mouth = all.front.s_outlet.max(MIN_AREA);
        net.radiator("mouth", mouth, 1, Some(mouth / (g.depth * f64::from(n))), "mouth");
        net.part("back_chambers");
        net.chamber("back chambers", back, "back chambers");
        net.leak("back chambers", back, f_rear);
        net.part("rear_ports");
        net.vent("back chambers", &ports, f_rear, "rear ports");

        let one = mirrored_volumes(&g, &m, 1);
        let quarter_wave = net.air.c / (4.0 * g.height);
        let (top, bot) = baffle_ends(&g);
        let voltage = drive.voltage(driver, 2);
        Build {
            network: net.finish(),
            voltage,
            section: mirrored_section(&g, &m, !one.warnings.is_empty()),
            handles: vec![
                Handle {
                    id: "baffle top".into(),
                    at: [top, g.height],
                    axis: HandleAxis::Horizontal,
                    help: "Top of the right baffle: moves the baffles and tilts them.".into(),
                },
                Handle {
                    id: "baffle bottom".into(),
                    at: [bot, 0.0],
                    axis: HandleAxis::Horizontal,
                    help: "Bottom of the right baffle: moves the baffles and tilts them.".into(),
                },
            ],
            readouts: vec![
                readout(
                    "Cabinet (inside)",
                    format!("{:.0} × {:.0} × {:.0} mm", g.width * 1e3, g.height * 1e3, g.depth * 1e3),
                ),
                cone_readout("Centre chamber", &one.front, "top", "mouth", None),
                readout("Back chambers", format!("2 × {}, tuned {}", litres(one.back_each), hz(f_rear))),
                readout("Front quarter-wave", hz(quarter_wave)),
                readout("Baffles", format!("{:.1} cm, {:+.1}° from vertical", one.baffle_len * 100.0, g.baffle_angle)),
                drive_readout(voltage, driver, 2),
            ],
            warnings: one.warnings,
        }
    }

    fn drag(&self, handle: &str, x: f64, _: f64, values: &Values, _: &DriverSpec) -> Values {
        let g = Mg::from_values(values);
        let (top, bot) = baffle_ends(&g);
        let clip = |v: f64| v.clamp(0.01, (g.width / 2.0 - 0.02).max(0.01));
        let (top, bot) = match handle {
            "baffle top" => (clip(x), bot),
            "baffle bottom" => (top, clip(x)),
            _ => return g.values(),
        };
        Mg { baffle_x: (top + bot) / 2.0, baffle_angle: ((bot - top) / g.height).atan().to_degrees(), ..g }.values()
    }
}

// ---------------------------------------------------------------------------------------------
// MTB and F1: baffles converging from the back panel onto the walls of a centre slot
// ---------------------------------------------------------------------------------------------

/// A plan of the V: half the internal width, the back panel's y (the front face is y = 0),
/// the extrusion depth, the panel thickness, the baffle foot's x at the back panel, the
/// driver position along the baffle (0 at the slot end), the slot width, and the y where the
/// baffles land on the slot walls.
#[derive(Clone, Copy, Debug)]
struct Wedge {
    half_width: f64,
    back: f64,
    depth: f64,
    t: f64,
    back_x: f64,
    driver_pos: f64,
    slot_w: f64,
    land_y: f64,
}

impl Wedge {
    /// Baffle centre-line x where it lands on the slot wall.
    fn front_x(&self) -> f64 {
        self.slot_w / 2.0 + self.t / 2.0
    }

    /// Width of a baffle measured across the cabinet.
    fn thickness(&self) -> f64 {
        self.t / (self.back_x - self.front_x()).abs().atan2(self.back - self.land_y).cos()
    }

    fn baffle_x(&self, y: f64) -> f64 {
        let xf = self.front_x();
        xf + (self.back_x - xf) * (y - self.land_y) / (self.back - self.land_y)
    }

    /// Free width of the cone chamber at `y`, between the baffles' inner faces.
    fn free_width(&self, y: f64) -> f64 {
        2.0 * (self.baffle_x(y) - self.thickness() / 2.0)
    }

    /// Returns the driver centre, unit vector up the baffle, outward normal and baffle length.
    fn frame(&self) -> (P, P, P, f64) {
        let p0 = [self.front_x(), self.land_y];
        let delta = sub([self.back_x, self.back], p0);
        let lb = norm(delta);
        let u = mul(delta, 1.0 / lb);
        (add(p0, mul(u, self.driver_pos * lb)), u, [u[1], -u[0]], lb)
    }

    fn body(&self, m: &Mounting) -> [P; 4] {
        let (c, u, n, _) = self.frame();
        body_points(c, u, n, m, self.t / 2.0)
    }

    fn cone(&self) -> Cone {
        let (c, _, _, _) = self.frame();
        let (yd, yf) = (c[1], self.land_y);
        let s = |y: f64| self.free_width(y) * self.depth;
        Cone {
            s_closed: s(self.back),
            s_driver: s(yd),
            s_outlet: s(yf),
            l_stub: self.back - yd,
            l_taper: yd - yf,
            volume: 0.5 * (self.free_width(yf) + self.free_width(self.back)) * (self.back - yf) * self.depth,
        }
    }

    /// Half the cabinet's plan area taken by the cone chamber and one baffle.
    fn half_cone_and_baffle(&self) -> f64 {
        let mean_x = 0.5 * (self.baffle_x(self.land_y) + self.baffle_x(self.back));
        (mean_x + self.thickness() / 2.0) * (self.back - self.land_y)
    }

    /// Baffle angle from the cabinet axis (degrees); + = widening towards the back.
    fn angle(&self) -> f64 {
        (self.back_x - self.front_x()).atan2(self.back - self.land_y).to_degrees()
    }

    fn driver_runs_off(&self, m: &Mounting) -> bool {
        let (_, _, _, lb) = self.frame();
        let along = self.driver_pos * lb;
        along < m.cutout / 2.0 + 0.02 || lb - along < m.cutout / 2.0 + 0.02
    }

    /// Section shapes shared by MTB and F1: air, baffles and drivers.
    fn shapes(&self, m: &Mounting, warn: bool) -> Vec<crate::build::Shape> {
        let (w2, back, xb, xf, yf) = (self.half_width, self.back, self.back_x, self.front_x(), self.land_y);
        let (c, u, n, _) = self.frame();
        let mut shapes = vec![shape(ShapeKind::Rear, rect(-w2, 0.0, w2, back)).of("magnet_chambers")];
        shapes.extend(wedge_air([xb, back], c, [xf, yf]));
        let x = w2 + self.t / 2.0;
        shapes.push(shape(
            ShapeKind::Panel,
            vec![[-x, -self.t], [-x, back + self.t / 2.0], [x, back + self.t / 2.0], [x, -self.t]],
        ));
        for s in [1.0, -1.0] {
            let mut baffle = shape(ShapeKind::Wall, vec![[s * xf, yf], [s * xb, back]]).of("baffles");
            baffle.warn = warn;
            shapes.push(baffle);
            let f = |p: P| [s * p[0], p[1]];
            shapes.extend(driver_shapes(f(c), f(u), f(n), m, true).into_iter().map(|s| s.of("woofers")));
        }
        shapes
    }

    fn section(
        &self,
        view: &'static str,
        shapes: Vec<crate::build::Shape>,
        m: &Mounting,
        front: &'static str,
    ) -> Section {
        let (c, _, n, _) = self.frame();
        let w2 = self.half_width;
        Section {
            view: view.into(),
            shapes,
            texts: vec![
                Text { text: "back".into(), at: [0.0, self.back + 0.03], anchor: [0.5, 1.0] },
                Text { text: front.into(), at: [0.0, -0.03], anchor: [0.5, 0.0] },
            ],
            mounts: mounts(c, n, m, self.depth),
            thickness: self.t,
            depth: self.depth,
            bounds: [-w2 - 0.05, -0.1, w2 + 0.05, self.back + 0.08],
            plan: false,
            front: Front::Down,
        }
    }
}

/// Returns slot vents of `n` cabinets, `per_cabinet` slots each of width `w` over depth
/// `depth`, joined into `per_cabinet` openings.
pub(crate) fn slots(w: f64, depth: f64, per_cabinet: u32, n: u32, length: f64) -> Vent {
    Vent { area_one: w * depth, count: per_cabinet * n, length, group: n, side: Some(w) }
}

parameters! {
    /// Internal dimensions of the MTB layout (m).
    MtbGeometry {
        width: Mm [0.7, 1.9] = 1.30, "Box (internal)", "Width", "Internal width.";
        height: Mm [0.45, 1.1] = 0.75, "Box (internal)", "Height, back to front",
            "Internal size from the back panel to the front face.";
        depth: Mm [0.3, 0.9] = 0.65, "Box (internal)", "Depth", "Internal depth, into the page.";
        back_x: Mm [0.02, 0.8] = 0.08, "Driver baffles", "Back end, from centre",
            "Where each baffle meets the back panel, from the centre line.";
        driver_pos: Percent [0.2, 0.8] = 0.45, "Driver baffles", "Driver along baffle",
            "Driver centre along the baffle: 0 % at the duct, 100 % at the back panel.";
        centre_slot_w: Mm [0.03, 0.4] = 0.20, "Centre slot (cone chamber vent)", "Slot width",
            "Free width of the centre slot duct.";
        centre_slot_l: Mm [0.018, 0.6] = 0.20, "Centre slot (cone chamber vent)", "Duct length",
            "Length of the centre duct from the front face: the baffles land on its walls.";
        outer_slot_w: Mm [0.015, 0.25] = 0.08, "Outer slots (magnet chamber vents, each)", "Slot width",
            "Width of each outer slot, against the outer walls.";
        outer_slot_l: Mm [0.018, 0.7] = 0.40, "Outer slots (magnet chamber vents, each)", "Duct length",
            "Length of each outer slot duct.";
        t: Mm [0.009, 0.04] = 0.018, "Construction", "Panel thickness",
            "Thickness of every panel; it takes volume from the chambers.";
    }
}

/// Net volumes of a V layout and what does not fit.
#[derive(Clone, Debug, PartialEq)]
pub struct WedgeVolumes {
    pub cone: Cone,
    pub magnet_each: f64,
    pub baffle_len: f64,
    /// Degrees from the cabinet axis; + = widening towards the back.
    pub baffle_angle: f64,
    pub warnings: Vec<String>,
}

fn mtb_wedge(g: &MtbGeometry) -> Wedge {
    Wedge {
        half_width: g.width / 2.0,
        back: g.height,
        depth: g.depth,
        t: g.t,
        back_x: g.back_x,
        driver_pos: g.driver_pos,
        slot_w: g.centre_slot_w,
        land_y: g.centre_slot_l,
    }
}

/// Computes the net volumes of MTB cabinet `g` holding drivers `m`. `pairs` driver pairs'
/// displacement comes off the magnet chambers: pass the array size with a geometry that many
/// times deeper. The magnet volume is floored at 0.1 L.
pub fn mtb_volumes(g: &MtbGeometry, m: &Mounting, pairs: u32) -> WedgeVolumes {
    let v = mtb_wedge(g);
    let (t, yf) = (g.t, g.centre_slot_l);
    let duct_half = (g.centre_slot_w / 2.0 + t) * yf;
    let outer_port = (g.outer_slot_w + t) * g.outer_slot_l;
    let vm = (g.width / 2.0 * g.height - v.half_cone_and_baffle() - duct_half - outer_port) * g.depth
        - m.displacement * f64::from(pairs);
    let mut w = Vec::new();
    if v.driver_runs_off(m) {
        w.push("Driver cutout runs off the baffle".to_owned());
    }
    for [x, y] in v.body(m) {
        if x > g.width / 2.0 - t / 2.0 || y > g.height - t / 2.0 || y < t / 2.0 {
            w.push("Driver body hits the outer wall, back or front panel".to_owned());
            break;
        }
        if x > g.width / 2.0 - g.outer_slot_w - 1.5 * t && y < g.outer_slot_l + t {
            w.push("Driver body hits the outer slot duct".to_owned());
            break;
        }
        if x < g.centre_slot_w / 2.0 + 1.5 * t && y < yf + t {
            w.push("Driver body hits the centre duct".to_owned());
            break;
        }
    }
    if g.depth < m.cutout + 2.0 * t {
        w.push(format!(
            "Depth ({:.0} mm) too small for the {:.0} mm cutout: needs ≥ {:.0} mm",
            g.depth * 1e3,
            m.cutout * 1e3,
            (m.cutout + 2.0 * t) * 1e3
        ));
    }
    if v.free_width(g.height) < 0.03 {
        w.push("Cone chamber closes up at the back".to_owned());
    }
    if yf > g.height - 0.15 {
        w.push("Centre duct too long for the cabinet".to_owned());
    }
    if g.width / 2.0 - (g.centre_slot_w / 2.0 + t) < g.outer_slot_w + t + 0.05 {
        w.push("Outer slot does not fit beside the centre duct".to_owned());
    }
    if g.back_x > g.width / 2.0 - 0.05 {
        w.push("Baffle reaches the outer wall".to_owned());
    }
    if vm <= 0.0 {
        w.push("Negative magnet-chamber volume".to_owned());
    }
    WedgeVolumes {
        cone: v.cone(),
        magnet_each: vm.max(1e-4),
        baffle_len: v.frame().3,
        baffle_angle: v.angle(),
        warnings: w,
    }
}

/// X1 physics in the MTB-246 layout.
pub struct Mtb;

impl Enclosure for Mtb {
    fn schema(&self) -> Schema {
        #[rustfmt::skip]
        let preset = |name: &str, [width, height, depth, back_x, driver_pos, centre_slot_w, centre_slot_l, outer_slot_w, outer_slot_l]: [f64; 9]| Preset {
            name: name.into(),
            values: MtbGeometry { width, height, depth, back_x, driver_pos, centre_slot_w, centre_slot_l, outer_slot_w, outer_slot_l, t: 0.018 }.values(),
        };
        Schema {
            id: "mtb".into(),
            name: "MTB (converging baffles, centre slot)".into(),
            description: "X1 physics in the MTB-246 layout: two drivers on baffles converging from the back panel \
                          onto the walls of a centre slot duct. The cone chamber is the V between them; the \
                          magnet chambers take the rest and vent through slots against the outer walls."
                .into(),
            params: MtbGeometry::schema(),
            presets: vec![
                Preset { name: "Default".into(), values: MtbGeometry::default().values() },
                preset(
                    "As sketched: V converging onto the duct",
                    [1.555, 0.754, 0.524, 0.300, 0.46, 0.283, 0.255, 0.077, 0.512],
                ),
                preset("Most output", [1.283, 0.882, 0.573, 0.077, 0.38, 0.283, 0.052, 0.107, 0.548]),
                preset("Flattest (tuned ~26 Hz)", [1.302, 0.819, 0.628, 0.149, 0.39, 0.175, 0.214, 0.055, 0.470]),
            ],
        }
    }

    fn build(&self, values: &Values, driver: &DriverSpec, drive: &Drive, losses: &Losses) -> Build {
        let g = MtbGeometry::from_values(values);
        let m = driver.mounting();
        let n = drive.cabinets.max(1);
        let all = mtb_volumes(&MtbGeometry { depth: g.depth * f64::from(n), ..g }, &m, n);
        let mut net = Net::new(losses);
        let centre = slots(g.centre_slot_w, g.depth, 1, n, g.centre_slot_l);
        let outer = slots(g.outer_slot_w, g.depth, 2, n, g.outer_slot_l);
        let magnet = 2.0 * all.magnet_each;
        let (f_cone, f_magnet) = (centre.tuning(&net.air, all.cone.volume), outer.tuning(&net.air, magnet));
        wedge_net(&mut net, &all.cone, driver, 2 * n, "magnet chambers", "duct inlet");
        net.part("centre_vent");
        net.vent("duct inlet", &centre, f_cone, "centre vent");
        net.part("magnet_chambers");
        net.chamber("magnet chambers", magnet, "magnet chambers");
        net.leak("magnet chambers", magnet, f_magnet);
        net.part("outer_slots");
        net.vent("magnet chambers", &outer, f_magnet, "outer slots");

        let one = mtb_volumes(&g, &m, 1);
        let v = mtb_wedge(&g);
        let (w2, t, h) = (g.width / 2.0, g.t, g.height);
        let (cw, yf, ow, ol) = (g.centre_slot_w, g.centre_slot_l, g.outer_slot_w, g.outer_slot_l);
        let mut shapes = v.shapes(&m, !one.warnings.is_empty());
        shapes.insert(3, shape(ShapeKind::Port, rect(-cw / 2.0, 0.0, cw / 2.0, yf)).of("centre_vent"));
        for s in [-1.0, 1.0] {
            shapes.insert(4, shape(ShapeKind::Port, rect(s * (w2 - ow), 0.0, s * w2, ol)).of("outer_slots"));
            shapes.push(shape(ShapeKind::Wall, vec![[s * (w2 - ow - t / 2.0), -t], [s * (w2 - ow - t / 2.0), ol]]));
            shapes.push(shape(ShapeKind::Wall, vec![[s * (cw / 2.0 + t / 2.0), -t], [s * (cw / 2.0 + t / 2.0), yf]]));
            shapes.push(shape(ShapeKind::Panel, vec![[s * cw / 2.0, -t / 2.0], [s * (w2 - ow), -t / 2.0]]));
        }
        let voltage = drive.voltage(driver, 2);
        Build {
            network: net.finish(),
            voltage,
            section: v.section(
                "Plan section: back panel at the top, front face at the bottom",
                shapes,
                &m,
                "front (plain wood + slots)",
            ),
            handles: vec![
                Handle {
                    id: "baffle back".into(),
                    at: [g.back_x, h],
                    axis: HandleAxis::Horizontal,
                    help: "Where the baffles meet the back panel.".into(),
                },
                Handle {
                    id: "duct corner".into(),
                    at: [cw / 2.0 + t, yf],
                    axis: HandleAxis::Free,
                    help: "Top corner of the centre duct: slot width and duct length.".into(),
                },
            ],
            readouts: vec![
                readout(
                    "Cabinet (inside)",
                    format!(
                        "{:.0} × {:.0} × {:.0} mm ({})",
                        g.width * 1e3,
                        h * 1e3,
                        g.depth * 1e3,
                        litres(g.width * h * g.depth)
                    ),
                ),
                readout(
                    "Baffles",
                    format!(
                        "{:.1} cm, {:+.1}° (+ = converging to the front)",
                        one.baffle_len * 100.0,
                        one.baffle_angle
                    ),
                ),
                cone_readout("Cone chamber", &one.cone, "back", "duct", Some(f_cone)),
                readout("Magnet chambers", format!("2 × {}, tuned {}", litres(one.magnet_each), hz(f_magnet))),
                drive_readout(voltage, driver, 2),
            ],
            warnings: one.warnings,
        }
    }

    fn drag(&self, handle: &str, x: f64, y: f64, values: &Values, _: &DriverSpec) -> Values {
        let g = MtbGeometry::from_values(values);
        match handle {
            "baffle back" => MtbGeometry { back_x: x.clamp(0.02, (g.width / 2.0 - 0.03).max(0.02)), ..g },
            "duct corner" => MtbGeometry {
                centre_slot_w: (2.0 * (x - g.t)).clamp(0.02, (g.width / 2.0).max(0.02)),
                centre_slot_l: y.clamp(g.t, (g.height - 0.1).max(g.t)),
                ..g
            },
            _ => g,
        }
        .values()
    }
}

parameters! {
    /// Internal dimensions of the F1 InfraBass (m); defaults read off its plan (18 mm panels).
    F1Geometry {
        width: Mm [0.7, 2.0] = 1.290, "Box (internal)", "Width", "Internal width.";
        length: Mm [0.4, 1.2] = 0.687, "Box (internal)", "Depth, front to back",
            "Internal size from the front panel to the back panel.";
        height: Mm [0.3, 1.0] = 0.460, "Box (internal)", "Height", "Internal height, into the page.";
        back_x: Mm [0.03, 0.9] = 0.432, "Driver baffles", "Foot on the back panel, from centre",
            "Where each baffle meets the back panel, from the centre line.";
        driver_pos: Percent [0.2, 0.8] = 0.47, "Driver baffles", "Driver along baffle",
            "Driver centre along the baffle: 0 % at the lip, 100 % at the back panel.";
        slot_w: Mm [0.03, 0.5] = 0.233, "Front slot", "Slot width", "Gap between the lip walls: the only opening.";
        lip: Mm [0.0, 0.5] = 0.058, "Front slot", "Lip walls inside the box",
            "Length of the lip walls behind the front panel. The baffles land on their inner ends.";
        t: Mm [0.009, 0.04] = 0.018, "Construction", "Panel thickness",
            "Thickness of every panel; it takes volume from the chambers.";
    }
}

fn f1_wedge(g: &F1Geometry) -> Wedge {
    Wedge {
        half_width: g.width / 2.0,
        back: g.length,
        depth: g.height,
        t: g.t,
        back_x: g.back_x,
        driver_pos: g.driver_pos,
        slot_w: g.slot_w,
        land_y: g.lip,
    }
}

/// Computes the net volumes of F1 cabinet `g` holding drivers `m`, like [`mtb_volumes`].
pub fn f1_volumes(g: &F1Geometry, m: &Mounting, pairs: u32) -> WedgeVolumes {
    let v = f1_wedge(g);
    let t = g.t;
    let lip_half = (g.slot_w / 2.0 + t) * g.lip;
    let vm =
        (g.width / 2.0 * g.length - v.half_cone_and_baffle() - lip_half) * g.height - m.displacement * f64::from(pairs);
    let mut w = Vec::new();
    if v.driver_runs_off(m) {
        w.push(format!("The {:.0} mm cutout runs off the baffle", m.cutout * 1e3));
    }
    if g.height < m.cutout + 2.0 * t {
        w.push(format!(
            "Height ({:.0} mm) too small for the {:.0} mm cutout: needs ≥ {:.0} mm",
            g.height * 1e3,
            m.cutout * 1e3,
            (m.cutout + 2.0 * t) * 1e3
        ));
    }
    for [x, y] in v.body(m) {
        if x > g.width / 2.0 - t / 2.0 || y > g.length - t / 2.0 || y < t / 2.0 {
            w.push("Driver body hits a side wall, the back or the front panel".to_owned());
            break;
        }
        if x < g.slot_w / 2.0 + 1.5 * t && y < g.lip + t {
            w.push("Driver body hits the lip walls".to_owned());
            break;
        }
    }
    if v.free_width(g.length) < 0.03 {
        w.push("Cone chamber closes up at the back".to_owned());
    }
    if g.lip > g.length - 0.15 {
        w.push("Lip walls too long for the cabinet".to_owned());
    }
    if g.back_x > g.width / 2.0 - 0.05 {
        w.push("Baffle reaches the side wall".to_owned());
    }
    if vm <= 0.0 {
        w.push("Negative magnet-chamber volume".to_owned());
    }
    WedgeVolumes {
        cone: v.cone(),
        magnet_each: vm.max(1e-4),
        baffle_len: v.frame().3,
        baffle_angle: v.angle(),
        warnings: w,
    }
}

/// Returns the sealed resonance and Q of one driver `d` on a sealed volume `volume`, ignoring
/// any front load.
pub fn sealed_resonance(d: &DriverSpec, volume: f64) -> (f64, f64) {
    let k = (1.0 + d.vas * 1e-3 / volume).sqrt();
    (d.fs * k, d.qts() * k)
}

/// The F1 InfraBass: a 4th-order bandpass with two drivers on facing baffles.
pub struct F1;

impl Enclosure for F1 {
    fn schema(&self) -> Schema {
        Schema {
            id: "f1".into(),
            name: "F1 (4th-order bandpass, front slot)".into(),
            description: "Two drivers on baffles running from the back panel to a pair of lip walls, firing into a \
                          tapered cone chamber whose only opening is the front slot. The magnet chambers are \
                          sealed."
                .into(),
            params: F1Geometry::schema(),
            presets: vec![Preset {
                name: "F1 InfraBass plan (1326 × 723 × 496 outside)".into(),
                values: F1Geometry::default().values(),
            }],
        }
    }

    fn build(&self, values: &Values, driver: &DriverSpec, drive: &Drive, losses: &Losses) -> Build {
        let g = F1Geometry::from_values(values);
        let m = driver.mounting();
        let n = drive.cabinets.max(1);
        let all = f1_volumes(&F1Geometry { height: g.height * f64::from(n), ..g }, &m, n);
        let mut net = Net::new(losses);
        let slot = slots(g.slot_w, g.height, 1, n, g.lip + g.t);
        let f_slot = slot.tuning(&net.air, all.cone.volume);
        wedge_net(&mut net, &all.cone, driver, 2 * n, "magnet chambers", "slot inlet");
        net.part("front_slot");
        net.vent("slot inlet", &slot, f_slot, "front slot");
        net.part("magnet_chambers");
        net.chamber("magnet chambers", 2.0 * all.magnet_each, "magnet chambers (sealed)");

        let one = f1_volumes(&g, &m, 1);
        let (fc, qtc) = sealed_resonance(driver, one.magnet_each);
        let v = f1_wedge(&g);
        let (w2, t, sw, lip) = (g.width / 2.0, g.t, g.slot_w, g.lip);
        let mut shapes = v.shapes(&m, !one.warnings.is_empty());
        shapes.insert(3, shape(ShapeKind::Port, rect(-sw / 2.0, -t, sw / 2.0, lip)).of("front_slot"));
        for s in [-1.0, 1.0] {
            shapes.push(shape(ShapeKind::Wall, vec![[s * (sw / 2.0 + t / 2.0), -t], [s * (sw / 2.0 + t / 2.0), lip]]));
            shapes.push(shape(ShapeKind::Panel, vec![[s * sw / 2.0, -t / 2.0], [s * w2, -t / 2.0]]));
        }
        let voltage = drive.voltage(driver, 2);
        Build {
            network: net.finish(),
            voltage,
            section: v.section(
                "Plan section: back panel at the top, front slot at the bottom",
                shapes,
                &m,
                "front (slot)",
            ),
            handles: vec![
                Handle {
                    id: "baffle back".into(),
                    at: [g.back_x, g.length],
                    axis: HandleAxis::Horizontal,
                    help: "Where the baffles meet the back panel.".into(),
                },
                Handle {
                    id: "lip corner".into(),
                    at: [sw / 2.0 + t, lip],
                    axis: HandleAxis::Free,
                    help: "Inner end of the right lip wall: slot width and lip length.".into(),
                },
            ],
            readouts: vec![
                readout(
                    "Cabinet (inside)",
                    format!("{:.0} × {:.0} × {:.0} mm", g.width * 1e3, g.length * 1e3, g.height * 1e3),
                ),
                readout(
                    "Baffles",
                    format!("{:.1} cm, {:+.1}° (+ = widening to the back)", one.baffle_len * 100.0, one.baffle_angle),
                ),
                cone_readout("Cone chamber", &one.cone, "back", "lip", Some(f_slot)),
                readout(
                    "Magnet chambers (sealed)",
                    format!("2 × {}, fc {}, Qtc {qtc:.2}", litres(one.magnet_each), hz(fc)),
                ),
                drive_readout(voltage, driver, 2),
            ],
            warnings: one.warnings,
        }
    }

    fn drag(&self, handle: &str, x: f64, y: f64, values: &Values, _: &DriverSpec) -> Values {
        let g = F1Geometry::from_values(values);
        match handle {
            "baffle back" => F1Geometry { back_x: x.clamp(0.03, (g.width / 2.0 - 0.03).max(0.03)), ..g },
            "lip corner" => F1Geometry {
                slot_w: (2.0 * (x - g.t)).clamp(0.02, (g.width / 2.0).max(0.02)),
                lip: y.clamp(0.0, (g.length - 0.15).max(0.0)),
                ..g
            },
            _ => g,
        }
        .values()
    }
}
