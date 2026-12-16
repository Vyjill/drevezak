//! A split-path paraflex: two quarter-wave paths, one on each face of the cone, joining
//! before one shared mouth.
//!
//! - Long path (cone side): the cone fires into a shallow chamber behind the partition. The
//!   air leaves through two openings either side of a centre stub, runs along the back
//!   panel, down both sides, and back in under the inner walls to the mouth zone.
//! - Short path (magnet side): the bay between the inner walls, straight onto the mouth zone.
//!
//! Top view: x across the width, y from the front (the mouth) to the back panel; the section
//! is extruded over the internal height. Both halves of the long path merge into one path of
//! twice the area. Every channel is an exact duct along its centre line; the cone chamber is
//! lumped, and the mouth zone, where both paths meet, is one node. The driver's displacement
//! narrows the bay. N cabinets stacked make one N times taller: the mouths join into one.

use drevezak_core::acoustics::flange_end;

use crate::Enclosure;
use crate::build::{Build, Drive, Front, Handle, HandleAxis, Losses, Mount, Net, Section, ShapeKind, Text};
use crate::build::{cm2, drive_readout, hz, line_tuning, litres, readout};
use crate::driver::{DriverSpec, Mounting};
use crate::geometry::{P, body_points, driver_shapes, rect, shape};
use crate::params::{Preset, Schema, Values, parameters};

const MIN_AREA: f64 = 1e-5;
const MIN_LENGTH: f64 = 1e-4;
/// Along the partition, and from the driver to its magnet: the driver fires towards the back.
const ALONG: P = [1.0, 0.0];
const TO_MAGNET: P = [0.0, -1.0];

parameters! {
    /// Internal dimensions (m) and the channels of the long path.
    Geometry {
        width: Mm [0.3, 1.2] = 0.60, "Box (internal)", "Width", "Internal width, side panel to side panel.";
        depth: Mm [0.3, 1.2] = 0.56, "Box (internal)", "Depth, front to back",
            "Internal depth from the front panel to the back panel.";
        height: Mm [0.2, 1.0] = 0.45, "Box (internal)", "Height",
            "Internal height. Every channel, and the mouth, spans all of it.";
        side_w: Mm [0.03, 0.3] = 0.09, "Long path (cone side)", "Side channel width",
            "Width of the channels down both sides, between the side panels and the inner walls.";
        back_h: Mm [0.03, 0.3] = 0.10, "Long path (cone side)", "Back channel depth",
            "Depth of the channel along the back panel, between it and the flanges.";
        opening: Mm [0.02, 0.4] = 0.10, "Long path (cone side)", "Opening width",
            "Width of each of the two openings from the cone chamber into the back channel, either side of the centre stub.";
        front_gap: Mm [0.03, 0.3] = 0.08, "Long path (cone side)", "Return gap",
            "Gap between the inner walls' front ends and the front panel, where the long path turns in to the mouth.";
        chamber_d: Mm [0.03, 0.3] = 0.10, "Driver", "Cone chamber depth",
            "Depth of the chamber the cone fires into, between the partition and the flanges.";
        t: Mm [0.009, 0.04] = 0.018, "Construction", "Panel thickness", "Thickness of every panel.";
    }
}

/// Where the parts of a geometry sit, in section coordinates (m).
struct Layout {
    /// x of the inner walls' inner faces: the bay, the partition and the mouth span between.
    bay: [f64; 2],
    /// x of the left flange's end: the left edge of the left opening.
    flange_end: f64,
    /// y of the flanges' faces: cone-chamber side, back-channel side.
    flange: [f64; 2],
    /// y of the partition's cone-side face, where the driver is mounted.
    partition: f64,
    /// Driver centre on the partition.
    centre: P,
}

fn layout(g: &Geometry) -> Layout {
    let flange_back = g.depth - g.back_h;
    let partition = flange_back - g.t - g.chamber_d;
    Layout {
        bay: [g.side_w + g.t, g.width - g.side_w - g.t],
        flange_end: g.width / 2.0 - g.t / 2.0 - g.opening,
        flange: [flange_back - g.t, flange_back],
        partition,
        centre: [g.width / 2.0, partition],
    }
}

/// The channels of geometry `g` for cabinets `height` tall in all, as (area, length) along
/// their centre lines, unfloored and without end corrections. `displacement` is the volume
/// the drivers take from the bay.
struct Paths {
    /// Openings, back channel, side channels, return: both halves together.
    long: [(f64, f64); 4],
    /// From the partition to the mouth zone.
    bay: (f64, f64),
    /// From the mouth zone through the front panel.
    mouth: (f64, f64),
}

fn paths(g: &Geometry, l: &Layout, height: f64, displacement: f64) -> Paths {
    let bay_w = l.bay[1] - l.bay[0];
    let bay_l = l.partition - g.t - g.front_gap;
    let x_open = l.flange_end + g.opening / 2.0;
    Paths {
        long: [
            (2.0 * g.opening * height, g.t + g.back_h / 2.0),
            (2.0 * g.back_h * height, x_open - g.side_w / 2.0),
            (2.0 * g.side_w * height, g.depth - g.back_h / 2.0 - g.front_gap / 2.0),
            (2.0 * g.front_gap * height, g.side_w / 2.0 + g.t),
        ],
        bay: (bay_w * height - displacement / bay_l.max(MIN_LENGTH), bay_l),
        mouth: (bay_w * height, g.front_gap + g.t),
    }
}

fn floored((area, length): (f64, f64)) -> (f64, f64) {
    (area.max(MIN_AREA), length.max(MIN_LENGTH))
}

/// Returns what does not fit in geometry `g` with driver `m`.
fn warnings(g: &Geometry, l: &Layout, m: &Mounting) -> Vec<String> {
    let mut w = Vec::new();
    let cut = m.cutout * 1e3;
    let bay_w = l.bay[1] - l.bay[0];
    if bay_w < m.cutout + 0.02 {
        w.push(format!(
            "Partition ({:.0} mm between the inner walls) too narrow for the {cut:.0} mm cutout",
            bay_w * 1e3
        ));
    }
    if g.height < m.cutout + 0.02 {
        w.push(format!("Height ({:.0} mm) too small for the {cut:.0} mm cutout", g.height * 1e3));
    }
    if l.flange_end < l.bay[0] {
        w.push("Openings wider than the room between the inner walls: narrow them".to_owned());
    }
    if l.partition - g.t - g.front_gap < 0.02 {
        w.push("No room for the bay: the partition reaches the return gap".to_owned());
    } else if body_points(l.centre, ALONG, TO_MAGNET, m, 0.0)
        .iter()
        .any(|&[x, y]| y < 0.0 || x < l.bay[0] || x > l.bay[1])
    {
        w.push("Driver body runs into the front panel or the inner walls".to_owned());
    }
    w
}

fn section(g: &Geometry, l: &Layout, m: &Mounting, warn: bool) -> Section {
    let (w, d, t) = (g.width, g.depth, g.t);
    let [b0, b1] = l.bay;
    let [f0, f1] = l.flange;
    let (s, gap, p) = (g.side_w, g.front_gap, l.partition);
    let flange_y = f1 - t / 2.0;
    let mut walls = vec![
        shape(ShapeKind::Wall, vec![[s + t / 2.0, gap], [s + t / 2.0, flange_y], [l.flange_end, flange_y]]),
        shape(ShapeKind::Wall, vec![[w - s - t / 2.0, gap], [w - s - t / 2.0, flange_y], [w - l.flange_end, flange_y]]),
    ];
    for wall in &mut walls {
        wall.warn = warn;
        wall.part = Some("inner_walls".into());
    }
    let mut shapes = vec![
        shape(ShapeKind::Port, rect(0.0, f1, w, d)).of("long_path"),
        shape(ShapeKind::Port, rect(l.flange_end, f0, w / 2.0 - t / 2.0, f1)).of("long_path"),
        shape(ShapeKind::Port, rect(w / 2.0 + t / 2.0, f0, w - l.flange_end, f1)).of("long_path"),
        shape(ShapeKind::Port, rect(0.0, 0.0, s, f1)).of("long_path"),
        shape(ShapeKind::Port, rect(w - s, 0.0, w, f1)).of("long_path"),
        shape(ShapeKind::Port, rect(s, 0.0, b0, gap)).of("long_path"),
        shape(ShapeKind::Port, rect(b1, 0.0, w - s, gap)).of("long_path"),
        shape(ShapeKind::Port, rect(b0, -t, b1, gap)).of("mouth"),
        shape(ShapeKind::Front, rect(b0, p, b1, f0)).of("cone_chamber"),
        shape(ShapeKind::Rear, rect(b0, gap, b1, p - t)).of("short_path"),
        shape(
            ShapeKind::Panel,
            vec![
                [b0, -t / 2.0],
                [-t / 2.0, -t / 2.0],
                [-t / 2.0, d + t / 2.0],
                [w + t / 2.0, d + t / 2.0],
                [w + t / 2.0, -t / 2.0],
                [b1, -t / 2.0],
            ],
        ),
        shape(ShapeKind::Wall, vec![[b0, p - t / 2.0], [b1, p - t / 2.0]]).of("partition_wall"),
        shape(ShapeKind::Wall, vec![[w / 2.0, d], [w / 2.0, f1]]).of("stub"),
    ];
    shapes.extend(walls);
    shapes.extend(driver_shapes(l.centre, ALONG, TO_MAGNET, m, true).into_iter().map(|s| s.of("woofer")));
    Section {
        view: "Top view: back at the top, mouth at the bottom".into(),
        shapes,
        texts: vec![
            Text { text: "back".into(), at: [w / 2.0, d + t + 0.01], anchor: [0.5, 1.0] },
            Text { text: "mouth".into(), at: [w / 2.0, -t - 0.01], anchor: [0.5, 0.0] },
        ],
        mounts: vec![Mount {
            part: Some("woofer".into()),
            centre: l.centre,
            normal: TO_MAGNET,
            cutout: m.cutout,
            depth: m.depth,
            z: vec![g.height / 2.0],
        }],
        thickness: t,
        depth: g.height,
        bounds: [-0.05, -0.08, w + 0.05, d + 0.08],
        plan: true,
        front: Front::Down,
    }
}

/// A split-path paraflex: a short path on the magnet side and a long folded one, split in two,
/// on the cone side, meeting at one mouth.
pub struct Paraflex;

impl Enclosure for Paraflex {
    fn schema(&self) -> Schema {
        Schema {
            id: "paraflex".into(),
            name: "Split-path paraflex".into(),
            description: "Two quarter-wave paths meet at one mouth. The cone fires into a shallow chamber; from \
                          there a long path, split in two, runs along the back and down both sides. The magnet \
                          side opens onto the mouth through a short bay. Shown from above."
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
        let n_f = f64::from(n);
        let p = paths(&g, &l, g.height * n_f, m.displacement * n_f);
        let long = p.long.map(floored);
        let (bay, mouth) = (floored(p.bay), floored(p.mouth));
        let one_chamber = (l.bay[1] - l.bay[0]) * g.chamber_d * g.height;
        let volume = one_chamber.max(1e-4) * n_f;

        let mut net = Net::new(losses);
        let air = net.air;
        let side = Some(mouth.0 / (g.height * n_f));
        let mouth_end = (mouth.0, mouth.1 + flange_end(mouth.0, side));
        let long_line: Vec<_> = long.iter().copied().chain([mouth_end]).collect();
        let short_line = [bay, mouth_end];
        let mass = |line: &[(f64, f64)]| air.rho * line.iter().map(|(s, l)| l / s).sum::<f64>();
        let f_long = line_tuning(&air, volume, &long_line);
        let f_short = air.c / (4.0 * (bay.1 + mouth_end.1));

        net.part("woofer");
        net.driver("cone chamber", "bay", driver, n);
        net.part("cone_chamber");
        net.chamber("cone chamber", volume, "cone chamber");
        net.leak("cone chamber", volume, f_long);
        net.part("long_path");
        let inlet = net.vent_loss("cone chamber", mass(&long_line), f_long, "long path");
        net.duct(&inlet, "back channel", long[0].0, long[0].1, "openings");
        net.duct("back channel", "side channels", long[1].0, long[1].1, "along the back");
        net.duct("side channels", "return", long[2].0, long[2].1, "down the sides");
        net.duct("return", "mouth zone", long[3].0, long[3].1, "return");
        net.part("short_path");
        let bay_inlet = net.vent_loss("bay", mass(&short_line), f_short, "short path");
        net.duct(&bay_inlet, "mouth zone", bay.0, bay.1, "bay");
        net.part("mouth");
        net.duct("mouth zone", "mouth", mouth.0, mouth.1, "mouth");
        net.radiator("mouth", mouth.0, 1, side, "mouth");

        let warnings = warnings(&g, &l, &m);
        let length = |line: &[(f64, f64)]| line.iter().map(|(_, l)| l).sum::<f64>() * 100.0;
        let voltage = drive.voltage(driver, 1);
        Build {
            network: net.finish(),
            voltage,
            section: section(&g, &l, &m, !warnings.is_empty()),
            handles: vec![
                Handle {
                    id: "back corner".into(),
                    at: [g.width, g.depth],
                    axis: HandleAxis::Free,
                    help: "Inside back corner: width and depth of the box.".into(),
                },
                Handle {
                    id: "flange end".into(),
                    at: [l.flange_end, l.flange[1] - g.t / 2.0],
                    axis: HandleAxis::Free,
                    help: "End of the left flange: opening width and back channel depth.".into(),
                },
                Handle {
                    id: "inner wall end".into(),
                    at: [g.side_w + g.t / 2.0, g.front_gap],
                    axis: HandleAxis::Free,
                    help: "Front end of the left inner wall: side channel width and return gap.".into(),
                },
                Handle {
                    id: "partition".into(),
                    at: [l.bay[0] + 0.03, l.partition - g.t / 2.0],
                    axis: HandleAxis::Vertical,
                    help: "The partition the driver sits on: depth of the cone chamber.".into(),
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
                readout("Cone chamber", litres(one_chamber)),
                readout(
                    "Long path (cone side)",
                    format!("{:.0} cm, split in two; resonates with the chamber at {}", length(&long_line), hz(f_long)),
                ),
                readout(
                    "Short path (magnet side)",
                    format!("{:.0} cm; quarter wave {}", length(&short_line), hz(f_short)),
                ),
                readout("Mouth", cm2(p.mouth.0 / n_f)),
                drive_readout(voltage, driver, 1),
            ],
            warnings,
        }
    }

    fn drag(&self, handle: &str, x: f64, y: f64, values: &Values, _: &DriverSpec) -> Values {
        let g = Geometry::from_values(values);
        let g = match handle {
            "back corner" => Geometry { width: x.clamp(0.3, 1.2), depth: y.clamp(0.3, 1.2), ..g },
            "flange end" => Geometry {
                opening: (g.width / 2.0 - g.t / 2.0 - x).clamp(0.02, 0.4),
                back_h: (g.depth - g.t / 2.0 - y).clamp(0.03, 0.3),
                ..g
            },
            "inner wall end" => {
                Geometry { side_w: (x - g.t / 2.0).clamp(0.03, 0.3), front_gap: y.clamp(0.03, 0.3), ..g }
            }
            "partition" => Geometry { chamber_d: (g.depth - g.back_h - 1.5 * g.t - y).clamp(0.03, 0.3), ..g },
            _ => g,
        };
        g.values()
    }
}
