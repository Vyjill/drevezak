//! Rog Mogale's X1: a parallel 6th-order bandpass with both vents as full-width slots on a
//! plain front. Port of `prototypes/simu_caissons/models/x1.py`.
//!
//! Side section, x from the back to the front, y from the floor up. A dividing wall runs
//! from the back wall (the shelf), then slopes down onto the inner end of the bottom slot
//! duct's top panel. The driver sits on the slope, cone down. N drivers side by side, and
//! N cabinets packed together, make one N times wider box (no air crosses the planes
//! between drivers); slot end corrections stay those of one driver's width.

use crate::Enclosure;
use crate::build::{Build, Drive, Front, Handle, HandleAxis, Losses, Mount, Net, Section, ShapeKind, Text, Vent};
use crate::build::{drive_readout, hz, litres, readout};
use crate::driver::{DriverSpec, Mounting};
use crate::geometry::{P, add, body_points, driver_shapes, mul, norm, rect, shape, shoelace, sub};
use crate::params::{Preset, Schema, Values, count, parameters};

parameters! {
    /// Internal dimensions (m); defaults follow Rog Mogale's X1 drawing (18 mm ply).
    Geometry {
        length: Mm [0.4, 1.2] = 0.764, "Box (internal)", "Depth, back to front",
            "Internal depth from the back wall to the front face.";
        height: Mm [0.45, 1.1] = 0.734, "Box (internal)", "Height", "Internal height, floor to top panel.";
        width: Mm [0.48, 0.8] = 0.570, "Box (internal)", "Width per driver",
            "Internal width for each driver. Drivers side by side widen the box by this much each.";
        drivers: Count [1.0, 2.0] = 2.0, "Box (internal)", "Drivers side by side",
            "Drivers per cabinet, side by side on the slope, wired in parallel. 2 is the double X1.";
        shelf_y: Mm [0.15, 1.05] = 0.632, "Dividing wall and driver", "Shelf height",
            "Height of the shelf: the horizontal start of the dividing wall, at the back.";
        shelf_x: Mm [0.0, 0.9] = 0.234, "Dividing wall and driver", "Shelf length",
            "Where the shelf turns into the slope, from the back wall.";
        driver_pos: Percent [0.2, 0.8] = 0.5, "Dividing wall and driver", "Driver along slope",
            "Driver centre along the slope: 0 % at the shelf end, 100 % at the bottom duct.";
        top_slot_h: Mm [0.02, 0.25] = 0.100, "Top slot (magnet chamber vent)", "Height",
            "Height of the slot under the top panel, venting the magnet chamber.";
        top_slot_l: Mm [0.018, 0.7] = 0.100, "Top slot (magnet chamber vent)", "Duct length",
            "Length of the top slot duct, from the front face.";
        bot_slot_h: Mm [0.02, 0.25] = 0.080, "Bottom slot (cone chamber vent)", "Height",
            "Height of the slot along the floor, venting the cone chamber.";
        bot_slot_l: Mm [0.018, 0.9] = 0.420, "Bottom slot (cone chamber vent)", "Duct length",
            "Length of the bottom slot duct, from the front face. The slope lands on its inner end.";
        t: Mm [0.009, 0.04] = 0.018, "Construction", "Panel thickness",
            "Thickness of every panel; it takes volume from the chambers.";
    }
}

/// Net volumes of the X1 geometry and what does not fit.
#[derive(Clone, Debug, PartialEq)]
pub struct Volumes {
    /// Magnet side, net (m³).
    pub upper: f64,
    /// Cone side, net (m³).
    pub lower: f64,
    pub slope_len: f64,
    /// Degrees below horizontal.
    pub slope_angle: f64,
    pub warnings: Vec<String>,
}

/// Returns where the slope of `g` lands: on the inner end of the bottom duct's top panel.
fn slope_end(g: &Geometry) -> P {
    [g.length - g.bot_slot_l, g.bot_slot_h + g.t / 2.0]
}

/// Returns the slope's length, unit vector down it, upward normal and the driver centre.
fn slope_geometry(g: &Geometry) -> (f64, P, P, P) {
    let shelf = [g.shelf_x, g.shelf_y];
    let delta = sub(slope_end(g), shelf);
    let length = norm(delta);
    let d = mul(delta, 1.0 / length);
    let n = [-d[1], d[0]];
    (length, d, n, add(shelf, mul(d, g.driver_pos * length)))
}

/// Returns true if driver `m`'s body clears the top panel, the front wall and the top slot duct.
fn driver_fits(g: &Geometry, m: &Mounting) -> bool {
    let (_, d, n, c) = slope_geometry(g);
    body_points(c, d, n, m, 0.0).iter().all(|&[x, y]| {
        !(x > g.length - g.t / 2.0 || x < g.t / 2.0 || y > g.height - g.t / 2.0)
            && !(x > g.length - g.top_slot_l - g.t && y > g.height - g.top_slot_h - 1.5 * g.t)
    })
}

/// Computes the net chamber volumes for `n` drivers `m` side by side in geometry `g`: pass
/// the drivers of one cabinet for one cabinet, of the whole array for the array. If a part
/// does not fit, a message is added to `warnings`; volumes are floored at 0.1 L.
pub fn volumes(g: &Geometry, n: u32, m: &Mounting) -> Volumes {
    let n_f = f64::from(n);
    let width = g.width * n_f;
    let (length, dvec, _, _) = slope_geometry(g);
    let wall_len = g.shelf_x + length;
    let [ex, ey] = slope_end(g);
    let duct_top = g.bot_slot_h + g.t;
    let (l, h, t) = (g.length, g.height, g.t);
    let upper_area = shoelace(&[
        [0.0, h],
        [l, h],
        [l, duct_top],
        [ex, duct_top],
        [ex, ey],
        [g.shelf_x, g.shelf_y],
        [0.0, g.shelf_y],
    ]) - t * wall_len / 2.0
        - (g.top_slot_h + t) * g.top_slot_l;
    let lower_area =
        shoelace(&[[0.0, 0.0], [ex, 0.0], [ex, ey], [g.shelf_x, g.shelf_y], [0.0, g.shelf_y]]) - t * wall_len / 2.0;
    let vu = upper_area * width - m.displacement * n_f;
    let vl = lower_area * width;

    let mut w = Vec::new();
    let cut = m.cutout * 1e3;
    if length < m.cutout + 0.04 {
        w.push(format!("Slope too short for the {cut:.0} mm cutout"));
    } else {
        let along = g.driver_pos * length;
        if along < m.cutout / 2.0 + 0.02 || length - along < m.cutout / 2.0 + 0.02 {
            w.push("Driver cutout runs off the slope".to_owned());
        }
    }
    if g.width < m.cutout + 2.0 * t {
        w.push(format!(
            "Width per driver ({:.0} mm) too small for the {cut:.0} mm cutout: needs ≥ {:.0} mm",
            g.width * 1e3,
            (m.cutout + 2.0 * t) * 1e3
        ));
    }
    if !driver_fits(g, m) {
        w.push("Driver body hits the top panel, the front wall or the top slot duct".to_owned());
    }
    let y_at = |x: f64| {
        if x <= g.shelf_x || dvec[0] <= 0.0 {
            g.shelf_y
        } else {
            g.shelf_y + (x.min(ex) - g.shelf_x) * dvec[1] / dvec[0]
        }
    };
    if y_at(l - g.top_slot_l) > h - g.top_slot_h - 1.5 * t {
        w.push("Top slot duct runs into the baffle".to_owned());
    }
    if ey >= g.shelf_y - 0.02 {
        w.push("Slope must go down towards the bottom duct".to_owned());
    }
    if g.shelf_x >= ex - 0.05 {
        w.push("Shelf reaches the bottom duct".to_owned());
    }
    if vu <= 0.0 || vl <= 0.0 {
        w.push("Negative volume".to_owned());
    }
    Volumes {
        upper: vu.max(1e-4),
        lower: vl.max(1e-4),
        slope_len: length,
        slope_angle: (-dvec[1]).atan2(dvec[0]).to_degrees(),
        warnings: w,
    }
}

/// The two vents of geometry `g` for `n` drivers side by side: (top, bottom). The slots of
/// all drivers join into one opening each.
pub(crate) fn vents(g: &Geometry, n: u32) -> (Vent, Vent) {
    let slot = |h: f64, l: f64| Vent { area_one: h * g.width, count: n, length: l, group: n, side: Some(h) };
    (slot(g.top_slot_h, g.top_slot_l), slot(g.bot_slot_h, g.bot_slot_l))
}

fn section(g: &Geometry, m: &Mounting, drivers: u32, warn: bool) -> Section {
    let (l, h, t) = (g.length, g.height, g.t);
    let [ex, ey] = slope_end(g);
    let (th, tl, bh) = (g.top_slot_h, g.top_slot_l, g.bot_slot_h);
    let (_, d, n, c) = slope_geometry(g);
    let mut wall = shape(ShapeKind::Wall, vec![[0.0, g.shelf_y], [g.shelf_x, g.shelf_y], [ex, ey]]).of("divider");
    wall.warn = warn;
    let mut shapes = vec![
        shape(ShapeKind::Rear, rect(0.0, 0.0, l, h)).of("magnet"),
        shape(ShapeKind::Front, vec![[0.0, 0.0], [ex, 0.0], [ex, ey], [g.shelf_x, g.shelf_y], [0.0, g.shelf_y]])
            .of("cone"),
        shape(ShapeKind::Port, rect(l - tl, h - th, l, h)).of("top_slot"),
        shape(ShapeKind::Port, rect(ex, 0.0, l, bh)).of("bottom_slot"),
        shape(ShapeKind::Wall, vec![[l - tl, h - th - t / 2.0], [l, h - th - t / 2.0]]),
        shape(ShapeKind::Wall, vec![[ex, bh + t / 2.0], [l, bh + t / 2.0]]),
        shape(
            ShapeKind::Panel,
            vec![[l + t, h + t / 2.0], [-t / 2.0, h + t / 2.0], [-t / 2.0, -t / 2.0], [l + t, -t / 2.0]],
        ),
        shape(ShapeKind::Panel, vec![[l + t / 2.0, bh], [l + t / 2.0, h - th]]),
        wall,
    ];
    shapes.extend(driver_shapes(c, d, n, m, true).into_iter().map(|s| s.of("woofer")));
    Section {
        view: "Side section: back on the left, front on the right".into(),
        shapes,
        texts: vec![
            Text { text: "back".into(), at: [0.0, -0.03], anchor: [0.0, 0.0] },
            Text { text: "front".into(), at: [l, -0.03], anchor: [1.0, 0.0] },
        ],
        mounts: vec![Mount {
            part: Some("woofer".into()),
            centre: c,
            normal: n,
            cutout: m.cutout,
            depth: m.depth,
            z: (0..drivers).map(|i| g.width * (f64::from(i) + 0.5)).collect(),
        }],
        thickness: t,
        depth: g.width * f64::from(drivers),
        bounds: [-0.05, -0.09, l + 0.08, h + 0.04],
        plan: false,
        front: Front::Right,
    }
}

/// Rog Mogale's X1 layout.
pub struct X1;

impl Enclosure for X1 {
    fn schema(&self) -> Schema {
        let preset = |name: &str, g: Geometry| Preset { name: name.into(), values: g.values() };
        let d = Geometry::default();
        Schema {
            id: "x1".into(),
            name: "X1 (parallel 6th-order bandpass, slot vents)".into(),
            description: "Rog Mogale's X1 layout: a sloped dividing wall splits the box into a cone chamber \
                          and a magnet chamber, each vented by a full-width slot on the front."
                .into(),
            params: Geometry::schema(),
            presets: vec![
                preset("Rog Mogale's drawing", d),
                preset(
                    "Rog's box size: most output",
                    Geometry {
                        shelf_y: 0.313,
                        shelf_x: 0.010,
                        driver_pos: 0.50,
                        top_slot_h: 0.093,
                        top_slot_l: 0.499,
                        bot_slot_h: 0.075,
                        bot_slot_l: 0.120,
                        ..d
                    },
                ),
                preset(
                    "Taller box: flatter",
                    Geometry {
                        length: 0.695,
                        height: 0.872,
                        shelf_y: 0.381,
                        shelf_x: 0.035,
                        driver_pos: 0.51,
                        top_slot_h: 0.070,
                        top_slot_l: 0.301,
                        bot_slot_h: 0.094,
                        bot_slot_l: 0.269,
                        ..d
                    },
                ),
            ],
        }
    }

    fn build(&self, values: &Values, driver: &DriverSpec, drive: &Drive, losses: &Losses) -> Build {
        let g = Geometry::from_values(values);
        let m = driver.mounting();
        let per_cabinet = count(g.drivers);
        let n = per_cabinet * drive.cabinets.max(1);
        let all = volumes(&g, n, &m);
        let mut net = Net::new(losses);
        let (top, bottom) = vents(&g, n);
        let (f_top, f_bottom) = (top.tuning(&net.air, all.upper), bottom.tuning(&net.air, all.lower));
        net.part("woofer");
        net.driver("cone chamber", "magnet chamber", driver, n);
        net.part("cone");
        net.chamber("cone chamber", all.lower, "cone chamber");
        net.leak("cone chamber", all.lower, f_bottom);
        net.part("bottom_slot");
        net.vent("cone chamber", &bottom, f_bottom, "bottom slot");
        net.part("magnet");
        net.chamber("magnet chamber", all.upper, "magnet chamber");
        net.leak("magnet chamber", all.upper, f_top);
        net.part("top_slot");
        net.vent("magnet chamber", &top, f_top, "top slot");

        let one = volumes(&g, per_cabinet, &m);
        let [ex, ey] = slope_end(&g);
        let voltage = drive.voltage(driver, per_cabinet);
        Build {
            network: net.finish(),
            voltage,
            section: section(&g, &m, per_cabinet, !one.warnings.is_empty()),
            handles: vec![
                Handle {
                    id: "shelf".into(),
                    at: [g.shelf_x, g.shelf_y],
                    axis: HandleAxis::Free,
                    help: "Where the shelf turns into the slope: shelf length and height.".into(),
                },
                Handle {
                    id: "slope end".into(),
                    at: [ex, ey],
                    axis: HandleAxis::Free,
                    help: "Inner top corner of the bottom slot duct: duct length and slot height.".into(),
                },
            ],
            readouts: vec![
                readout(
                    "Cabinet (inside)",
                    format!(
                        "{:.0} × {:.0} × {:.0} mm",
                        g.length * 1e3,
                        g.height * 1e3,
                        g.width * f64::from(per_cabinet) * 1e3
                    ),
                ),
                readout("Slope", format!("{:.1}° below horizontal, {:.1} cm", one.slope_angle, one.slope_len * 100.0)),
                readout("Cone chamber", format!("{}, tuned {}", litres(one.lower), hz(f_bottom))),
                readout("Magnet chamber", format!("{}, tuned {}", litres(one.upper), hz(f_top))),
                drive_readout(voltage, driver, per_cabinet),
            ],
            warnings: one.warnings,
        }
    }

    fn drag(&self, handle: &str, x: f64, y: f64, values: &Values, _: &DriverSpec) -> Values {
        let g = Geometry::from_values(values);
        let g = match handle {
            "shelf" => Geometry {
                shelf_x: x.clamp(0.0, (g.length - 0.06).max(0.0)),
                shelf_y: y.clamp(0.05, (g.height - 0.02).max(0.05)),
                ..g
            },
            "slope end" => Geometry {
                bot_slot_l: (g.length - x).clamp(g.t, (g.length - 0.05).max(g.t)),
                bot_slot_h: (y - g.t / 2.0).clamp(0.02, (g.height / 2.0).max(0.02)),
                ..g
            },
            _ => g,
        };
        g.values()
    }
}
