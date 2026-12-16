//! Cabinets placed in a stack: each one's outer box and openings, from its build, and the
//! point sources they give at each frequency.
//!
//! For the stack view and whoever changes it. Frames, SI:
//! - **Cabinet:** x across from its left edge, seen from the front; y up from its bottom;
//!   z forward from its front face, so the box spans −depth..0.
//! - **Stack:** X to the right seen from the front, Y up from the ground, Z forward, towards
//!   the audience.
//!
//! The section's [`Front`](crate::Front) says how it maps onto the cabinet. The outer box is the panels'
//! outline in the section, and the extrusion plus one panel thickness at each end.
//!
//! Two ways to get the sources:
//! - [`sources`]: each design solved alone, under isolated half-space loads, its
//!   openings then summed (decoupled superposition). Exact while a cabinet's neighbours do not
//!   change its radiation load; approximate for ports, horns and large mouths, whose loading
//!   the neighbours (and the ground, and the cabinet's own other openings) change. A
//!   cabinet's high- and low-pass scale its openings' flows: the network is linear.
//! - [`coupled_sources`]: every opening of every cabinet loads every other one, over the
//!   ground, in free field or in a room ([`drevezak_core::coupling`]). Each design is reduced once to its
//!   radiators ([`Reduced`]); the filters scale the drive, and a muted cabinet still moves.

use drevezak_core::coupling::{self, Around, Footing, Member, Patch};
use drevezak_core::dsp::{Filter, Kind};
use drevezak_core::field::Source;
use drevezak_core::{Air, Complex64 as C64, Element, Network, Ports};
use serde::{Deserialize, Deserializer};

use crate::build::{Build, Section, ShapeKind};
use crate::spec::ElementSpec;

/// A cabinet as a stack places it, in its own frame (see the module docs).
#[derive(Clone, Debug, PartialEq)]
pub struct Cabinet {
    /// Outer width, height and depth (m).
    pub size: [f64; 3],
    pub openings: Vec<Opening>,
}

/// One opening of a radiator.
#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    /// The radiator's index among the network's elements.
    pub element: usize,
    /// The radiator's name, as the charts give it.
    pub name: String,
    pub at: [f64; 3],
    /// The fraction of the radiator's flow through this opening.
    pub share: f64,
    /// False when the build gives no position: the opening is put at the front face's centre.
    pub placed: bool,
    /// The face of the outer box it lies on, the nearest one: 0 to 5 for left, right, bottom,
    /// top, back, front.
    pub face: usize,
    /// Its size (m) along the cabinet's axes as a rectangle in that face, 0 across the face.
    /// A rectangular radiator's is its side across the extrusion and the rest of its area
    /// along it (as packed cabinets join it); any other opening is a square of its area.
    pub extent: [f64; 3],
}

impl Cabinet {
    /// Returns the cabinet `b` builds, which must be built for one cabinet.
    pub fn of(b: &Build) -> Self {
        let s = &b.section;
        let ([across, up, forward], [a, u, f]) = axes(s);
        let size = [a[1] - a[0], u[1] - u[0], f[1] - f[0]];
        let m = frame(s);
        let local = |p: &[f64; 3]| m.map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3]);
        // the cabinet axis the extrusion runs along
        let along = [across[2], up[2], forward[2]].iter().position(|&c| c != 0.0).expect("an axis");
        let face = |p: [f64; 3]| {
            let gaps = [p[0], size[0] - p[0], p[1], size[1] - p[1], p[2] + size[2], -p[2]];
            (0..6).min_by(|&i, &j| gaps[i].abs().total_cmp(&gaps[j].abs())).expect("six faces")
        };
        let extent = |area: f64, side: Option<f64>, face: usize| {
            let across_face: Vec<usize> = (0..3).filter(|&k| k != face / 2).collect();
            let mut e = [0.0; 3];
            match side {
                Some(s) if along != face / 2 => {
                    e[along] = area / s;
                    e[across_face.into_iter().find(|&k| k != along).expect("two axes")] = s;
                }
                _ => across_face.into_iter().for_each(|k| e[k] = area.sqrt()),
            }
            e
        };
        let mut openings = Vec::new();
        for (element, e) in b.network.elements.iter().enumerate() {
            let ElementSpec::Radiator { name, at, area, side, .. } = e else { continue };
            let points: Vec<([f64; 3], bool)> = if at.is_empty() {
                vec![([size[0] / 2.0, size[1] / 2.0, 0.0], false)]
            } else {
                at.iter().map(|p| (local(p), true)).collect()
            };
            let share = 1.0 / points.len() as f64;
            for (at, placed) in points {
                let face = face(at);
                let extent = extent(area * share, *side, face);
                openings.push(Opening { element, name: name.clone(), at, share, placed, face, extent });
            }
        }
        Self { size, openings }
    }
}

/// Returns the map from `s`'s section coordinates to its cabinet's frame, as three rows:
/// across, up and forward. Cabinet coordinate k of section point p is
/// `r[0]·p[0] + r[1]·p[1] + r[2]·p[2] + r[3]`, `r` being row k. A rotation and a shift: the
/// section's outer box lands on 0..width, 0..height, −depth..0.
pub fn frame(s: &Section) -> [[f64; 4]; 3] {
    let ([across, up, forward], [a, u, f]) = axes(s);
    let row = |v: [f64; 3], shift: f64| [v[0], v[1], v[2], -shift];
    [row(across, a[0]), row(up, u[0]), row(forward, f[1])]
}

/// Returns the cabinet's across, up and forward directions in `s`'s section coordinates, and
/// the outer box's extent along each (m, section coordinates along that direction).
fn axes(s: &Section) -> ([[f64; 3]; 3], [[f64; 2]; 3]) {
    let (forward, up) = s.front.axes();
    let across = cross(up, forward);
    let (lo, hi) = outline(s);
    // each cabinet axis runs along a section axis, one way or the other
    let extent = |v: [f64; 3]| {
        let k = (0..3).find(|&k| v[k] != 0.0).expect("an axis");
        if v[k] > 0.0 { [lo[k], hi[k]] } else { [-hi[k], -lo[k]] }
    };
    ([across, up, forward], [extent(across), extent(up), extent(forward)])
}

/// Returns the lowest and highest corner of `s`'s outer box, section coordinates: panels and
/// walls drawn at their thickness, air shapes, and a panel at each end of the extrusion.
fn outline(s: &Section) -> ([f64; 3], [f64; 3]) {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    let mut add = |p: [f64; 2]| {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    };
    let h = s.thickness / 2.0;
    for sh in &s.shapes {
        match sh.kind {
            ShapeKind::Panel | ShapeKind::Wall => {
                for w in sh.points.windows(2) {
                    let (d, len) =
                        ([w[1][0] - w[0][0], w[1][1] - w[0][1]], (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
                    if len == 0.0 {
                        continue;
                    }
                    let n = [-d[1] / len * h, d[0] / len * h];
                    for p in [w[0], w[1]] {
                        add([p[0] + n[0], p[1] + n[1]]);
                        add([p[0] - n[0], p[1] - n[1]]);
                    }
                }
            }
            ShapeKind::Basket | ShapeKind::Magnet | ShapeKind::Cone => {}
            _ => sh.points.iter().for_each(|p| add(*p)),
        }
    }
    if !lo[0].is_finite() {
        lo = [0.0; 2];
        hi = [0.0; 2];
    }
    let z = if s.depth > 0.0 { [-s.thickness, s.depth + s.thickness] } else { [0.0; 2] };
    ([lo[0], lo[1], z[0]], [hi[0], hi[1], z[1]])
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[cfg(test)]
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A cabinet of a stack: which design, and where (stack frame, m).
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
pub struct Placement {
    /// Index of the cabinet's design.
    pub design: usize,
    /// Left edge, seen from the front.
    pub x: f64,
    /// Bottom, above the ground.
    pub y: f64,
    /// How far behind Z = 0 the cabinet's frontmost face sits.
    pub setback: f64,
    /// Turned round to face backwards, as a cardioid's rear cabinet.
    pub reversed: bool,
    /// Quarter turns clockwise as seen from the front, after turning round: 1 or 3 lay the
    /// cabinet on its side, 2 stands it upside down.
    #[serde(default)]
    pub rotation: u8,
    /// The high-pass before the cabinet's amplifier, if any.
    #[serde(default, deserialize_with = "filter")]
    pub highpass: Option<Filter>,
    /// The low-pass, if any.
    #[serde(default, deserialize_with = "filter")]
    pub lowpass: Option<Filter>,
    /// Silent, as with its amplifier channel muted: it stays in place but gives no sources.
    #[serde(default)]
    pub muted: bool,
}

/// A filter as the frontend sends it.
#[derive(Deserialize)]
struct FilterSpec {
    kind: KindSpec,
    order: u8,
    frequency: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum KindSpec {
    Butterworth,
    LinkwitzRiley,
}

/// Reads an optional filter: null or `{ kind: "butterworth" | "linkwitz-riley", order,
/// frequency }`, refused if [`Filter::new`] refuses it.
fn filter<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Filter>, D::Error> {
    let Some(s) = Option::<FilterSpec>::deserialize(d)? else { return Ok(None) };
    let kind = match s.kind {
        KindSpec::Butterworth => Kind::Butterworth,
        KindSpec::LinkwitzRiley => Kind::LinkwitzRiley,
    };
    Filter::new(kind, s.order, s.frequency).map(Some).map_err(serde::de::Error::custom)
}

impl Placement {
    /// Returns the outer size of a cabinet of size `size` as placed: on its side, its width
    /// and height swap.
    pub fn size(&self, size: [f64; 3]) -> [f64; 3] {
        if self.rotation % 2 == 1 { [size[1], size[0], size[2]] } else { size }
    }

    /// Returns cabinet-frame point `p`, of a cabinet of outer size `size`, in the stack
    /// frame. A reversed cabinet turns about its vertical centre line: its back panel then
    /// sits at the setback. Then `rotation` turns it in the front view's plane, and its
    /// box's bottom-left corner seen from the front sits at (`x`, `y`).
    pub fn place(&self, size: [f64; 3], p: [f64; 3]) -> [f64; 3] {
        let [w, h, d] = size;
        let (u, v, z) = if self.reversed { (w - p[0], p[1], -d - p[2]) } else { (p[0], p[1], p[2]) };
        let (u, v) = match self.rotation % 4 {
            1 => (v, w - u),
            2 => (w - u, h - v),
            3 => (h - v, u),
            _ => (u, v),
        };
        [self.x + u, self.y + v, -self.setback + z]
    }

    /// Returns the cabinet's footprint seen from above, stack frame: X0, Z0, X1, Z1.
    pub fn footprint(&self, size: [f64; 3]) -> [f64; 4] {
        let [w, _, d] = self.size(size);
        [self.x, -self.setback - d, self.x + w, -self.setback]
    }

    /// Returns what the cabinet's filters do to its drive at `f` (Hz): 1 without any.
    pub fn gain(&self, f: f64) -> C64 {
        self.highpass.map_or(C64::ONE, |h| h.high(f)) * self.lowpass.map_or(C64::ONE, |l| l.low(f))
    }
}

/// A design solved over a frequency list: its cabinet, and each opening's flow.
#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    pub cabinet: Cabinet,
    /// The frequencies (Hz) it was solved over.
    pub freqs: Vec<f64>,
    /// Volume velocity (m³/s rms, out of the cabinet) of each opening, per frequency.
    pub flows: Vec<Vec<C64>>,
}

impl Design {
    /// Solves `b`, built for one cabinet, over `freqs` (Hz, increasing). Fails with the
    /// solver's message if the network cannot be solved.
    pub fn solve(b: &Build, freqs: &[f64]) -> Result<Self, String> {
        let (net, _): (Network, _) = b.network.to_network()?;
        let s = net.solve(freqs, b.voltage).map_err(|e| e.to_string())?;
        let cabinet = Cabinet::of(b);
        let flows = cabinet.openings.iter().map(|o| s.flow[o.element].iter().map(|u| u * o.share).collect()).collect();
        Ok(Self { cabinet, freqs: freqs.to_vec(), flows })
    }
}

/// Returns the sources of the cabinets `placed` at index `fi` of the frequencies `designs`
/// were solved over, each through its cabinet's filters. A muted cabinet, or one whose
/// design is `None` (it failed) or missing, gives none.
pub fn sources(designs: &[Option<Design>], placed: &[Placement], fi: usize) -> Vec<Source> {
    let mut out = Vec::new();
    for p in placed.iter().filter(|p| !p.muted) {
        let Some(Some(d)) = designs.get(p.design) else { continue };
        let gain = p.gain(d.freqs[fi]);
        for (o, flow) in d.cabinet.openings.iter().zip(&d.flows) {
            out.push(Source { at: p.place(d.cabinet.size, o.at), u: flow[fi] * gain });
        }
    }
    out
}

/// A design reduced to its radiators over a frequency list, for a coupled stack.
#[derive(Clone, Debug, PartialEq)]
pub struct Reduced {
    pub cabinet: Cabinet,
    pub ports: Ports,
    /// Drive voltage per cabinet (V rms).
    pub voltage: f64,
    /// The area (m²) of each of `cabinet.openings`: its radiator's area times its share.
    pub areas: Vec<f64>,
    /// How many separate openings each of `cabinet.openings` stands for: its radiator's count
    /// times its share, so that a radiator drawn at fewer points than it has openings keeps its
    /// air mass. At least 1: points that split one opening are each an opening of their own area.
    pub pistons: Vec<f64>,
    /// The radiator's side, if its openings are rectangles (see `ElementSpec::Radiator`).
    pub sides: Vec<Option<f64>>,
}

impl Reduced {
    /// Reduces `b`, built for one cabinet, over `freqs` (Hz, increasing). Fails with the
    /// solver's message if the network cannot be solved.
    pub fn of(b: &Build, freqs: &[f64]) -> Result<Self, String> {
        let (net, _): (Network, _) = b.network.to_network()?;
        let ports = net.ports(freqs).map_err(|e| e.to_string())?;
        let cabinet = Cabinet::of(b);
        let (mut areas, mut pistons, mut sides) = (Vec::new(), Vec::new(), Vec::new());
        for o in &cabinet.openings {
            let Element::Radiator { area, count, side, .. } = &net.elements()[o.element] else {
                unreachable!("openings come from radiators")
            };
            areas.push(area * o.share);
            pistons.push((f64::from(*count) * o.share).max(1.0));
            sides.push(*side);
        }
        Ok(Self { cabinet, ports, voltage: b.voltage, areas, pistons, sides })
    }
}

/// Returns the sources of the cabinets `placed` at each frequency the `designs` were reduced
/// over, solved together: every opening loads every other one `around` them (see
/// [`drevezak_core::coupling`]), `local` taking a point of the stack frame into the frame of
/// `around` (a room's). Each cabinet's filters scale its drive. A muted cabinet's drivers get
/// no signal, but its openings still move with the others' pressure, and radiate. A cabinet
/// whose design is `None` (it failed) or missing is left out.
///
/// Returns the placement each source comes from, then the sources per frequency (in the stack
/// frame): cabinet by cabinet, each one's openings in its order. Fails if the equations are
/// singular.
pub fn coupled_sources(
    air: &Air,
    designs: &[Option<Reduced>],
    placed: &[Placement],
    around: Around,
    local: impl Fn([f64; 3]) -> [f64; 3],
) -> Result<(Vec<usize>, Vec<Vec<Source>>), String> {
    let result = coupled(air, designs, placed, around, local, false)?;
    Ok((result.owners, result.sources))
}

/// Sources in stack coordinates and optional loaded curves indexed by placement.
pub struct Coupled {
    pub owners: Vec<usize>,
    pub sources: Vec<Vec<Source>>,
    pub responses: Vec<(usize, coupling::Response)>,
}

/// Like [`coupled_sources`]. If `details`, also recover each cabinet's driver and radiator curves.
pub fn coupled(
    air: &Air,
    designs: &[Option<Reduced>],
    placed: &[Placement],
    around: Around,
    local: impl Fn([f64; 3]) -> [f64; 3],
    details: bool,
) -> Result<Coupled, String> {
    let mut members = Vec::new();
    // per member: its placement, its design, and where its openings are in the stack frame
    let mut kept = Vec::new();
    for (k, p) in placed.iter().enumerate() {
        let Some(Some(d)) = designs.get(p.design) else { continue };
        let at: Vec<[f64; 3]> = d.cabinet.openings.iter().map(|o| p.place(d.cabinet.size, o.at)).collect();
        let openings = d
            .ports
            .radiators
            .iter()
            .map(|&e| {
                d.cabinet
                    .openings
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| o.element == e)
                    .map(|(i, o)| coupling::Opening {
                        at: local(at[i]),
                        area: d.areas[i],
                        share: o.share,
                        pistons: d.pistons[i],
                        side: d.sides[i],
                        patch: None,
                    })
                    .collect()
            })
            .collect();
        let drive = d.ports.freqs.iter().map(|&f| if p.muted { C64::ZERO } else { d.voltage * p.gain(f) }).collect();
        members.push(Member { ports: &d.ports, drive, openings });
        kept.push((k, d, at));
    }
    let placed_cabinets: Vec<(&Cabinet, &Placement)> = kept.iter().map(|(k, d, _)| (&d.cabinet, &placed[*k])).collect();
    let ground = match around {
        Around::Room(room) => room.min()[1],
        Around::Open(_) => 0.0,
    };
    for ((member, (_, d, _)), patches) in members.iter_mut().zip(&kept).zip(patches(&placed_cabinets, ground)) {
        for (radiator, &e) in member.openings.iter_mut().zip(&d.ports.radiators) {
            let mine = d.cabinet.openings.iter().enumerate().filter(|(_, o)| o.element == e);
            for (opening, (i, _)) in radiator.iter_mut().zip(mine) {
                opening.patch = Some(patches[i]);
            }
        }
    }
    let (flows, curves) = if details {
        coupling::responses(air, &members, around)
    } else {
        coupling::solve(air, &members, around).map(|flows| (flows, Vec::new()))
    }
    .map_err(|e| e.to_string())?;
    let responses = kept.iter().map(|(k, _, _)| *k).zip(curves).collect();
    let owners = kept.iter().flat_map(|(k, d, _)| std::iter::repeat_n(*k, d.cabinet.openings.len())).collect();
    let count = kept.first().map_or(0, |(_, d, _)| d.ports.freqs.len());
    let per_frequency = (0..count)
        .map(|fi| {
            let mut out = Vec::new();
            for ((_, d, at), u) in kept.iter().zip(&flows) {
                for (o, at) in d.cabinet.openings.iter().zip(at) {
                    let r = d.ports.radiators.iter().position(|&e| e == o.element).expect("a radiator");
                    out.push(Source { at: *at, u: u[r][fi] * o.share });
                }
            }
            out
        })
        .collect();
    Ok(Coupled { owners, sources: per_frequency, responses })
}

/// Packs one design along its extrusion, centred on the rigid ground in front of a 10 m mic.
pub fn packed(b: &Build, freqs: &[f64], count: u32) -> Result<drevezak_core::Charts, String> {
    use crate::Front;
    use drevezak_core::{charts, field::Ground};
    if !b.voltage.is_finite() || b.voltage <= 0.0 {
        return Err(drevezak_core::Error::InvalidVoltage.to_string());
    }
    let d = Reduced::of(b, freqs)?;
    let [w, h, depth] = d.cabinet.size;
    let placed: Vec<_> = (0..count)
        .map(|i| {
            let mut p = Placement { x: -w / 2., ..Placement::default() };
            match b.section.front {
                Front::Left | Front::Right => p.x = (f64::from(i) - f64::from(count) / 2.) * w,
                Front::Up | Front::Down => p.y = f64::from(i) * h,
                Front::Out => p.setback = f64::from(i) * depth,
            }
            p
        })
        .collect();
    let outlets: Vec<_> = d
        .cabinet
        .openings
        .iter()
        .zip(&d.areas)
        .map(|(o, a)| (d.ports.radiators.iter().position(|&e| e == o.element).expect("radiator"), *a))
        .collect();
    let air = Air::default();
    let result = coupled(&air, &[Some(d)], &placed, Around::Open(Ground::Rigid), |p| p, true)?;
    let (net, _) = b.network.to_network()?;
    let responses: Vec<_> = result.responses.into_iter().map(|(_, r)| r).collect();
    charts::packed(&net, freqs, b.voltage, &outlets, &result.sources, &responses)
}

/// Returns the patch of each opening of `cabinets`, each a cabinet and its placement, by
/// cabinet in its openings' order: its rectangle in the plane of the face it lies on, stack
/// frame, and that face's id. Faces of cabinets that lie in one plane and touch along an edge
/// are one face: the openings of packed cabinets share it. Within 2 cm both ways: a gap that
/// narrow between cabinets is a long slit, too stiff for the air to move through at bass
/// frequencies, and still a flange. A face stands on the ground at height `ground` if one of
/// its boxes does, upright; lies on it if it is a bottom face there; within 2 cm as well.
fn patches(cabinets: &[(&Cabinet, &Placement)], ground: f64) -> Vec<Vec<Patch>> {
    const TOUCH: f64 = 0.02;
    // each cabinet's box, stack frame
    let boxes: Vec<([f64; 3], [f64; 3])> = cabinets
        .iter()
        .map(|(c, p)| {
            let [w, h, d] = c.size;
            let (a, b) = (p.place(c.size, [0.0, 0.0, -d]), p.place(c.size, [w, h, 0.0]));
            (std::array::from_fn(|k| a[k].min(b[k])), std::array::from_fn(|k| a[k].max(b[k])))
        })
        .collect();
    // face f of a box (axis f / 2, outward + if f is odd): its plane and its extent in the other two axes
    let rect = |(lo, hi): ([f64; 3], [f64; 3]), f: usize| {
        let (n, [u, v]) = (f / 2, in_plane(f / 2));
        (if f % 2 == 1 { hi[n] } else { lo[n] }, [lo[u], hi[u]], [lo[v], hi[v]])
    };
    // faces, numbered cabinet × 6 + face, merged when they touch along an edge
    let mut root: Vec<usize> = (0..6 * boxes.len()).collect();
    fn find(root: &mut [usize], i: usize) -> usize {
        let r = if root[i] == i { i } else { find(root, root[i]) };
        root[i] = r;
        r
    }
    for i in 0..root.len() {
        for j in i + 1..root.len() {
            if i % 6 != j % 6 {
                continue;
            }
            let ((p, u1, v1), (q, u2, v2)) = (rect(boxes[i / 6], i % 6), rect(boxes[j / 6], j % 6));
            let overlap = |a: [f64; 2], b: [f64; 2]| a[1].min(b[1]) - a[0].max(b[0]);
            let (ou, ov) = (overlap(u1, u2), overlap(v1, v2));
            if (p - q).abs() <= TOUCH && ou >= -TOUCH && ov >= -TOUCH && (ou > TOUCH || ov > TOUCH) {
                let (a, b) = (find(&mut root, i), find(&mut root, j));
                root[a] = b;
            }
        }
    }
    // the lowest box of each face
    let mut lowest = vec![f64::INFINITY; root.len()];
    for i in 0..root.len() {
        let r = find(&mut root, i);
        lowest[r] = lowest[r].min(boxes[i / 6].0[1]);
    }
    let footing = |root: usize, face: usize| match face {
        _ if lowest[root] > ground + TOUCH => Footing::Clear,
        2 => Footing::Lying,
        3 => Footing::Clear,
        0 | 1 => Footing::Standing(0),
        _ => Footing::Standing(1),
    };
    cabinets
        .iter()
        .enumerate()
        .map(|(c, (cabinet, p))| {
            let shift = |at: [f64; 3], axis: usize, by: f64| {
                let mut q = at;
                q[axis] += by;
                let (a, b) = (p.place(cabinet.size, at), p.place(cabinet.size, q));
                let d: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
                let k = (0..3).max_by(|&i, &j| d[i].abs().total_cmp(&d[j].abs())).expect("an axis");
                (k, d[k])
            };
            cabinet
                .openings
                .iter()
                .map(|o| {
                    let (n, out) = shift(o.at, o.face / 2, if o.face % 2 == 1 { 1.0 } else { -1.0 });
                    let face = 2 * n + usize::from(out > 0.0);
                    let mut extent = [0.0; 3];
                    for (axis, &e) in o.extent.iter().enumerate() {
                        if e > 0.0 {
                            extent[shift(o.at, axis, 1.0).0] = e;
                        }
                    }
                    let (at, [u, v]) = (p.place(cabinet.size, o.at), in_plane(n));
                    let id = find(&mut root, 6 * c + face);
                    Patch { face: id, centre: [at[u], at[v]], size: [extent[u], extent[v]], footing: footing(id, face) }
                })
                .collect()
        })
        .collect()
}

/// Returns the two axes other than `normal`, in increasing order.
fn in_plane(normal: usize) -> [usize; 2] {
    match normal {
        0 => [1, 2],
        1 => [0, 2],
        _ => [0, 1],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Front;
    use crate::{
        Bandpass4, Bandpass6, Drive, DriveMode, Enclosure, Losses, Paraflex, Rlh, Sealed, Vented, builtin_drivers,
    };

    use drevezak_core::field::Ground;
    use drevezak_core::room::Room;

    const OPEN: Around<'static> = Around::Open(Ground::Rigid);

    fn build(e: &dyn Enclosure) -> Build {
        let v = e.schema().presets[0].values.clone();
        let drive = Drive { mode: DriveMode::Volts, level: 2.83, cabinets: 1 };
        e.build(&v, &builtin_drivers()[0], &drive, &Losses::default())
    }

    #[test]
    fn the_outer_box_matches_the_outside_read_out() {
        for e in [&Sealed as &dyn Enclosure, &Vented, &Bandpass4, &Bandpass6, &Rlh, &Paraflex] {
            let b = build(e);
            let r = b.readouts.iter().find(|r| r.label == "Cabinet (outside)").expect("an outside read-out");
            // "W × H × D mm (…)"
            let mm: Vec<f64> = r.value.split(['×', ' ']).filter_map(|w| w.parse().ok()).take(3).collect();
            let size = Cabinet::of(&b).size.map(|x| (x * 1e3).round());
            assert_eq!(size.to_vec(), mm, "{}: {}", e.schema().id, r.value);
        }
    }

    #[test]
    fn without_positions_every_opening_sits_at_the_front_centre() {
        let c = Cabinet::of(&build(&Vented));
        assert_eq!(c.openings.len(), 2);
        assert!(c.openings.iter().all(|o| !o.placed && o.at == [c.size[0] / 2.0, c.size[1] / 2.0, 0.0]));
    }

    #[test]
    fn placing_reversed_turns_the_cabinet_about_its_centre_line() {
        let size = [0.6, 0.8, 0.5];
        let p = Placement { design: 0, x: 1.0, y: 0.2, setback: 0.1, ..Placement::default() };
        let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-12);
        assert!(near(p.place(size, [0.1, 0.3, 0.0]), [1.1, 0.5, -0.1]));
        let r = Placement { reversed: true, ..p };
        // the front face, now at the back; the left edge, now on the right
        assert!(near(r.place(size, [0.1, 0.3, 0.0]), [1.5, 0.5, -0.6]));
        assert!(near(r.place(size, [0.1, 0.3, -0.5]), [1.5, 0.5, -0.1]));
        assert_eq!(p.footprint(size), r.footprint(size));
    }

    #[test]
    fn rotation_turns_the_cabinet_clockwise_in_the_front_view() {
        let size = [0.6, 0.8, 0.5];
        let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-12);
        let at =
            |rotation: u8, reversed: bool| Placement { x: 1.0, y: 0.2, rotation, reversed, ..Placement::default() };
        // a quarter turn: the top-left corner goes top right, the box lies on its side
        assert!(near(at(1, false).place(size, [0.0, 0.8, 0.0]), [1.8, 0.8, 0.0]));
        assert!(near(at(1, false).place(size, [0.0, 0.0, -0.5]), [1.0, 0.8, -0.5]));
        assert_eq!(at(1, false).size(size), [0.8, 0.6, 0.5]);
        assert_eq!(at(1, false).footprint(size), [1.0, -0.5, 1.8, 0.0]);
        // upside down: the bottom-left corner goes top right
        assert!(near(at(2, false).place(size, [0.0, 0.0, 0.0]), [1.6, 1.0, 0.0]));
        // every corner of every orientation lands in the placed box
        for (rotation, reversed) in (0..4).flat_map(|r| [(r, false), (r, true)]) {
            let p = at(rotation, reversed);
            let [w, h, _] = p.size(size);
            for c in [[0.0, 0.0, 0.0], [0.6, 0.0, -0.5], [0.0, 0.8, 0.0], [0.6, 0.8, -0.5]] {
                let q = p.place(size, c);
                assert!(
                    q[0] >= 1.0 - 1e-12 && q[0] <= 1.0 + w + 1e-12 && q[1] >= 0.2 - 1e-12 && q[1] <= 0.2 + h + 1e-12
                );
                assert!(q[2] <= 1e-12 && q[2] >= -0.5 - 1e-12);
            }
        }
    }

    #[test]
    fn filters_scale_the_openings_flows() {
        let d = Design::solve(&build(&Vented), &[80.0]).unwrap();
        let plain = Placement::default();
        let lr4 = Filter::new(Kind::LinkwitzRiley, 4, 80.0).unwrap();
        let filtered = Placement { lowpass: Some(lr4), ..plain };
        let (a, b) = (sources(&[Some(d.clone())], &[plain], 0), sources(&[Some(d)], &[filtered], 0));
        // an LR4 at its corner: −6 dB and 180°
        for (x, y) in a.iter().zip(&b) {
            assert!((y.u + 0.5 * x.u).norm() < 1e-12 * x.u.norm());
        }
    }

    #[test]
    fn a_muted_cabinet_gives_no_sources() {
        let d = Some(Design::solve(&build(&Vented), &[80.0]).unwrap());
        let on = Placement::default();
        let off = Placement { muted: true, x: 1.0, ..on };
        let both = sources(std::slice::from_ref(&d), &[on, off], 0);
        assert_eq!(both, sources(&[d], &[on], 0));
    }

    #[test]
    fn filters_are_read_and_checked() {
        let read = |json: &str| serde_json::from_str::<Placement>(json);
        let p = read(r#"{"design":0,"x":0,"y":0,"setback":0,"reversed":false,"highpass":{"kind":"linkwitz-riley","order":4,"frequency":30},"lowpass":null}"#).unwrap();
        assert_eq!(p.highpass, Some(Filter::new(Kind::LinkwitzRiley, 4, 30.0).unwrap()));
        assert_eq!(p.lowpass, None);
        assert!(read(r#"{"design":0,"x":0,"y":0,"setback":0,"reversed":false,"highpass":{"kind":"linkwitz-riley","order":3,"frequency":30}}"#).is_err());
    }

    /// The frame turns the section's outer box onto the cabinet's, without mirroring it: the
    /// 3D view of a stack draws each cabinet's section through it.
    #[test]
    fn the_frame_lays_the_section_on_the_box() {
        for e in crate::enclosures() {
            let b = build(e);
            let (m, size) = (frame(&b.section), Cabinet::of(&b).size);
            let rot: Vec<[f64; 3]> = m.iter().map(|r| [r[0], r[1], r[2]]).collect();
            assert_eq!(dot(rot[0], cross(rot[1], rot[2])), 1.0, "{}", e.schema().id);
            let (lo, hi) = outline(&b.section);
            let corners: Vec<[f64; 3]> =
                (0..8).map(|i| [0, 1, 2].map(|k| if i >> k & 1 == 0 { lo[k] } else { hi[k] })).collect();
            for (k, r) in m.iter().enumerate() {
                let along = corners.iter().map(|p| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3]);
                let (min, max) = along.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x)));
                let want = if k == 2 { [-size[2], 0.0] } else { [0.0, size[k]] };
                assert!((min - want[0]).abs() < 1e-12 && (max - want[1]).abs() < 1e-12, "{} axis {k}", e.schema().id);
            }
        }
    }

    #[test]
    fn front_axes_are_right_handed() {
        for f in [Front::Right, Front::Left, Front::Up, Front::Down, Front::Out] {
            let (fw, up) = f.axes();
            let a = cross(up, fw);
            assert_eq!(dot(a, a), 1.0);
            assert_eq!(dot(a, fw), 0.0);
        }
    }

    /// One sealed cabinet on the ground, alone: its image doubles the free-field resistance
    /// of its cone, which the Cabinet tab's half-space load gives too.
    #[test]
    fn a_lone_sealed_cabinet_on_the_ground_sounds_as_in_half_space_at_low_frequency() {
        let b = build(&Sealed);
        let fs = [15.0, 25.0, 40.0];
        let air = Air::default();
        let solo = [Some(Design::solve(&b, &fs).unwrap())];
        let (owners, coupled) =
            coupled_sources(&air, &[Some(Reduced::of(&b, &fs).unwrap())], &[Placement::default()], OPEN, |p| p)
                .unwrap();
        assert_eq!(owners, vec![0]);
        for (fi, &f) in fs.iter().enumerate() {
            let at = [0.3, 1.2, 10.0];
            let a = drevezak_core::field::pressure(
                &air,
                f,
                &sources(&solo, &[Placement::default()], fi),
                Ground::Rigid,
                at,
            );
            let c = drevezak_core::field::pressure(&air, f, &coupled[fi], Ground::Rigid, at);
            assert!((c.norm() / a.norm()).log10().abs() * 20.0 < 0.05, "{f} Hz");
        }
    }

    /// The Rust types give no positions: the two ports of the default Vented box sit at one
    /// point, which stands for both.
    #[test]
    fn an_opening_stands_for_as_many_vents_as_its_share_of_the_radiator_s() {
        let b = build(&Vented);
        let r = Reduced::of(&b, &[40.0]).unwrap();
        let counts: Vec<f64> = r
            .cabinet
            .openings
            .iter()
            .map(|o| match &b.network.elements[o.element] {
                ElementSpec::Radiator { count, .. } => f64::from(*count),
                _ => unreachable!(),
            })
            .collect();
        assert!(counts.iter().any(|&n| n > 1.0), "a radiator of several vents");
        assert_eq!(r.pistons, counts);
        assert!(r.sides.iter().all(Option::is_none), "round ports and cones");
        let r = Reduced::of(&build(&crate::X1), &[40.0]).unwrap();
        assert!(r.sides.iter().all(|s| s.is_some_and(|s| s > 0.05 && s < 0.2)), "the X1's slots: {:?}", r.sides);
    }

    /// The room's frame is the stack's turned a quarter turn: `local` turns the openings with it.
    #[test]
    fn a_turned_room_with_its_frame_gives_the_same_flows() {
        let r = Some(Reduced::of(&build(&Vented), &[31.0, 57.0, 104.0]).unwrap());
        let placed = [Placement::default(), Placement { x: 0.7, setback: 0.4, ..Placement::default() }];
        let absorption = [[0.1; 2]; 3];
        let room = Room::new([-4.0, 0.0, -2.0], [6.0, 4.0, 9.0], absorption).unwrap();
        // x' = z, z' = −x: the same walls
        let turned = Room::new([-2.0, 0.0, -6.0], [9.0, 4.0, 4.0], absorption).unwrap();
        let air = Air::default();
        let (_, a) = coupled_sources(&air, std::slice::from_ref(&r), &placed, Around::Room(&room), |p| p).unwrap();
        let (_, b) = coupled_sources(&air, &[r], &placed, Around::Room(&turned), |p| [p[2], p[1], -p[0]]).unwrap();
        for (a, b) in a.iter().flatten().zip(b.iter().flatten()) {
            assert_eq!(a.at, b.at);
            assert!((a.u - b.u).norm() < 1e-9 * a.u.norm());
        }
    }

    /// Packed cabinets' fronts make one face, gaps of a centimetre included; one apart, set
    /// back or turned round does not join it. A cabinet on its side turns its slot upright.
    #[test]
    fn packed_cabinets_share_their_front_face() {
        let slot = Opening {
            element: 0,
            name: "slot".into(),
            at: [0.6, 0.06, -0.018],
            share: 1.0,
            placed: true,
            face: 5,
            extent: [1.14, 0.08, 0.0],
        };
        let cabinet = Cabinet { size: [1.2, 0.8, 0.8], openings: vec![slot] };
        let at = |x: f64, y: f64| Placement { x, y, ..Placement::default() };
        let placed = [
            at(0.0, 0.0),
            at(1.21, 0.0),
            at(0.0, 0.8),
            at(2.9, 0.0),
            Placement { setback: 0.3, ..at(4.1, 0.0) },
            Placement { reversed: true, ..at(5.3, 0.0) },
            Placement { rotation: 1, ..at(1.2, 0.8) },
            at(7.0, 0.5),
        ];
        let cabinets: Vec<(&Cabinet, &Placement)> = placed.iter().map(|p| (&cabinet, p)).collect();
        let faces: Vec<Patch> = patches(&cabinets, 0.0).into_iter().map(|p| p[0]).collect();
        let packed = faces[0].face;
        assert_eq!([faces[1].face, faces[2].face, faces[6].face], [packed; 3], "side by side, on top, on its side");
        assert!(faces[3..6].iter().all(|f| f.face != packed), "apart, set back, turned round: {faces:?}");
        let um = |v: [f64; 2]| v.map(|x| (x * 1e6).round() as i64);
        assert_eq!([um(faces[0].centre), um(faces[0].size)], [[600_000, 60_000], [1_140_000, 80_000]]);
        assert_eq!([um(faces[1].centre), um(faces[2].centre)], [[1_810_000, 60_000], [600_000, 860_000]]);
        assert_eq!(um(faces[6].size), [80_000, 1_140_000]);
        assert_eq!(
            [faces[2].footing, faces[7].footing],
            [Footing::Standing(1), Footing::Clear],
            "on the ground, raised"
        );
        let under = Opening { at: [0.6, 0.0, -0.4], face: 2, extent: [1.14, 0.0, 0.3], ..cabinet.openings[0].clone() };
        let floored = Cabinet { openings: vec![under], ..cabinet };
        let feet = |y: f64| patches(&[(&floored, &at(0.0, y))], 0.0)[0][0].footing;
        assert_eq!([feet(0.01), feet(0.1)], [Footing::Lying, Footing::Clear]);
        let turned = Placement { rotation: 1, ..at(0.0, 0.0) };
        assert_eq!(patches(&[(&floored, &turned)], 0.0)[0][0].footing, Footing::Standing(0), "on its side");
    }

    #[test]
    fn a_muted_cabinet_still_moves_when_coupled() {
        let b = build(&Vented);
        let r = Some(Reduced::of(&b, &[40.0]).unwrap());
        let on = Placement::default();
        let off = Placement { muted: true, x: 0.7, ..on };
        let (owners, s) = coupled_sources(&Air::default(), &[r], &[on, off], OPEN, |p| p).unwrap();
        assert_eq!(owners, vec![0, 0, 1, 1]);
        let (playing, silent) = (s[0][0].u.norm(), s[0][2].u.norm());
        assert!(silent > 0.0 && silent < 0.1 * playing, "cone flows {playing:e}, {silent:e}");
    }

    #[test]
    fn coupled_cabinets_out_of_the_stack_are_left_out() {
        let r = Some(Reduced::of(&build(&Sealed), &[40.0]).unwrap());
        let placed = [Placement::default(), Placement { design: 1, x: 1.0, ..Placement::default() }];
        let (owners, s) =
            coupled_sources(&Air::default(), &[r, None], &placed, Around::Open(Ground::None), |p| p).unwrap();
        assert_eq!((owners, s[0].len()), (vec![0], 1));
    }
}
