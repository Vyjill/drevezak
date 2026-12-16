//! A folded rear-loaded horn. The driver fires forward from a recessed baffle; its rear
//! chamber opens over an inner wall into a channel that runs down the back panel, then
//! forward along the floor to a full-width mouth under the baffle.
//!
//! Side section, x from the back panel to the front face, y from the floor up. The chamber
//! is lumped; the channel is two exact ducts along its centre line (down the back, then
//! along the floor). N cabinets packed together make one N times wider box; the throat end
//! correction stays that of one cabinet's width.

use std::f64::consts::PI;

use drevezak_core::acoustics::flange_end;

use crate::Enclosure;
use crate::build::{Build, Drive, Front, Handle, HandleAxis, INNER_END, Losses, Mount, Net, Section, ShapeKind, Text};
use crate::build::{cm2, drive_readout, hz, line_tuning, litres, readout};
use crate::driver::{DriverSpec, Mounting};
use crate::geometry::{P, body_points, driver_shapes, shape, shoelace};
use crate::params::{Preset, Schema, Values, parameters};

const MIN_AREA: f64 = 1e-5;
const MIN_LENGTH: f64 = 1e-4;

parameters! {
    /// Internal dimensions (m), and where the parts sit.
    Geometry {
        depth: Mm [0.3, 1.2] = 0.55, "Box (internal)", "Depth, back to front",
            "Internal depth from the back panel to the front face (the front edges of top, floor and sides).";
        height: Mm [0.4, 1.3] = 0.75, "Box (internal)", "Height", "Internal height, floor to top panel.";
        width: Mm [0.25, 1.0] = 0.50, "Box (internal)", "Width",
            "Internal width. The channel and the mouth span all of it.";
        recess: Mm [0.0, 0.15] = 0.02, "Baffle and driver", "Baffle recess",
            "How far the driver baffle sits behind the front face.";
        driver_pos: Percent [0.0, 1.0] = 0.5, "Baffle and driver", "Driver height on baffle",
            "Driver centre on the baffle: 0 % at the shelf, 100 % at the top panel.";
        mouth_h: Mm [0.04, 0.5] = 0.20, "Line", "Mouth height",
            "Height of the channel along the floor, which ends in the mouth under the baffle.";
        shelf_l: Mm [0.08, 1.0] = 0.28, "Line", "Shelf length",
            "Where the inner wall stands, from the front face. The shelf under the baffle runs back to it.";
        wall_top: Mm [0.1, 1.2] = 0.45, "Line", "Inner wall top",
            "Height of the inner wall's top: the throat, where the chamber opens into the channel down the back.";
        t: Mm [0.009, 0.04] = 0.018, "Construction", "Panel thickness",
            "Thickness of every panel; it takes volume from the chamber and the line.";
    }
}

/// Where the parts of a geometry sit, in section coordinates (m).
struct Layout {
    /// Back face of the baffle.
    baffle: f64,
    /// Back and front faces of the inner wall.
    wall: [f64; 2],
    /// Top of the shelf: the foot of the baffle.
    shelf_top: f64,
    /// Driver centre, on the baffle's front face.
    centre: P,
}

fn layout(g: &Geometry) -> Layout {
    let shelf_top = g.mouth_h + g.t;
    let front = g.depth - g.recess;
    Layout {
        baffle: front - g.t,
        wall: [g.depth - g.shelf_l - g.t, g.depth - g.shelf_l],
        shelf_top,
        centre: [front, shelf_top + g.driver_pos * (g.height - shelf_top)],
    }
}

fn chamber_outline(g: &Geometry, l: &Layout) -> Vec<P> {
    vec![
        [l.baffle, g.height],
        [0.0, g.height],
        [0.0, g.wall_top],
        [l.wall[1], g.wall_top],
        [l.wall[1], l.shelf_top],
        [l.baffle, l.shelf_top],
    ]
}

fn line_outline(g: &Geometry, l: &Layout) -> Vec<P> {
    vec![
        [0.0, g.wall_top],
        [l.wall[0], g.wall_top],
        [l.wall[0], g.mouth_h],
        [g.depth, g.mouth_h],
        [g.depth, 0.0],
        [0.0, 0.0],
    ]
}

/// Returns the line of geometry `g` for a box `width` wide, as (area, length) along the
/// centre line: the channel down the back, then the channel along the floor. No end
/// corrections; floored so the network stays solvable.
fn segments(g: &Geometry, width: f64) -> [(f64, f64); 2] {
    let back = layout(g).wall[0];
    [
        ((back * width).max(MIN_AREA), (g.wall_top - g.mouth_h / 2.0).max(MIN_LENGTH)),
        ((g.mouth_h * width).max(MIN_AREA), (g.depth - back / 2.0).max(MIN_LENGTH)),
    ]
}

/// Returns the net chamber volume of one cabinet of geometry `g` holding driver `m` (m³),
/// unfloored: negative when the parts overlap.
fn net_volume(g: &Geometry, m: &Mounting) -> f64 {
    shoelace(&chamber_outline(g, &layout(g))) * g.width - m.displacement
}

/// Returns what does not fit in geometry `g` with driver `m`.
fn warnings(g: &Geometry, m: &Mounting) -> Vec<String> {
    let l = layout(g);
    let mut w = Vec::new();
    let (cut, r) = (m.cutout * 1e3, m.cutout / 2.0);
    if g.height - l.shelf_top < m.cutout + 0.02 {
        w.push(format!("Baffle too short for the {cut:.0} mm cutout"));
    } else if l.centre[1] - r < l.shelf_top + 0.01 || l.centre[1] + r > g.height - 0.01 {
        w.push("Driver cutout runs off the baffle".to_owned());
    }
    if g.width < m.cutout + 0.02 {
        w.push(format!("Width ({:.0} mm) too small for the {cut:.0} mm cutout", g.width * 1e3));
    }
    let hits = body_points(l.centre, [0.0, 1.0], [-1.0, 0.0], m, 0.0)
        .iter()
        .any(|&[x, y]| x < 0.0 || y > g.height || y < l.shelf_top || (x < l.wall[1] && y < g.wall_top));
    if hits {
        w.push("Driver body hits the inner wall, the shelf or the back panel".to_owned());
    }
    if l.wall[1] > l.baffle - 0.03 {
        w.push("Inner wall runs into the baffle: lengthen the shelf".to_owned());
    }
    if l.wall[0] < 0.03 {
        w.push("Channel down the back too narrow: shorten the shelf".to_owned());
    }
    if g.wall_top < l.shelf_top + 0.05 {
        w.push("Inner wall must rise above the shelf".to_owned());
    } else if g.height - g.wall_top < 0.9 * l.wall[0] {
        w.push("Gap over the inner wall narrower than the channel: it throttles the line".to_owned());
    }
    if net_volume(g, m) <= 0.0 {
        w.push("Negative volume".to_owned());
    }
    w
}

fn section(g: &Geometry, m: &Mounting, warn: bool) -> Section {
    let l = layout(g);
    let (d, h, t) = (g.depth, g.height, g.t);
    let x_wall = l.wall[0] + t / 2.0;
    let mut wall =
        shape(ShapeKind::Wall, vec![[d, g.mouth_h + t / 2.0], [x_wall, g.mouth_h + t / 2.0], [x_wall, g.wall_top]])
            .of("inner");
    wall.warn = warn;
    let mut shapes = vec![
        shape(ShapeKind::Rear, chamber_outline(g, &l)).of("cavity"),
        shape(ShapeKind::Port, line_outline(g, &l)).of("horn"),
        shape(ShapeKind::Panel, vec![[d, h + t / 2.0], [-t / 2.0, h + t / 2.0], [-t / 2.0, -t / 2.0], [d, -t / 2.0]]),
        shape(ShapeKind::Panel, vec![[l.baffle + t / 2.0, l.shelf_top], [l.baffle + t / 2.0, h]]),
        wall,
    ];
    shapes.extend(driver_shapes(l.centre, [0.0, 1.0], [-1.0, 0.0], m, true).into_iter().map(|s| s.of("woofer")));
    Section {
        view: "Side section: back on the left, front on the right".into(),
        shapes,
        texts: vec![
            Text { text: "back".into(), at: [0.0, -0.03], anchor: [0.0, 0.0] },
            Text { text: "front".into(), at: [d, -0.03], anchor: [1.0, 0.0] },
            Text { text: "mouth".into(), at: [d - 0.02, g.mouth_h / 2.0], anchor: [1.0, 0.5] },
        ],
        mounts: vec![Mount {
            part: Some("woofer".into()),
            centre: l.centre,
            normal: [-1.0, 0.0],
            cutout: m.cutout,
            depth: m.depth,
            z: vec![g.width / 2.0],
        }],
        thickness: t,
        depth: g.width,
        bounds: [-0.05, -0.09, d + 0.08, h + 0.04],
        plan: false,
        front: Front::Right,
    }
}

/// A folded rear-loaded horn: a forward-firing driver on a recessed baffle, its rear chamber
/// loaded by a line that runs down the back and along the floor to a mouth under the baffle.
pub struct Rlh;

impl Enclosure for Rlh {
    fn schema(&self) -> Schema {
        Schema {
            id: "rlh".into(),
            name: "Folded rear-loaded horn".into(),
            description: "A driver fires forward from a recessed baffle. Its rear chamber opens over an inner \
                          wall into a channel that runs down the back panel, then forward along the floor to a \
                          full-width mouth under the baffle. Cone and mouth both radiate at the front."
                .into(),
            params: Geometry::schema(),
            presets: vec![Preset { name: "Default".into(), values: Geometry::default().values() }],
        }
    }

    fn build(&self, values: &Values, driver: &DriverSpec, drive: &Drive, losses: &Losses) -> Build {
        let g = Geometry::from_values(values);
        let m = driver.mounting();
        let n = drive.cabinets.max(1);
        let n_f = f64::from(n);
        let volume = net_volume(&g, &m).max(1e-4);
        let [(s1, l1), (s2, l2)] = segments(&g, g.width);
        let ducts = [(s1 * n_f, l1 + INNER_END * (s1 / PI).sqrt()), (s2 * n_f, l2)];
        let side = Some(s2 / g.width);
        let mouth_end = flange_end(ducts[1].0, side);
        let acoustic = [ducts[0], (ducts[1].0, ducts[1].1 + mouth_end)];

        let mut net = Net::new(losses);
        let fb = line_tuning(&net.air, volume * n_f, &acoustic);
        let mass = net.air.rho * acoustic.iter().map(|(s, l)| l / s).sum::<f64>();
        net.part("woofer");
        net.driver("outside", "chamber", driver, n);
        net.radiator("outside", driver.sd * 1e-4 * n_f, n, None, "cone");
        net.part("cavity");
        net.chamber("chamber", volume * n_f, "rear chamber");
        net.leak("chamber", volume * n_f, fb);
        net.part("horn");
        let inlet = net.vent_loss("chamber", mass, fb, "line");
        net.duct(&inlet, "bend", ducts[0].0, ducts[0].1, "line, down the back");
        net.duct("bend", "mouth", ducts[1].0, ducts[1].1, "line, along the floor");
        net.radiator("mouth", ducts[1].0, 1, side, "mouth");

        let warnings = warnings(&g, &m);
        let l = layout(&g);
        let voltage = drive.voltage(driver, 1);
        Build {
            network: net.finish(),
            voltage,
            section: section(&g, &m, !warnings.is_empty()),
            handles: vec![
                Handle {
                    id: "wall top".into(),
                    at: [l.wall[0] + g.t / 2.0, g.wall_top],
                    axis: HandleAxis::Free,
                    help: "Top of the inner wall: shelf length and throat height.".into(),
                },
                Handle {
                    id: "baffle foot".into(),
                    at: [g.depth - g.recess, l.shelf_top],
                    axis: HandleAxis::Free,
                    help: "Front foot of the baffle: baffle recess and mouth height.".into(),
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
                        (g.depth + g.t) * 1e3
                    ),
                ),
                readout("Rear chamber", format!("{}, tuned {} with the line", litres(volume), hz(fb))),
                readout("Line", format!("{:.0} cm long, throat {}, mouth {}", (l1 + l2) * 100.0, cm2(s1), cm2(s2))),
                drive_readout(voltage, driver, 1),
            ],
            warnings,
        }
    }

    fn drag(&self, handle: &str, x: f64, y: f64, values: &Values, _: &DriverSpec) -> Values {
        let g = Geometry::from_values(values);
        let shelf_top = g.mouth_h + g.t;
        let g = match handle {
            "wall top" => Geometry {
                shelf_l: (g.depth - x - g.t / 2.0).clamp(0.08, (g.depth - g.t - 0.03).max(0.08)),
                wall_top: y.clamp(shelf_top + 0.02, (g.height - 0.02).max(shelf_top + 0.02)),
                ..g
            },
            "baffle foot" => Geometry {
                recess: (g.depth - x).clamp(0.0, (g.shelf_l - g.t - 0.03).clamp(0.0, 0.15)),
                mouth_h: (y - g.t).clamp(0.04, (g.wall_top - g.t - 0.02).max(0.04)),
                ..g
            },
            "front top" => Geometry {
                depth: x.clamp((g.shelf_l + g.t + 0.03).max(0.3), 1.2),
                height: y.clamp((g.wall_top + 0.02).max(0.4), 1.3),
                ..g
            },
            _ => g,
        };
        g.values()
    }
}
