//! Volume-first classic enclosures: sealed, vented, 4th- and 6th-order bandpass.
//!
//! Net volumes and tunings are the parameters, as in WinISD and Hornresp. The box shape
//! comes from two proportions (height / width, depth / width), so the section and the 3D
//! view still work. Chambers sit one behind the other, back to front:
//! - one chamber (sealed, vented): drivers on the front baffle, cones radiating outside;
//! - two chambers (bandpass): drivers on the partition, magnets in the rear chamber.
//!
//! Vents are round ports at the bottom of the panel in front of (or behind) their chamber;
//! their length follows from the tuning. Gross volume = net volume + driver displacement
//! (in the magnets' chamber) + the ports' outer volume.

use std::f64::consts::PI;

use drevezak_core::Air;

use crate::Enclosure;
use crate::build::{
    Build, Drive, Front, Handle, HandleAxis, Losses, Mount, Net, Readout, Section, Shape, ShapeKind, Text,
};
use crate::build::{Vent, drive_readout, hz, litres, mm, readout, vent_length};
use crate::driver::{DriverSpec, Mounting};
use crate::geometry::{complement, driver_shapes, rect, shape, spread};
use crate::params::{Preset, Schema, Values, count, parameters};
use crate::wedge::sealed_resonance;

/// Wall thickness of a port tube, counted in its outer volume (m).
const PORT_WALL: f64 = 0.005;
/// Gap between the floor and the ports (m).
const PORT_GAP: f64 = 0.02;

/// `count` round ports of inner diameter `d`, tuning their chamber to `fb`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Port {
    d: f64,
    count: u32,
    fb: f64,
}

impl Port {
    fn area_one(&self) -> f64 {
        PI * self.d * self.d / 4.0
    }

    /// Returns the tube length tuning net volume `volume` to `fb`, before flooring.
    fn raw_length(&self, air: &Air, volume: f64) -> f64 {
        vent_length(air, volume, self.fb, self.area_one(), self.count)
    }

    /// Returns the tube length for net volume `volume`: at least the panel thickness `t`.
    fn length(&self, air: &Air, volume: f64, t: f64) -> f64 {
        self.raw_length(air, volume).max(t)
    }

    /// Returns the outer volume of the tubes for net volume `volume`.
    fn outer_volume(&self, air: &Air, volume: f64, t: f64) -> f64 {
        let d = self.d + 2.0 * PORT_WALL;
        f64::from(self.count) * PI * d * d / 4.0 * self.length(air, volume, t)
    }

    /// Returns the vent for `cabinets` cabinets, each port radiating on its own.
    fn vent(&self, air: &Air, volume: f64, t: f64, cabinets: u32) -> Vent {
        Vent {
            area_one: self.area_one(),
            count: self.count * cabinets,
            length: self.length(air, volume, t),
            group: 1,
            side: None,
        }
    }
}

/// One chamber: net volume, its port if vented, and whether the driver magnets sit in it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Chamber {
    volume: f64,
    port: Option<Port>,
    magnets: bool,
}

/// A classic box: chambers back to front (one or two), drivers per cabinet, proportions and
/// panel thickness.
#[derive(Clone, Debug, PartialEq)]
struct Layout {
    chambers: Vec<Chamber>,
    drivers: u32,
    height_ratio: f64,
    depth_ratio: f64,
    t: f64,
}

/// A layout's dimensions: internal width and height, the internal depth of each chamber.
#[derive(Clone, Debug, PartialEq)]
struct Dims {
    w: f64,
    h: f64,
    depths: Vec<f64>,
}

impl Chamber {
    fn gross(&self, air: &Air, t: f64, displacement: f64) -> f64 {
        self.volume
            + displacement * f64::from(self.magnets)
            + self.port.map_or(0.0, |p| p.outer_volume(air, self.volume, t))
    }

    /// Returns this chamber with the net volume that gives gross volume `gross`.
    fn with_gross(&self, air: &Air, t: f64, displacement: f64, gross: f64) -> Self {
        let mut c = Self { volume: (gross - displacement * f64::from(self.magnets)).max(1e-3), ..*self };
        for _ in 0..100 {
            let v = (c.volume + gross - c.gross(air, t, displacement)).max(1e-3);
            if (v - c.volume).abs() < 1e-15 {
                break;
            }
            c.volume = v;
        }
        c
    }
}

impl Layout {
    fn displacement(&self, m: &Mounting) -> f64 {
        m.displacement * f64::from(self.drivers)
    }

    fn dims(&self, air: &Air, m: &Mounting) -> Dims {
        let gross: Vec<f64> = self.chambers.iter().map(|c| c.gross(air, self.t, self.displacement(m))).collect();
        let w = (gross.iter().sum::<f64>() / (self.height_ratio * self.depth_ratio)).cbrt();
        let h = self.height_ratio * w;
        Dims { w, h, depths: gross.iter().map(|g| g / (w * h)).collect() }
    }

    /// Returns the layout whose chambers have internal depths `depths` in a box of width `w`
    /// and height `h`.
    fn with_dims(&self, air: &Air, m: &Mounting, w: f64, h: f64, depths: &[f64]) -> Self {
        let chambers = self
            .chambers
            .iter()
            .zip(depths)
            .map(|(c, d)| c.with_gross(air, self.t, self.displacement(m), w * h * d))
            .collect();
        Self { chambers, height_ratio: h / w, depth_ratio: depths.iter().sum::<f64>() / w, ..self.clone() }
    }
}

/// Where the parts of a laid-out box sit in the section (x from the inside of the back panel).
struct Places {
    /// x of the inside face of the front panel.
    front: f64,
    /// x of each chamber's back and front.
    spans: Vec<(f64, f64)>,
    /// y of the ports' bottom; drivers stack above `drivers_from`.
    port_y: f64,
    drivers_from: f64,
}

fn places(l: &Layout, d: &Dims) -> Places {
    let mut spans = Vec::new();
    let mut x = 0.0;
    for (i, depth) in d.depths.iter().enumerate() {
        if i > 0 {
            x += l.t;
        }
        spans.push((x, x + depth));
        x += depth;
    }
    let tallest = l.chambers.iter().filter_map(|c| c.port).map(|p| p.d).fold(0.0, f64::max);
    Places {
        front: x,
        spans,
        port_y: PORT_GAP,
        drivers_from: if tallest > 0.0 { PORT_GAP + tallest + 0.02 } else { 0.0 },
    }
}

/// Returns a vertical panel at centre line `x` from `y0` to `y1`, opened where `port` passes
/// (at `port_y`): solid pieces above and below, and the piece between the ports in 3D only.
fn panel_with_port(x: f64, y0: f64, y1: f64, port: Option<(Port, f64)>, depth: f64, kind: ShapeKind) -> Vec<Shape> {
    let Some((p, port_y)) = port else { return vec![shape(kind, vec![[x, y0], [x, y1]])] };
    let mut between = shape(kind, vec![[x, port_y], [x, port_y + p.d]]);
    between.behind = true;
    between.z = complement(&spread(p.count, p.d, depth), depth);
    vec![shape(kind, vec![[x, y0], [x, port_y]]), shape(kind, vec![[x, port_y + p.d], [x, y1]]), between]
}

/// Names of the chambers and ports of a layout, for labels and read-outs, and the parts they
/// are (see [`crate::ElementSpec::part`]).
struct Names {
    chambers: [&'static str; 2],
    ports: [&'static str; 2],
    parts: [&'static str; 2],
    port_parts: [&'static str; 2],
}

fn build_layout(l: &Layout, names: &Names, driver: &DriverSpec, drive: &Drive, losses: &Losses) -> Build {
    let m = driver.mounting();
    let mut net = Net::new(losses);
    let air = net.air;
    let n = drive.cabinets.max(1);
    let d = dims_checked(l, &air, &m);
    let p = places(l, &d);
    let single = l.chambers.len() == 1;
    let total = l.drivers * n;
    let tunings: Vec<Option<f64>> =
        l.chambers.iter().map(|c| c.port.map(|p| p.vent(&air, c.volume, l.t, 1).tuning(&air, c.volume))).collect();

    // network: cones radiate outside (one chamber) or into the front chamber (bandpass)
    let front_node = if single { "outside" } else { names.chambers[1] };
    net.part("woofer");
    net.driver(front_node, names.chambers[0], driver, total);
    if single {
        net.radiator("outside", driver.sd * 1e-4 * f64::from(total), total, None, "cone");
    }
    for (i, c) in l.chambers.iter().enumerate() {
        let volume = c.volume * f64::from(n);
        let label =
            if c.port.is_none() { format!("{} (sealed)", names.chambers[i]) } else { names.chambers[i].to_owned() };
        net.part(names.parts[i]);
        net.chamber(names.chambers[i], volume, &label);
        if let (Some(port), Some(fb)) = (c.port, tunings[i]) {
            net.leak(names.chambers[i], volume, fb);
            net.part(names.port_parts[i]);
            net.vent(names.chambers[i], &port.vent(&air, c.volume, l.t, n), fb, names.ports[i]);
        }
    }

    // warnings
    let mut warnings = Vec::new();
    let cut = m.cutout * 1e3;
    let baffle = d.h - p.drivers_from;
    if baffle / f64::from(l.drivers) < m.cutout + 0.01 {
        warnings.push(if l.drivers == 1 {
            format!("Baffle too short for the {cut:.0} mm cutout above the ports")
        } else {
            format!("Baffle too short for {} × {cut:.0} mm cutouts above the ports", l.drivers)
        });
    }
    if d.w < m.cutout + 0.01 {
        warnings.push(format!("Box too narrow for the {cut:.0} mm cutout: needs ≥ {:.0} mm inside", cut + 10.0));
    }
    let mount_x = if single { p.front + l.t } else { p.spans[0].1 + l.t };
    if mount_x - m.depth < 0.01 {
        warnings.push(format!(
            "{} too shallow for the {:.0} mm driver depth",
            if single { "Box" } else { "Rear chamber" },
            m.depth * 1e3
        ));
    }
    for (i, c) in l.chambers.iter().enumerate() {
        let Some(port) = c.port else { continue };
        let raw = port.raw_length(&air, c.volume);
        let room = p.spans[i].1 - p.spans[i].0 + l.t - port.d / 2.0;
        if raw < l.t {
            warnings.push(format!(
                "{}: too short to reach {} (would be {}); use smaller or fewer ports",
                capitalise(names.ports[i]),
                hz(port.fb),
                mm(raw)
            ));
        } else if raw > room {
            warnings.push(format!("{} longer than its chamber is deep: it needs a bend", capitalise(names.ports[i])));
        }
        if f64::from(port.count) * (port.d + 2.0 * PORT_WALL + 0.01) > d.w {
            warnings.push(format!("{}s do not fit side by side across the width", capitalise(names.ports[i])));
        }
    }

    let voltage = drive.voltage(driver, l.drivers);
    Build {
        network: net.finish(),
        voltage,
        section: section(l, names, &d, &p, &m, !warnings.is_empty(), &air),
        handles: handles(l, &d, &p, &air),
        readouts: readouts(l, names, &d, driver, &tunings, &air, voltage),
        warnings,
    }
}

/// Returns the dims of `l`, with every chamber depth floored at 1 mm.
fn dims_checked(l: &Layout, air: &Air, m: &Mounting) -> Dims {
    let mut d = l.dims(air, m);
    d.depths.iter_mut().for_each(|x| *x = x.max(1e-3));
    d
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// The port of chamber `i`, its tube's inner end and outer end x, given the panel it goes
/// through: the back panel for the rear chamber of a bandpass, the front panel otherwise.
fn port_ends(l: &Layout, p: &Places, i: usize, air: &Air) -> Option<(Port, f64, f64)> {
    let c = l.chambers[i];
    let port = c.port?;
    let len = port.length(air, c.volume, l.t);
    Some(if i == 0 && l.chambers.len() == 2 {
        (port, len - l.t, -l.t)
    } else {
        (port, p.front + l.t - len, p.front + l.t)
    })
}

fn section(l: &Layout, names: &Names, d: &Dims, p: &Places, m: &Mounting, warn: bool, air: &Air) -> Section {
    let (t, h) = (l.t, d.h);
    let single = l.chambers.len() == 1;
    let mut shapes = vec![shape(ShapeKind::Rear, rect(p.spans[0].0, 0.0, p.spans[0].1, h)).of(names.parts[0])];
    if !single {
        shapes.push(shape(ShapeKind::Front, rect(p.spans[1].0, 0.0, p.spans[1].1, h)).of(names.parts[1]));
    }
    let mut rear_port = None;
    let mut front_port = None;
    for (i, part) in names.port_parts.iter().enumerate().take(l.chambers.len()) {
        if let Some((port, inner, outer)) = port_ends(l, p, i, air) {
            let mut s =
                shape(ShapeKind::Port, rect(inner.min(outer), p.port_y, inner.max(outer), p.port_y + port.d)).of(part);
            s.z = spread(port.count, port.d, d.w);
            shapes.push(s);
            if outer < 0.0 {
                rear_port = Some((port, p.port_y));
            } else {
                front_port = Some((port, p.port_y));
            }
        }
    }
    shapes.push(shape(ShapeKind::Panel, vec![[-t, h + t / 2.0], [p.front + t, h + t / 2.0]]));
    shapes.push(shape(ShapeKind::Panel, vec![[-t, -t / 2.0], [p.front + t, -t / 2.0]]));
    shapes.extend(panel_with_port(-t / 2.0, -t, h + t, rear_port, d.w, ShapeKind::Panel));
    shapes.extend(panel_with_port(p.front + t / 2.0, -t, h + t, front_port, d.w, ShapeKind::Panel));
    if !single {
        let mut wall =
            shape(ShapeKind::Wall, vec![[p.spans[0].1 + t / 2.0, 0.0], [p.spans[0].1 + t / 2.0, h]]).of("partition");
        wall.warn = warn;
        shapes.push(wall);
    }
    let mount_x = if single { p.front + t } else { p.spans[0].1 + t };
    let ys: Vec<f64> = (0..l.drivers)
        .map(|i| p.drivers_from + (h - p.drivers_from) * (f64::from(i) + 0.5) / f64::from(l.drivers))
        .collect();
    let mut mounts = Vec::new();
    for &y in &ys {
        shapes
            .extend(driver_shapes([mount_x, y], [0.0, 1.0], [-1.0, 0.0], m, true).into_iter().map(|s| s.of("woofer")));
        mounts.push(Mount {
            part: Some("woofer".into()),
            centre: [mount_x, y],
            normal: [-1.0, 0.0],
            cutout: m.cutout,
            depth: m.depth,
            z: vec![d.w / 2.0],
        });
    }
    Section {
        view: "Side section: back on the left, front on the right".into(),
        shapes,
        texts: vec![
            Text { text: "back".into(), at: [0.0, -0.03], anchor: [0.0, 0.0] },
            Text { text: "front".into(), at: [p.front, -0.03], anchor: [1.0, 0.0] },
        ],
        mounts,
        thickness: t,
        depth: d.w,
        bounds: [-0.05, -0.09, p.front + 0.08 + if single { 0.04 } else { 0.0 }, h + 0.04],
        plan: false,
        front: Front::Right,
    }
}

fn handles(l: &Layout, d: &Dims, p: &Places, air: &Air) -> Vec<Handle> {
    let mut out = vec![Handle {
        id: "corner".into(),
        at: [p.front, d.h],
        axis: HandleAxis::Free,
        help: "Top front inside corner: box height and depth, width kept. Changes the volumes.".into(),
    }];
    if l.chambers.len() == 2 {
        out.push(Handle {
            id: "partition".into(),
            at: [p.spans[0].1 + l.t / 2.0, d.h - 0.03],
            axis: HandleAxis::Horizontal,
            help: "The partition: shares the box between the two chambers.".into(),
        });
    }
    for i in 0..l.chambers.len() {
        if let Some((port, inner, outer)) = port_ends(l, p, i, air) {
            out.push(Handle {
                id: (if outer < 0.0 { "rear port" } else { "port" }).into(),
                at: [inner, p.port_y + port.d / 2.0],
                axis: HandleAxis::Horizontal,
                help: "Inner end of the port: its length, which sets the tuning.".into(),
            });
        }
    }
    out
}

fn readouts(
    l: &Layout,
    names: &Names,
    d: &Dims,
    driver: &DriverSpec,
    tunings: &[Option<f64>],
    air: &Air,
    voltage: f64,
) -> Vec<Readout> {
    let depth = d.depths.iter().sum::<f64>() + l.t * (d.depths.len() as f64 - 1.0);
    let t2 = 2.0 * l.t;
    let mut out = vec![
        readout("Cabinet (inside)", format!("{:.0} × {:.0} × {:.0} mm (W × H × D)", d.w * 1e3, d.h * 1e3, depth * 1e3)),
        readout(
            "Cabinet (outside)",
            format!("{:.0} × {:.0} × {:.0} mm", (d.w + t2) * 1e3, (d.h + t2) * 1e3, (depth + t2) * 1e3),
        ),
    ];
    for (i, c) in l.chambers.iter().enumerate() {
        let value = match (c.port, tunings[i]) {
            (Some(_), Some(fb)) => format!("{} net, tuned {}", litres(c.volume), hz(fb)),
            _ => {
                let (fc, qtc) = sealed_resonance(driver, c.volume / f64::from(l.drivers));
                format!("{} net, fc {}, Qtc {qtc:.2}", litres(c.volume), hz(fc))
            }
        };
        out.push(readout(&capitalise(names.chambers[i]), value));
        if let Some(port) = c.port {
            out.push(readout(
                &capitalise(names.ports[i]),
                format!("{} × Ø{:.0} mm, {} long", port.count, port.d * 1e3, mm(port.length(air, c.volume, l.t))),
            ));
        }
    }
    out.push(drive_readout(voltage, driver, l.drivers));
    out
}

/// Returns `l` with handle `handle` moved to (`x`, `y`).
fn drag_layout(l: &Layout, handle: &str, x: f64, y: f64, m: &Mounting, air: &Air) -> Layout {
    let d = l.dims(air, m);
    let p = places(l, &d);
    let partitions = l.t * (d.depths.len() as f64 - 1.0);
    let inner: f64 = d.depths.iter().sum();
    match handle {
        "corner" => {
            let new_inner = (x - partitions).max(0.05 * d.depths.len() as f64);
            let depths: Vec<f64> = d.depths.iter().map(|z| z / inner * new_inner).collect();
            l.with_dims(air, m, d.w, y.max(0.05), &depths)
        }
        "partition" if d.depths.len() == 2 => {
            let rear = (x - l.t / 2.0).clamp(0.05, (inner - 0.05).max(0.05));
            l.with_dims(air, m, d.w, d.h, &[rear, inner - rear])
        }
        "port" | "rear port" => {
            let Some(i) = (0..l.chambers.len()).find(|&i| {
                port_ends(l, &p, i, air).is_some_and(|(_, _, outer)| (outer < 0.0) == (handle == "rear port"))
            }) else {
                return l.clone();
            };
            let c = l.chambers[i];
            let port = c.port.expect("found above");
            let (lo, hi) = p.spans[i];
            let len = if handle == "rear port" { x + l.t } else { p.front + l.t - x }.clamp(l.t, hi - lo + l.t);
            // keep the gross volume, so the box does not move: the tube's outer volume comes
            // off the net volume, which retunes the port; iterate until the length is `len`
            let (disp, gross) = (l.displacement(m), c.gross(air, l.t, l.displacement(m)));
            let vent = Vent { area_one: port.area_one(), count: port.count, length: len, group: 1, side: None };
            let mut chamber = c;
            for _ in 0..50 {
                chamber.port = Some(Port { fb: vent.tuning(air, chamber.volume), ..port });
                chamber = chamber.with_gross(air, l.t, disp, gross);
            }
            chamber.port = Some(Port { fb: vent.tuning(air, chamber.volume), ..port });
            let mut out = l.clone();
            out.chambers[i] = chamber;
            out
        }
        _ => l.clone(),
    }
}

/// An enclosure type described by a parameter struct convertible to and from a [`Layout`].
trait Classic {
    const ID: &'static str;
    const NAME: &'static str;
    const DESCRIPTION: &'static str;
    const NAMES: Names;
    fn params() -> Vec<crate::Param>;
    fn layout(v: &Values) -> Layout;
    fn values(l: &Layout) -> Values;
}

impl<T: Classic + Sync> Enclosure for T {
    fn schema(&self) -> Schema {
        let params = T::params();
        let defaults = params.iter().map(|p| (p.key.to_owned(), p.default)).collect();
        Schema {
            id: T::ID.into(),
            name: T::NAME.into(),
            description: T::DESCRIPTION.into(),
            params,
            presets: vec![Preset { name: "Default".into(), values: defaults }],
        }
    }

    fn build(&self, values: &Values, driver: &DriverSpec, drive: &Drive, losses: &Losses) -> Build {
        build_layout(&T::layout(values), &T::NAMES, driver, drive, losses)
    }

    fn drag(&self, handle: &str, x: f64, y: f64, values: &Values, driver: &DriverSpec) -> Values {
        let mut out = values.clone();
        out.extend(T::values(&drag_layout(&T::layout(values), handle, x, y, &driver.mounting(), &Air::default())));
        out
    }
}

parameters! {
    SealedParams {
        volume: Litre [0.005, 2.0] = 0.100, "Box", "Net volume",
            "Air volume inside, net of the drivers' displacement and the bracing.";
        drivers: Count [1.0, 4.0] = 1.0, "Box", "Drivers",
            "Drivers per cabinet, stacked on the front baffle, wired in parallel.";
        height_ratio: Ratio [0.3, 4.0] = 1.25, "Proportions", "Height / width",
            "Internal height divided by internal width. Shape only: the volume stays.";
        depth_ratio: Ratio [0.3, 4.0] = 0.8, "Proportions", "Depth / width",
            "Internal depth divided by internal width. Shape only: the volume stays.";
        t: Mm [0.009, 0.04] = 0.018, "Construction", "Panel thickness", "Thickness of every panel.";
    }
}

parameters! {
    VentedParams {
        volume: Litre [0.005, 2.0] = 0.150, "Box", "Net volume",
            "Air volume inside, net of the drivers' displacement, the ports and the bracing.";
        fb: Hz [10.0, 150.0] = 32.0, "Ports", "Tuning", "Helmholtz tuning of the box and ports, fB. Sets the port length.";
        port_d: Mm [0.025, 0.3] = 0.12, "Ports", "Port diameter", "Inner diameter of each round port.";
        ports: Count [1.0, 6.0] = 2.0, "Ports", "Ports", "Number of identical ports.";
        drivers: Count [1.0, 4.0] = 1.0, "Box", "Drivers",
            "Drivers per cabinet, stacked on the front baffle above the ports, wired in parallel.";
        height_ratio: Ratio [0.3, 4.0] = 1.25, "Proportions", "Height / width",
            "Internal height divided by internal width. Shape only: the volume stays.";
        depth_ratio: Ratio [0.3, 4.0] = 0.8, "Proportions", "Depth / width",
            "Internal depth divided by internal width. Shape only: the volume stays.";
        t: Mm [0.009, 0.04] = 0.018, "Construction", "Panel thickness", "Thickness of every panel.";
    }
}

parameters! {
    Bandpass4Params {
        rear_volume: Litre [0.005, 2.0] = 0.080, "Rear chamber (sealed)", "Net volume",
            "Sealed chamber behind the partition, holding the magnets. Net of their displacement.";
        front_volume: Litre [0.005, 2.0] = 0.100, "Front chamber (vented)", "Net volume",
            "Vented chamber in front of the partition, loaded by the cones. Net of the ports.";
        fb: Hz [10.0, 200.0] = 50.0, "Front chamber (vented)", "Tuning",
            "Helmholtz tuning of the front chamber and its ports. Sets the port length.";
        port_d: Mm [0.025, 0.3] = 0.12, "Front chamber (vented)", "Port diameter", "Inner diameter of each round port.";
        ports: Count [1.0, 6.0] = 2.0, "Front chamber (vented)", "Ports", "Number of identical ports.";
        drivers: Count [1.0, 4.0] = 1.0, "Box", "Drivers",
            "Drivers per cabinet, stacked on the partition, wired in parallel.";
        height_ratio: Ratio [0.3, 4.0] = 1.25, "Proportions", "Height / width",
            "Internal height divided by internal width. Shape only: the volumes stay.";
        depth_ratio: Ratio [0.3, 4.0] = 1.2, "Proportions", "Depth / width",
            "Both chambers' internal depth divided by internal width. Shape only: the volumes stay.";
        t: Mm [0.009, 0.04] = 0.018, "Construction", "Panel thickness", "Thickness of every panel.";
    }
}

parameters! {
    Bandpass6Params {
        rear_volume: Litre [0.005, 2.0] = 0.100, "Rear chamber", "Net volume",
            "Chamber behind the partition, holding the magnets. Net of their displacement and its ports.";
        rear_fb: Hz [10.0, 200.0] = 35.0, "Rear chamber", "Tuning",
            "Helmholtz tuning of the rear chamber and its ports, which open in the back panel.";
        rear_port_d: Mm [0.025, 0.3] = 0.10, "Rear chamber", "Port diameter", "Inner diameter of each rear port.";
        rear_ports: Count [1.0, 6.0] = 1.0, "Rear chamber", "Ports", "Number of identical rear ports.";
        front_volume: Litre [0.005, 2.0] = 0.080, "Front chamber", "Net volume",
            "Chamber in front of the partition, loaded by the cones. Net of its ports.";
        front_fb: Hz [10.0, 200.0] = 70.0, "Front chamber", "Tuning",
            "Helmholtz tuning of the front chamber and its ports, which open in the front panel.";
        front_port_d: Mm [0.025, 0.3] = 0.12, "Front chamber", "Port diameter", "Inner diameter of each front port.";
        front_ports: Count [1.0, 6.0] = 2.0, "Front chamber", "Ports", "Number of identical front ports.";
        drivers: Count [1.0, 4.0] = 1.0, "Box", "Drivers",
            "Drivers per cabinet, stacked on the partition, wired in parallel.";
        height_ratio: Ratio [0.3, 4.0] = 1.25, "Proportions", "Height / width",
            "Internal height divided by internal width. Shape only: the volumes stay.";
        depth_ratio: Ratio [0.3, 4.0] = 1.2, "Proportions", "Depth / width",
            "Both chambers' internal depth divided by internal width. Shape only: the volumes stay.";
        t: Mm [0.009, 0.04] = 0.018, "Construction", "Panel thickness", "Thickness of every panel.";
    }
}

fn port(d: f64, n: f64, fb: f64) -> Option<Port> {
    Some(Port { d, count: count(n), fb })
}

/// A closed box.
pub struct Sealed;

impl Classic for Sealed {
    const ID: &'static str = "sealed";
    const NAME: &'static str = "Sealed";
    const DESCRIPTION: &'static str =
        "A closed box: the air inside stiffens the drivers' suspension. Only the cones radiate.";
    const NAMES: Names = Names { chambers: ["box", ""], ports: ["", ""], parts: ["cavity", ""], port_parts: ["", ""] };

    fn params() -> Vec<crate::Param> {
        SealedParams::schema()
    }

    fn layout(v: &Values) -> Layout {
        let p = SealedParams::from_values(v);
        Layout {
            chambers: vec![Chamber { volume: p.volume, port: None, magnets: true }],
            drivers: count(p.drivers),
            height_ratio: p.height_ratio,
            depth_ratio: p.depth_ratio,
            t: p.t,
        }
    }

    fn values(l: &Layout) -> Values {
        let c = l.chambers[0];
        Values::from([
            ("volume".into(), c.volume),
            ("height_ratio".into(), l.height_ratio),
            ("depth_ratio".into(), l.depth_ratio),
        ])
    }
}

/// A box vented by round ports (bass reflex).
pub struct Vented;

impl Classic for Vented {
    const ID: &'static str = "vented";
    const NAME: &'static str = "Vented (bass reflex)";
    const DESCRIPTION: &'static str = "A box with round ports: the air in the ports resonates with the box at the \
                                       tuning fB, extending the bass. Cones and ports both radiate.";
    const NAMES: Names =
        Names { chambers: ["box", ""], ports: ["port", ""], parts: ["cavity", ""], port_parts: ["port", ""] };

    fn params() -> Vec<crate::Param> {
        VentedParams::schema()
    }

    fn layout(v: &Values) -> Layout {
        let p = VentedParams::from_values(v);
        Layout {
            chambers: vec![Chamber { volume: p.volume, port: port(p.port_d, p.ports, p.fb), magnets: true }],
            drivers: count(p.drivers),
            height_ratio: p.height_ratio,
            depth_ratio: p.depth_ratio,
            t: p.t,
        }
    }

    fn values(l: &Layout) -> Values {
        let c = l.chambers[0];
        Values::from([
            ("volume".into(), c.volume),
            ("fb".into(), c.port.map_or(0.0, |p| p.fb)),
            ("height_ratio".into(), l.height_ratio),
            ("depth_ratio".into(), l.depth_ratio),
        ])
    }
}

/// A 4th-order bandpass: sealed rear chamber, vented front chamber.
pub struct Bandpass4;

impl Classic for Bandpass4 {
    const ID: &'static str = "bandpass4";
    const NAME: &'static str = "4th-order bandpass";
    const DESCRIPTION: &'static str = "Drivers on a partition between a sealed rear chamber and a vented front \
                                       chamber. Only the ports radiate: a band-pass response.";
    const NAMES: Names = Names {
        chambers: ["rear chamber", "front chamber"],
        ports: ["", "port"],
        parts: ["rear_chamber", "front_chamber"],
        port_parts: ["", "port"],
    };

    fn params() -> Vec<crate::Param> {
        Bandpass4Params::schema()
    }

    fn layout(v: &Values) -> Layout {
        let p = Bandpass4Params::from_values(v);
        Layout {
            chambers: vec![
                Chamber { volume: p.rear_volume, port: None, magnets: true },
                Chamber { volume: p.front_volume, port: port(p.port_d, p.ports, p.fb), magnets: false },
            ],
            drivers: count(p.drivers),
            height_ratio: p.height_ratio,
            depth_ratio: p.depth_ratio,
            t: p.t,
        }
    }

    fn values(l: &Layout) -> Values {
        Values::from([
            ("rear_volume".into(), l.chambers[0].volume),
            ("front_volume".into(), l.chambers[1].volume),
            ("fb".into(), l.chambers[1].port.map_or(0.0, |p| p.fb)),
            ("height_ratio".into(), l.height_ratio),
            ("depth_ratio".into(), l.depth_ratio),
        ])
    }
}

/// A 6th-order bandpass: both chambers vented to the outside.
pub struct Bandpass6;

impl Classic for Bandpass6 {
    const ID: &'static str = "bandpass6";
    const NAME: &'static str = "6th-order bandpass";
    const DESCRIPTION: &'static str = "Drivers on a partition between two vented chambers: the rear one vents \
                                       through the back panel, the front one through the front panel.";
    const NAMES: Names = Names {
        chambers: ["rear chamber", "front chamber"],
        ports: ["rear port", "front port"],
        parts: ["rear_chamber", "front_chamber"],
        port_parts: ["rear_port", "front_port"],
    };

    fn params() -> Vec<crate::Param> {
        Bandpass6Params::schema()
    }

    fn layout(v: &Values) -> Layout {
        let p = Bandpass6Params::from_values(v);
        Layout {
            chambers: vec![
                Chamber { volume: p.rear_volume, port: port(p.rear_port_d, p.rear_ports, p.rear_fb), magnets: true },
                Chamber {
                    volume: p.front_volume,
                    port: port(p.front_port_d, p.front_ports, p.front_fb),
                    magnets: false,
                },
            ],
            drivers: count(p.drivers),
            height_ratio: p.height_ratio,
            depth_ratio: p.depth_ratio,
            t: p.t,
        }
    }

    fn values(l: &Layout) -> Values {
        Values::from([
            ("rear_volume".into(), l.chambers[0].volume),
            ("rear_fb".into(), l.chambers[0].port.map_or(0.0, |p| p.fb)),
            ("front_volume".into(), l.chambers[1].volume),
            ("front_fb".into(), l.chambers[1].port.map_or(0.0, |p| p.fb)),
            ("height_ratio".into(), l.height_ratio),
            ("depth_ratio".into(), l.depth_ratio),
        ])
    }
}
