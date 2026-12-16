//! A folded tapped horn: a horn closed at its throat, fed at two points by the two sides of
//! one driver. One sloped divider runs from the front panel back to a fold by the back
//! panel. The upper leg starts closed behind the front panel and runs back; the lower leg
//! comes forward to the mouth under the divider. The driver sits in the divider, its cone in
//! the upper leg, its magnet in the lower one.
//!
//! Side section, x from the back panel to the front panel, y from the floor up. The horn is
//! seven exact Par segments along the legs' centre lines: from the cone back to the throat;
//! from the cone along the upper leg, round the fold (in to the gap, out of it) and along the
//! lower leg to the magnet; from the magnet to the mouth. Only the mouth radiates. N cabinets
//! packed together make one N times wider box.

use crate::Enclosure;
use crate::build::{Build, Drive, Front, Handle, HandleAxis, Losses, Mount, Net, Section, ShapeKind, Text};
use crate::build::{cm2, drive_readout, readout};
use crate::driver::{DriverSpec, Mounting};
use crate::geometry::{P, add, body_points, driver_shapes, mul, shape, sub};
use crate::params::{Preset, Schema, Values, parameters};

const MIN_AREA: f64 = 1e-5;
const MIN_LENGTH: f64 = 1e-4;

parameters! {
    /// Internal dimensions (m), and where the divider and the driver sit.
    Geometry {
        depth: Mm [0.5, 1.6] = 1.2, "Box (internal)", "Depth, back to front",
            "Internal depth, from the back panel to the front panel.";
        height: Mm [0.4, 1.3] = 0.65, "Box (internal)", "Height", "Internal height, floor to top panel.";
        width: Mm [0.3, 1.2] = 0.6, "Box (internal)", "Width",
            "Internal width. Both legs and the mouth span all of it.";
        front_y: Mm [0.1, 1.25] = 0.5, "Divider", "At the front",
            "Height of the divider's centre line at the front panel. Above it the throat is closed; \
             below it the mouth opens.";
        back_y: Mm [0.05, 1.25] = 0.4, "Divider", "At the back",
            "Height of the divider's centre line at its back end.";
        fold: Mm [0.03, 0.6] = 0.15, "Divider", "Fold gap",
            "Gap between the divider's back end and the back panel, where the upper leg turns into the \
             lower one.";
        driver_pos: Percent [0.0, 1.0] = 0.25, "Driver", "Driver along the divider",
            "Driver centre along the divider: 0 % at the front panel, 100 % at its back end. Its cone \
             fires up into the upper leg, its magnet sits in the lower one.";
        t: Mm [0.009, 0.04] = 0.018, "Construction", "Panel thickness",
            "Thickness of every panel; the divider's takes height from both legs.";
    }
}

/// The divider of a geometry and what follows from it, in section coordinates (m).
struct Layout {
    /// Horizontal extent of the divider, at least 1 mm.
    run: f64,
    /// Length of the divider's centre line.
    span: f64,
    /// Half the divider's thickness, measured vertically.
    half: f64,
    /// Unit vector along the divider, from the front panel to its back end.
    u: P,
    /// Unit normal to the divider, pointing down: towards the magnet.
    down: P,
    /// Driver centre, on the divider's upper face.
    centre: P,
}

fn layout(g: &Geometry) -> Layout {
    let run = (g.depth - g.fold).max(0.001);
    let rise = g.front_y - g.back_y;
    let span = run.hypot(rise);
    let half = g.t / rise.atan2(run).cos() / 2.0;
    let u = [-run / span, -rise / span];
    let down = [-u[1], u[0]];
    let centre = sub(add([g.depth, g.front_y], mul(u, g.driver_pos * span)), mul(down, g.t / 2.0));
    Layout { run, span, half, u, down, centre }
}

impl Geometry {
    /// Height of the divider's centre line at `x`.
    fn mid(&self, l: &Layout, x: f64) -> f64 {
        self.back_y + (self.front_y - self.back_y) * (x - self.fold) / l.run
    }

    /// Free height of the upper leg at `x`.
    fn upper(&self, l: &Layout, x: f64) -> f64 {
        self.height - self.mid(l, x) - l.half
    }

    /// Free height of the lower leg at `x`.
    fn lower(&self, l: &Layout, x: f64) -> f64 {
        self.mid(l, x) - l.half
    }

    /// Height of the upper leg's centre line at `x`.
    fn upper_c(&self, l: &Layout, x: f64) -> f64 {
        self.height - self.upper(l, x) / 2.0
    }

    /// Height of the lower leg's centre line at `x`.
    fn lower_c(&self, l: &Layout, x: f64) -> f64 {
        self.lower(l, x) / 2.0
    }
}

/// A Par segment of one cabinet: areas (m²) at its ends, length (m), label.
type Seg = (f64, f64, f64, &'static str);

/// The horn's three paths, per cabinet: cone to throat, cone to magnet, magnet to mouth.
struct Paths {
    stub: Vec<Seg>,
    horn: Vec<Seg>,
    mouth: Vec<Seg>,
}

fn paths(g: &Geometry, l: &Layout) -> Paths {
    let (w, x, d, f) = (g.width, l.centre[0], g.depth, g.fold);
    let up = |x: f64| g.upper(l, x) * w;
    let low = |x: f64| g.lower(l, x) * w;
    let gy = g.mid(l, f);
    let floor = |segs: Vec<Seg>| -> Vec<Seg> {
        segs.into_iter().map(|(a, b, len, s)| (a.max(MIN_AREA), b.max(MIN_AREA), len.max(MIN_LENGTH), s)).collect()
    };
    Paths {
        stub: floor(vec![(up(x), up(d), (d - x).hypot(g.upper_c(l, d) - g.upper_c(l, x)), "to the throat")]),
        horn: floor(vec![
            (up(x), up(f), (x - f).hypot(g.upper_c(l, x) - g.upper_c(l, f)), "upper leg"),
            (up(f), f * w, (f / 2.0 - f).hypot(g.upper_c(l, f) - gy), "fold, in"),
            (f * w, low(f), (f - f / 2.0).hypot(gy - g.lower_c(l, f)), "fold, out"),
            (low(f), low(x), (x - f).hypot(g.lower_c(l, x) - g.lower_c(l, f)), "lower leg, to the magnet"),
        ]),
        mouth: floor(vec![(
            low(x),
            low(d),
            (d - x).hypot(g.lower_c(l, d) - g.lower_c(l, x)),
            "lower leg, to the mouth",
        )]),
    }
}

fn length(segs: &[Seg]) -> f64 {
    segs.iter().map(|s| s.2).sum()
}

/// Returns what does not fit in geometry `g` with driver `m`.
fn warnings(g: &Geometry, l: &Layout, m: &Mounting) -> Vec<String> {
    let mut w = Vec::new();
    let r = m.cutout / 2.0;
    if g.upper(l, g.depth) < 0.02 {
        w.push("Throat closes up: lower the divider at the front".to_owned());
    } else if g.lower(l, g.fold) < 0.02 {
        w.push("Lower leg closes up at the back: raise the divider there".to_owned());
    } else if g.upper(l, g.fold) < 0.02 {
        w.push("Upper leg closes up at the back: lower the divider there".to_owned());
    }
    if g.fold > g.depth - 0.1 {
        w.push("Divider too short: narrow the fold gap".to_owned());
    }
    if g.driver_pos * l.span < r + 0.02 || (1.0 - g.driver_pos) * l.span < r + 0.02 {
        w.push("Driver cutout runs off the divider".to_owned());
    }
    if g.width < m.cutout + 0.02 {
        w.push(format!("Width ({:.0} mm) too small for the {:.0} mm cutout", g.width * 1e3, m.cutout * 1e3));
    }
    if body_points(l.centre, l.u, l.down, m, 0.0).iter().any(|&[x, y]| y < 0.0 || x > g.depth || x < 0.0) {
        w.push("Driver body hits the floor or a panel".to_owned());
    }
    if g.upper(l, l.centre[0]) < 0.03 {
        w.push("No room for the cone: lower the divider at the driver".to_owned());
    }
    w
}

fn section(g: &Geometry, l: &Layout, m: &Mounting, warn: bool) -> Section {
    let (d, h, t, f, x) = (g.depth, g.height, g.t, g.fold, l.centre[0]);
    let mid = |x: f64| g.mid(l, x);
    let mut divider = shape(ShapeKind::Wall, vec![[d, g.front_y], [f, g.back_y]]).of("divider");
    divider.warn = warn;
    let mut shapes = vec![
        shape(
            ShapeKind::Panel,
            vec![
                [d + t / 2.0, mid(d)],
                [d + t / 2.0, h + t / 2.0],
                [-t / 2.0, h + t / 2.0],
                [-t / 2.0, -t / 2.0],
                [d + t, -t / 2.0],
            ],
        ),
        divider,
        shape(ShapeKind::Front, vec![[x, h], [d, h], [d, mid(d) + l.half], [x, mid(x) + l.half]]).of("stub"),
        shape(
            ShapeKind::Front,
            vec![
                [0.0, h],
                [x, h],
                [x, mid(x) + l.half],
                [f, mid(f) + l.half],
                [f, mid(f) - l.half],
                [x, mid(x) - l.half],
                [x, 0.0],
                [0.0, 0.0],
            ],
        )
        .of("horn"),
        shape(ShapeKind::Port, vec![[x, mid(x) - l.half], [d, mid(d) - l.half], [d, 0.0], [x, 0.0]]).of("mouth"),
    ];
    shapes.extend(driver_shapes(l.centre, l.u, l.down, m, true).into_iter().map(|s| s.of("woofer")));
    Section {
        view: "Side section: back on the left, front on the right".into(),
        shapes,
        texts: vec![
            Text { text: "back".into(), at: [0.0, -0.03], anchor: [0.0, 0.0] },
            Text { text: "front".into(), at: [d + t, -0.03], anchor: [1.0, 0.0] },
            Text { text: "throat".into(), at: [d - 0.02, g.upper_c(l, d)], anchor: [1.0, 0.5] },
            Text { text: "mouth".into(), at: [d - 0.02, g.lower_c(l, d)], anchor: [1.0, 0.5] },
        ],
        mounts: vec![Mount {
            part: Some("woofer".into()),
            centre: l.centre,
            normal: l.down,
            cutout: m.cutout,
            depth: m.depth,
            z: vec![g.width / 2.0],
        }],
        thickness: t,
        depth: g.width,
        bounds: [-0.05, -0.09, d + t + 0.08, h + 0.04],
        plan: false,
        front: Front::Right,
    }
}

/// A folded tapped horn: one driver in a sloped divider feeds a horn closed at its throat,
/// its cone near the throat, its magnet near the mouth.
pub struct Tapped;

impl Enclosure for Tapped {
    fn schema(&self) -> Schema {
        Schema {
            id: "th".into(),
            name: "Folded tapped horn".into(),
            description: "A horn closed at its throat, folded once, its driver feeding it at two points: one \
                          sloped divider runs from the front panel back to a fold by the back panel. The upper leg \
                          starts closed behind the front panel and widens to the back; the lower leg comes forward \
                          and widens to the mouth under the divider. The driver sits in the divider: its cone fires \
                          into the upper leg near the throat, its magnet side into the lower leg near the mouth. \
                          Only the mouth radiates."
                .into(),
            params: Geometry::schema(),
            presets: vec![Preset { name: "Default".into(), values: Geometry::default().values() }],
        }
    }

    fn build(&self, values: &Values, driver: &DriverSpec, drive: &Drive, losses: &Losses) -> Build {
        let g = Geometry::from_values(values);
        let m = driver.mounting();
        let l = layout(&g);
        let n = drive.cabinets.max(1);
        let nf = f64::from(n);
        let p = paths(&g, &l);

        let mut net = Net::new(losses);
        net.part("woofer");
        net.driver("cone tap", "magnet tap", driver, n);
        let segments = |net: &mut Net, name: &str, from: &str, to: &str, segs: &[Seg]| {
            net.part(name);
            let mut at = from.to_owned();
            for (k, &(a, b, len, label)) in segs.iter().enumerate() {
                let next = if k == segs.len() - 1 { to.to_owned() } else { format!("{name} {}", k + 1) };
                net.par(&at, &next, a * nf, b * nf, len, label);
                at = next;
            }
        };
        segments(&mut net, "stub", "cone tap", "stub closed end", &p.stub);
        segments(&mut net, "horn", "cone tap", "magnet tap", &p.horn);
        segments(&mut net, "mouth", "magnet tap", "mouth mouth", &p.mouth);
        net.radiator("mouth mouth", p.mouth[0].1 * nf, 1, Some(p.mouth[0].1 / g.width), "mouth");
        net.place(vec![[g.depth + g.t, g.lower_c(&l, g.depth), g.width / 2.0]]);

        let warnings = warnings(&g, &l, &m);
        let (stub, horn, mouth) = (length(&p.stub), length(&p.horn), length(&p.mouth));
        let voltage = drive.voltage(driver, 1);
        Build {
            network: net.finish(),
            voltage,
            section: section(&g, &l, &m, !warnings.is_empty()),
            handles: vec![
                Handle {
                    id: "divider back".into(),
                    at: [g.fold, g.back_y],
                    axis: HandleAxis::Free,
                    help: "The divider's back end: fold gap and its height there.".into(),
                },
                Handle {
                    id: "divider front".into(),
                    at: [g.depth, g.front_y],
                    axis: HandleAxis::Vertical,
                    help: "Where the divider meets the front panel.".into(),
                },
                Handle {
                    id: "front top".into(),
                    at: [g.depth, g.height],
                    axis: HandleAxis::Free,
                    help: "Front top corner: depth and height of the box.".into(),
                },
            ],
            readouts: vec![
                readout(
                    "Cabinet (outside)",
                    format!(
                        "{:.0} × {:.0} × {:.0} mm (W × H × D)",
                        (g.width + 2.0 * g.t) * 1e3,
                        (g.height + 2.0 * g.t) * 1e3,
                        (g.depth + 2.0 * g.t) * 1e3
                    ),
                ),
                readout(
                    "Horn",
                    format!(
                        "{:.0} cm: throat {}, fold {}, mouth {}",
                        (stub + horn + mouth) * 100.0,
                        cm2(g.upper(&l, g.depth) * g.width),
                        cm2(g.fold * g.width),
                        cm2(g.lower(&l, g.depth) * g.width)
                    ),
                ),
                readout(
                    "Taps",
                    format!("cone {:.0} cm from the throat, magnet {:.0} cm", stub * 100.0, (stub + horn) * 100.0),
                ),
                drive_readout(voltage, driver, 1),
            ],
            warnings,
        }
    }

    fn drag(&self, handle: &str, x: f64, y: f64, values: &Values, _: &DriverSpec) -> Values {
        let g = Geometry::from_values(values);
        let g = match handle {
            "divider back" => Geometry { fold: x.clamp(0.03, 0.6), back_y: y.clamp(0.05, 1.25), ..g },
            "divider front" => Geometry { front_y: y.clamp(0.1, 1.25), ..g },
            "front top" => Geometry { depth: x.clamp(0.5, 1.6), height: y.clamp(0.4, 1.3), ..g },
            _ => g,
        };
        g.values()
    }
}
