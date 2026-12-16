//! Networks that load each other through the air: the radiators of several cabinets, or of
//! one, solved together, each opening's pressure being what every opening's flow makes there.
//!
//! For the stack, and whoever changes how openings radiate. Each network enters through its
//! [`Ports`]: held at pressures π, its radiators' flows are U = V·b − A·π. The openings load
//! them with π = Z·U, Z the radiation matrix, so the flows solve (I + A·Z)·U = V·b at each
//! frequency, A block-diagonal (one block per network), V each network's drive.
//!
//! The radiation matrix treats each opening as a monopole, as [`crate::field`] does, in free
//! field or over a rigid ground (the plane y = 0, each opening getting its image), or in a
//! closed room ([`Around`]):
//! - between two openings at distance r: jωρ·e^(−jkr)/(4πr), r floored at the larger of
//!   [`field::NEAR`] and the openings' mean equivalent radius √(area/π);
//! - between two openings of one flat face ([`Patch`]): the same resistance, and the reactance
//!   of two rectangular pistons in one flange ([`acoustics::rect_pair`]), the reactance their
//!   own loads take too. So a mouth cut into touching pieces, as packed cabinets cut a joined
//!   one, keeps the whole mouth's air mass. Over a rigid ground, the images of a face standing
//!   on it lie in the same flange, and load its openings the same way: a slot on the ground and
//!   its image make one slot of twice the height. A face lying on the ground has the ground for
//!   flange already: its images add their resistance only ([`Footing`]);
//! - an opening's own load: the resistance of a monopole, ρck²/(4π), so that the power the
//!   openings put out is the power their field carries away; and the reactance of the flanged
//!   pistons it stands for, in parallel, sharing its area, circles or rectangles as the
//!   radiator's are: the air mass the tunings count (`acoustics::radiation_impedance`). A
//!   radiator of n separate openings spread over k ≤ n points has n/k pistons at each, so its
//!   own load keeps the reactance of the network's radiator, plus what its points add to each
//!   other;
//! - in a room: the same over its floor taken as rigid, plus what the walls and the ceiling
//!   add, and the floor's absorption takes ([`Room::reflections`]).
//!
//! A radiator with several openings splits its flow by their shares; its pressure is their
//! pressures' average, weighted the same, which keeps the matrix symmetric (reciprocity).
//!
//! Not modelled, as in `field`: openings radiate from their centres (the resistances, and the
//! reactances between faces), and cabinets neither shadow nor scatter. Fine while openings are
//! small against the wavelength and against their distances. A face counts as an infinite
//! flange: right between openings close against its size, up to twice the reactance of free
//! field for openings far apart on a small face. Compared with the isolated half-space load, an opening on the ground gets the same resistance at low frequency (its image doubles
//! it), plus the mass of its image: without a [`Patch`], that of a point at its equivalent
//! radius.

use std::f64::consts::PI;

use num_complex::Complex64 as C64;

use crate::acoustics::{self, Air};
use crate::field::{self, Ground};
use crate::linalg;
use crate::network::{Error, Ports};
use crate::room::Room;

/// Where the openings radiate.
#[derive(Clone, Copy, Debug)]
pub enum Around<'a> {
    /// The open air, over a ground or in free field.
    Open(Ground),
    /// A closed room, the openings' positions given in its frame.
    Room(&'a Room),
}

/// One opening of a radiator: where it is (m), its area (m²), its share of the radiator's
/// flow (the shares of a radiator's openings add up to 1), how many separate flanged pistons
/// of equal area it stands for, and their side across if they are rectangles: its own
/// reactance is theirs, in parallel. With a `patch`, it lies in a flat face with others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    pub at: [f64; 3],
    pub area: f64,
    pub share: f64,
    pub pistons: f64,
    pub side: Option<f64>,
    pub patch: Option<Patch>,
}

/// An opening as a rectangle in a flat face: the face, an id that every opening of the same
/// face shares, and the opening's centre and size (m) along the face's two axes, in a frame
/// all its openings share (heights as the openings' `at`), and how the face meets the ground.
/// The air between openings of one face moves as over a flange.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    pub face: usize,
    pub centre: [f64; 2],
    pub size: [f64; 2],
    pub footing: Footing,
}

/// How a face meets a rigid ground. Every patch of one face gives the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Footing {
    /// Clear of it: its openings' images load them as points do.
    Clear,
    /// Upright on it, its patches' coordinate `0` or `1` being the height: the face and its
    /// image make one flange.
    Standing(usize),
    /// On it, facing it: the ground is the face's flange.
    Lying,
}

/// A network among others: its ports, its drive at each of their frequencies (volts rms, its
/// filters included; 0 for a silent one, whose cone still moves with the others' pressure),
/// and the openings of each of its radiators, in the order of `ports.radiators`.
#[derive(Clone, Debug)]
pub struct Member<'a> {
    pub ports: &'a Ports,
    pub drive: Vec<C64>,
    pub openings: Vec<Vec<Opening>>,
}

/// The reactances of pairs of patches already computed at one frequency, by the pair's
/// sizes and offset in micrometres: the patches of identical cabinets repeat.
type Reactances = std::collections::HashMap<[i64; 6], f64>;

/// Returns the reactance between patches `p` and `q` of one face at `f` (Hz), from
/// `known` if there. Near each other, as their pistons' in a common flange; farther than twice
/// their half-diagonals added, as two points' in one: jωρ·e^(−jkr)/(2πr), within a few percent.
fn face_reactance(air: &Air, f: f64, p: &Patch, q: &Patch, known: &mut Reactances) -> f64 {
    let d = [q.centre[0] - p.centre[0], q.centre[1] - p.centre[1]];
    let r = d[0].hypot(d[1]);
    if r > p.size[0].hypot(p.size[1]) + q.size[0].hypot(q.size[1]) {
        return f * air.rho / r * (air.wavenumber(f) * r).cos();
    }
    let um = |x: f64| (x * 1e6).round() as i64;
    let key = [um(p.size[0]), um(p.size[1]), um(q.size[0]), um(q.size[1]), um(d[0]), um(d[1])];
    *known.entry(key).or_insert_with(|| acoustics::rect_pair(air, p.size, q.size, d, f).im)
}

/// Returns the load of opening `k` from the flow of opening `l` at `f` (Hz): Pa per m³/s,
/// `same` if they are one opening. If both lie in one face, the reactance is their pistons'
/// in a common flange ([`face_reactance`], `known` keeping those computed). Over a rigid
/// ground, `l`'s image adds its part: a point's, or, if their face stands on the ground, a
/// mirrored piston's in the same flange; if it lies on the ground, its resistance only.
fn load(air: &Air, f: f64, k: &Opening, l: &Opening, same: bool, ground: Ground, known: &mut Reactances) -> C64 {
    let kw = air.wavenumber(f);
    let jwr = C64::new(0.0, 2.0 * PI * f * air.rho / (4.0 * PI));
    let floor = field::NEAR.max(((k.area / PI).sqrt() + (l.area / PI).sqrt()) / 2.0);
    let g = |r: f64| jwr * C64::from_polar(1.0 / r.max(floor), -kw * r.max(floor));
    let mut z = if same {
        let pistons = acoustics::radiation_impedance(air, k.area / k.pistons, 1, k.side, f) / k.pistons;
        C64::new(air.rho * air.c * kw * kw / (4.0 * PI), pistons.im)
    } else {
        let point = g(field::distance(k.at, l.at));
        match (k.patch, l.patch) {
            (Some(p), Some(q)) if p.face == q.face => C64::new(point.re, face_reactance(air, f, &p, &q, known)),
            _ => point,
        }
    };
    if ground == Ground::Rigid {
        let image = g(field::distance(k.at, [l.at[0], -l.at[1], l.at[2]]));
        z += match (k.patch, l.patch) {
            (Some(p), Some(q)) if p.face == q.face => match p.footing {
                Footing::Standing(up) => {
                    let mut mirrored = q;
                    mirrored.centre[up] = -q.centre[up];
                    C64::new(image.re, face_reactance(air, f, &p, &mirrored, known))
                }
                Footing::Lying => C64::new(image.re, 0.0),
                Footing::Clear => image,
            },
            _ => image,
        };
    }
    z
}

/// Returns the radiation matrix of `radiators`, each given by its openings, at `f` (Hz), the
/// openings radiating `around`: R × R, row-major, the pressure (Pa) at radiator i per unit flow
/// (m³/s) of radiator j. Symmetric.
pub fn radiation_matrix(air: &Air, f: f64, radiators: &[&[Opening]], around: Around) -> Vec<C64> {
    let r = radiators.len();
    let all: Vec<(usize, Opening)> =
        radiators.iter().enumerate().flat_map(|(i, os)| os.iter().map(move |o| (i, *o))).collect();
    // in a room: the open air over its floor, the openings' heights taken from it, plus the room's part
    let (ground, floor) = match around {
        Around::Open(g) => (g, 0.0),
        Around::Room(room) => (Ground::Rigid, room.min()[1]),
    };
    let lift = |o: &Opening| {
        let mut patch = o.patch;
        if let Some(Patch { footing: Footing::Standing(up), ref mut centre, .. }) = patch {
            centre[up] -= floor;
        }
        Opening { at: [o.at[0], o.at[1] - floor, o.at[2]], patch, ..*o }
    };
    let mut z = vec![C64::ZERO; r * r];
    let mut known = Reactances::new();
    for (a, &(i, k)) in all.iter().enumerate() {
        for (b, &(j, l)) in all.iter().enumerate().skip(a) {
            let w = k.share * l.share * load(air, f, &lift(&k), &lift(&l), a == b, ground, &mut known);
            z[i * r + j] += w;
            if a != b {
                z[j * r + i] += w;
            }
        }
    }
    if let Around::Room(room) = around {
        let groups: Vec<Vec<([f64; 3], f64)>> =
            radiators.iter().map(|os| os.iter().map(|o| (o.at, o.share)).collect()).collect();
        let groups: Vec<&[([f64; 3], f64)]> = groups.iter().map(Vec::as_slice).collect();
        for (z, v) in z.iter_mut().zip(room.reflections(air, f, &groups)) {
            *z += v;
        }
    }
    z
}

/// Returns each member's radiators' flows (m³/s rms, out of its cabinet) at each frequency,
/// as `flows[member][radiator][frequency]`, the openings radiating `around`.
///
/// Fails if the members were not reduced over the same frequencies, if a member's drive or
/// openings do not match its ports, or if the equations are singular at some frequency.
pub fn solve(air: &Air, members: &[Member], around: Around) -> Result<Vec<Vec<Vec<C64>>>, Error> {
    let all: Vec<&[Opening]> = members.iter().flat_map(|m| m.openings.iter().map(Vec::as_slice)).collect();
    solve_with(members, |_, f| radiation_matrix(air, f, &all, around))
}

/// Returns the flows as [`solve`] does, the radiators loaded by `load(fi, f)`: the matrix Z
/// (R × R, row-major, all members' radiators in order) at index `fi` of the frequencies, `f` Hz.
pub fn solve_with(members: &[Member], load: impl Fn(usize, f64) -> Vec<C64>) -> Result<Vec<Vec<Vec<C64>>>, Error> {
    solve_observed(members, load, |_, _, _| {})
}

/// A member's loaded curves. Impedance is undefined at zero drive. Excursion is peak mm per driver.
#[derive(Clone, Debug)]
pub struct Response {
    pub impedance: Vec<C64>,
    pub excursion: Vec<Vec<f64>>,
    /// Net acoustic watts delivered by each radiator, including mutual loading.
    pub power: Vec<Vec<f64>>,
}

/// Volume velocity by member, radiator and frequency.
pub type Flows = Vec<Vec<Vec<C64>>>;

/// Solves once and recovers driver motion from the reduced network at the loaded port pressures.
pub fn responses(air: &Air, members: &[Member], around: Around) -> Result<(Flows, Vec<Response>), Error> {
    let all: Vec<_> = members.iter().flat_map(|m| m.openings.iter().map(Vec::as_slice)).collect();
    responses_with(members, |_, f| radiation_matrix(air, f, &all, around))
}

/// Recovers loaded driver curves for a prescribed radiation matrix.
fn responses_with(members: &[Member], load: impl Fn(usize, f64) -> Vec<C64>) -> Result<(Flows, Vec<Response>), Error> {
    let mut curves: Vec<_> = members
        .iter()
        .map(|m| Response {
            impedance: Vec::new(),
            excursion: vec![Vec::new(); m.ports.drivers.len()],
            power: vec![Vec::new(); m.openings.len()],
        })
        .collect();
    let flows = solve_observed(members, load, |fi, z, u| {
        let mut start = 0;
        for (m, c) in members.iter().zip(&mut curves) {
            let f = m.ports.freqs[fi];
            let v = m.drive[fi];
            let r = m.openings.len();
            let mut pressure = Vec::with_capacity(r);
            for (j, power) in c.power.iter_mut().enumerate() {
                let i = start + j;
                let p: C64 = z[i * u.len()..(i + 1) * u.len()].iter().zip(u).map(|(z, u)| z * u).sum();
                power.push((p * u[i].conj()).re);
                pressure.push(p);
            }
            start += r;
            let mut current = C64::ZERO;
            for ((_, d, rows), x) in m.ports.drivers.iter().zip(&mut c.excursion) {
                let row = &rows[fi * (r + 1)..(fi + 1) * (r + 1)];
                let flow = row[0] * v + row[1..].iter().zip(&pressure).map(|(a, p)| a * p).sum::<C64>();
                let velocity = flow / d.sd;
                current += (v - d.bl * velocity) / d.source(1.0, f).zeb;
                x.push(1e3 * std::f64::consts::SQRT_2 * velocity.norm() / (2.0 * PI * f));
            }
            c.impedance.push(if v == C64::ZERO { C64::new(f64::NAN, 0.) } else { v / current });
        }
    })?;
    Ok((flows, curves))
}

/// Calls `observe` with the frequency index, radiation matrix and solved flows before reuse.
fn solve_observed(
    members: &[Member],
    load: impl Fn(usize, f64) -> Vec<C64>,
    mut observe: impl FnMut(usize, &[C64], &[C64]),
) -> Result<Vec<Vec<Vec<C64>>>, Error> {
    let Some(first) = members.first() else { return Ok(Vec::new()) };
    let freqs = &first.ports.freqs;
    for m in members {
        let r = m.ports.radiators.len();
        if m.ports.freqs != *freqs || m.drive.len() != freqs.len() || m.openings.len() != r {
            return Err(Error::InvalidElement(
                "coupled networks need the same frequencies, a drive at each, and the openings of each radiator".into(),
            ));
        }
        if m.openings
            .iter()
            .any(|o| o.is_empty() || o.iter().any(|o| !(o.area > 0.0 && o.share > 0.0 && o.pistons > 0.0)))
        {
            return Err(Error::InvalidElement("each radiator needs openings of area, share and pistons > 0".into()));
        }
    }
    // where each member's radiators start among all of them
    let starts: Vec<usize> =
        members.iter().scan(0, |s, m| Some(std::mem::replace(s, *s + m.ports.radiators.len()))).collect();
    let n = starts.last().unwrap() + members.last().unwrap().ports.radiators.len();
    let mut flows: Vec<Vec<Vec<C64>>> =
        members.iter().map(|m| vec![vec![C64::ZERO; freqs.len()]; m.ports.radiators.len()]).collect();
    let mut a = vec![C64::ZERO; n * n];
    let mut x = vec![C64::ZERO; n];
    for (fi, &f) in freqs.iter().enumerate() {
        let z = load(fi, f);
        a.fill(C64::ZERO);
        for (m, &s) in members.iter().zip(&starts) {
            let (r, block) = (m.ports.radiators.len(), &m.ports.a[fi]);
            for i in 0..r {
                a[(s + i) * n + s + i] += C64::ONE;
                for k in 0..r {
                    let aik = block[i * r + k];
                    for j in 0..n {
                        a[(s + i) * n + j] += aik * z[(s + k) * n + j];
                    }
                }
                x[s + i] = m.drive[fi] * m.ports.b[fi][i];
            }
        }
        linalg::solve_in_place(&mut a, &mut x, n).map_err(|()| Error::Singular(f))?;
        if !x.iter().all(|v| v.is_finite()) {
            return Err(Error::Singular(f));
        }
        observe(fi, &z, &x);
        for ((m, &s), out) in members.iter().zip(&starts).zip(&mut flows) {
            for (i, fl) in out.iter_mut().enumerate().take(m.ports.radiators.len()) {
                fl[fi] = x[s + i];
            }
        }
    }
    Ok(flows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::ThieleSmall;
    use crate::network::{Element, Network};

    const AIR: Air = Air { rho: 1.205, c: 343.0 };

    /// An 18-inch driver in a vented box: a cone and a port, two radiators.
    fn vented() -> Network {
        let ts = ThieleSmall {
            fs: 33.0,
            re: 5.3,
            le: 1.5e-3,
            qes: 0.28,
            qms: 6.0,
            vas: 0.215,
            sd: 0.1225,
            xmax: 0.012,
            p_rated: 1200.0,
        };
        let mut net = Network::new(AIR);
        let (front, rear, mouth) = (net.node(), net.node(), net.node());
        net.add(Element::Driver { front, rear, driver: ts.to_driver(&AIR), count: 1 }).unwrap();
        net.add(Element::Radiator { node: front, area: 0.1225, count: 1, side: None, name: "cone".into() }).unwrap();
        net.add(Element::Chamber { node: rear, volume: 0.12 }).unwrap();
        net.add(Element::Duct { a: rear, b: mouth, area: 0.012, length: 0.35 }).unwrap();
        net.add(Element::Radiator { node: mouth, area: 0.012, count: 1, side: None, name: "port".into() }).unwrap();
        net
    }

    fn freqs() -> Vec<f64> {
        crate::acoustics::log_frequencies(10.0, 400.0, 60)
    }

    #[test]
    fn the_ports_under_the_isolated_loads_give_the_network_s_own_solution() {
        let net = vented();
        let fs = freqs();
        let ports = net.ports(&fs).unwrap();
        let eg = 2.83;
        let opening =
            |area: f64| vec![Opening { at: [0.0; 3], area, share: 1.0, pistons: 1.0, side: None, patch: None }];
        let member = Member {
            ports: &ports,
            drive: vec![C64::from(eg); fs.len()],
            openings: vec![opening(0.1225), opening(0.012)],
        };
        // the isolated model: each radiator its own half-space piston load, no coupling
        let isolated = |_: usize, f: f64| {
            let z: Vec<C64> = ports
                .radiators
                .iter()
                .map(|&e| match &net.elements()[e] {
                    Element::Radiator { area, count, side, .. } => {
                        acoustics::radiation_impedance(&AIR, *area, *count, *side, f)
                    }
                    _ => unreachable!(),
                })
                .collect();
            vec![z[0], C64::ZERO, C64::ZERO, z[1]]
        };
        let (flows, curves) = responses_with(&[member], isolated).unwrap();
        let s = net.solve(&fs, eg).unwrap();
        let reference = crate::Charts::new(&s);
        for (i, z) in reference.impedance.iter().enumerate() {
            assert!((curves[0].impedance[i] - z).norm() < 1e-10);
            assert!((curves[0].excursion[0][i] - reference.excursion[0][i]).abs() < 1e-10);
        }
        for (i, &e) in ports.radiators.iter().enumerate() {
            for (fi, u) in flows[0][i].iter().enumerate() {
                assert!((u - s.flow[e][fi]).norm() <= 1e-12 * s.flow[e][fi].norm(), "radiator {i} at {} Hz", fs[fi]);
            }
        }
    }

    /// Two vents drawn at one point, or three at two, keep the reactance of the network's
    /// radiator of that count, besides what the points add to each other.
    #[test]
    fn pistons_spread_over_fewer_points_keep_the_radiator_s_reactance() {
        let (area, f) = (0.024, 60.0);
        for (count, points) in [(1, 1), (2, 1), (3, 1), (3, 2), (4, 2)] {
            let k = f64::from(points);
            let at = |i: u32| [10.0 * f64::from(i), 0.5, 0.0];
            let openings: Vec<Opening> = (0..points)
                .map(|i| Opening {
                    at: at(i),
                    area: area / k,
                    share: 1.0 / k,
                    pistons: f64::from(count) / k,
                    side: None,
                    patch: None,
                })
                .collect();
            let z = radiation_matrix(&AIR, f, &[&openings], Around::Open(Ground::None))[0];
            let mutual: C64 = (0..points)
                .flat_map(|i| (0..points).filter(move |&j| j != i).map(move |j| (i, j)))
                .map(|(i, j)| {
                    let (a, b) = (&openings[i as usize], &openings[j as usize]);
                    load(&AIR, f, a, b, false, Ground::None, &mut Reactances::new()) / (k * k)
                })
                .sum();
            let want = acoustics::radiation_impedance(&AIR, area, count, None, f).im;
            assert!(((z - mutual).im - want).abs() < 1e-12 * want, "{count} vents at {points} points");
        }
        let slot = Opening { at: [0.0, 0.5, 0.0], area, share: 1.0, pistons: 2.0, side: Some(0.04), patch: None };
        let z = radiation_matrix(&AIR, f, &[&[slot]], Around::Open(Ground::None))[0];
        let want = acoustics::radiation_impedance(&AIR, area, 2, Some(0.04), f).im;
        assert!((z.im - want).abs() < 1e-12 * want, "two slots at one point");
    }

    /// A slot cut into touching pieces along its length, each an opening of one face: the
    /// radiator's reactance is the whole slot's, its resistance too at low frequency. Exact in
    /// two; in four, the end pieces are far enough apart to load each other as points, which
    /// holds while the phase across a piece is small (below 100 Hz here).
    #[test]
    fn a_mouth_cut_into_pieces_keeps_its_air_mass() {
        let (length, height) = (2.4, 0.1);
        let patch =
            |x: f64, w: f64| Some(Patch { face: 7, centre: [x, 0.5], size: [w, height], footing: Footing::Clear });
        let whole = [Opening {
            at: [0.0, 0.5, 0.0],
            area: length * height,
            share: 1.0,
            pistons: 1.0,
            side: Some(height),
            patch: patch(0.0, length),
        }];
        for (n, within) in [(2, 1e-5), (4, 1e-3)] {
            let w = length / f64::from(n);
            let pieces: Vec<Opening> = (0..n)
                .map(|i| {
                    let x = -length / 2.0 + w * (f64::from(i) + 0.5);
                    Opening {
                        at: [x, 0.5, 0.0],
                        area: w * height,
                        share: 1.0 / f64::from(n),
                        patch: patch(x, w),
                        ..whole[0]
                    }
                })
                .collect();
            for f in [5.0, 60.0, 200.0].into_iter().filter(|&f| n == 2 || f < 100.0) {
                let z = |o: &[Opening]| radiation_matrix(&AIR, f, &[o], Around::Open(Ground::None))[0];
                let (cut, one) = (z(&pieces), z(&whole));
                assert!((cut.im - one.im).abs() < within * one.im.abs(), "{n} pieces at {f} Hz: {cut} against {one}");
                if f < 10.0 {
                    assert!((cut.re - one.re).abs() < 1e-2 * one.re, "{n} pieces at {f} Hz: {cut} against {one}");
                }
            }
        }
    }

    /// Over a rigid ground, a slot at the foot of a face standing on it and its image make one
    /// slot of twice the height; on a face lying on it, the image adds no air mass.
    #[test]
    fn the_ground_extends_a_face_or_is_one() {
        let (w, h) = (1.2, 0.1);
        let slot = |footing, centre| Opening {
            at: [0.0, h / 2.0, 0.0],
            area: w * h,
            share: 1.0,
            pistons: 1.0,
            side: Some(h),
            patch: Some(Patch { face: 0, centre, size: [w, h], footing }),
        };
        for f in [10.0, 60.0, 200.0] {
            let z = |o: Opening, g| radiation_matrix(&AIR, f, &[&[o]], Around::Open(g))[0];
            let standing = z(slot(Footing::Standing(1), [0.0, h / 2.0]), Ground::Rigid);
            let double = 2.0 * acoustics::radiation_impedance(&AIR, 2.0 * w * h, 1, Some(2.0 * h), f).im;
            assert!((standing.im - double).abs() < 1e-5 * double, "{f} Hz: {standing} against {double}");
            let lying = slot(Footing::Lying, [0.0, 0.0]);
            let (on, alone) = (z(lying, Ground::Rigid), z(lying, Ground::None));
            assert_eq!(on.im, alone.im);
            assert!(on.re > 1.9 * alone.re, "{f} Hz: {on} against {alone}");
        }
    }

    #[test]
    fn the_radiation_matrix_is_symmetric() {
        let o = |x: f64, y: f64, area: f64, share: f64| Opening {
            at: [x, y, 0.0],
            area,
            share,
            pistons: 1.0,
            side: None,
            patch: None,
        };
        let a = [o(0.3, 0.4, 0.12, 1.0)];
        let b = [o(0.1, 0.05, 0.006, 0.5), o(0.5, 0.05, 0.006, 0.5)];
        let c = [o(1.4, 0.4, 0.12, 1.0)];
        let room = Room::new([-4.0, 0.0, -2.0], [6.0, 4.0, 9.0], [[0.1; 2]; 3]).unwrap();
        for around in [Around::Open(Ground::Rigid), Around::Room(&room)] {
            let z = radiation_matrix(&AIR, 80.0, &[&a, &b, &c], around);
            for i in 0..3 {
                for j in 0..3 {
                    assert_eq!(z[i * 3 + j], z[j * 3 + i]);
                }
            }
        }
    }

    /// The power the coupled openings put out, Re(Uᴴ·Z·U), against the power their field
    /// carries through a far hemisphere (rigid ground) or sphere (free field).
    #[test]
    fn the_openings_put_out_the_power_their_field_carries_away() {
        let net = vented();
        let fs = [25.0, 45.0, 90.0];
        let ports = net.ports(&fs).unwrap();
        for ground in [Ground::Rigid, Ground::None] {
            let cabinet = |x: f64, z: f64, gain: f64| Member {
                ports: &ports,
                drive: vec![C64::from(2.83 * gain); fs.len()],
                openings: vec![
                    vec![Opening {
                        at: [x + 0.3, 0.45, z],
                        area: 0.1225,
                        share: 1.0,
                        pistons: 1.0,
                        side: None,
                        patch: None,
                    }],
                    vec![Opening {
                        at: [x + 0.3, 0.08, z],
                        area: 0.012,
                        share: 1.0,
                        pistons: 1.0,
                        side: None,
                        patch: None,
                    }],
                ],
            };
            // two cabinets side by side, and a third behind, playing half as loud
            let members = [cabinet(0.0, 0.0, 1.0), cabinet(0.62, 0.0, 1.0), cabinet(0.3, -1.2, 0.5)];
            let flows = solve(&AIR, &members, Around::Open(ground)).unwrap();
            let openings: Vec<&[Opening]> = members.iter().flat_map(|m| m.openings.iter().map(Vec::as_slice)).collect();
            for (fi, &f) in fs.iter().enumerate() {
                let u: Vec<C64> = flows.iter().flat_map(|m| m.iter().map(|r| r[fi])).collect();
                let z = radiation_matrix(&AIR, f, &openings, Around::Open(ground));
                let n = u.len();
                let put: f64 = (0..n)
                    .flat_map(|i| (0..n).map(move |j| (i, j)))
                    .map(|(i, j)| (u[i].conj() * z[i * n + j] * u[j]).re)
                    .sum();
                let sources: Vec<field::Source> =
                    openings.iter().zip(&u).map(|(o, u)| field::Source { at: o[0].at, u: *u }).collect();
                // far-field intensity |p|²/(ρc) over the sphere of radius 400 m: Gauss–Legendre in
                // cos θ (θ from the vertical), uniform in φ; over the ground, the upper half only
                let (radius, nt, np) = (400.0, 48, 96);
                let (nodes, weights) = gauss_legendre(nt);
                let mut carried = 0.0;
                for (c, w) in nodes.iter().zip(&weights) {
                    let (lo, hi) = if ground == Ground::Rigid { (0.0, 1.0) } else { (-1.0, 1.0) };
                    let ct = lo + (hi - lo) * (c + 1.0) / 2.0;
                    let st = (1.0 - ct * ct).sqrt();
                    for k in 0..np {
                        let phi = 2.0 * PI * k as f64 / np as f64;
                        let at = [radius * st * phi.cos(), radius * ct, radius * st * phi.sin()];
                        let p = field::pressure(&AIR, f, &sources, ground, at);
                        carried += w * (hi - lo) / 2.0 * (2.0 * PI / np as f64) * radius * radius * p.norm_sqr()
                            / (AIR.rho * AIR.c);
                    }
                }
                assert!(
                    (put - carried).abs() < 2e-3 * put,
                    "{ground:?} at {f} Hz: put out {put:e} W, carried {carried:e} W"
                );
            }
        }
    }

    /// Returns the nodes and weights of `n`-point Gauss–Legendre quadrature on [−1, 1].
    fn gauss_legendre(n: usize) -> (Vec<f64>, Vec<f64>) {
        let (mut x, mut w) = (vec![0.0; n], vec![0.0; n]);
        for i in 0..n {
            let mut t = (PI * (i as f64 + 0.75) / (n as f64 + 0.5)).cos();
            let mut dp = 0.0;
            for _ in 0..100 {
                let (mut p0, mut p1) = (1.0, t);
                for k in 2..=n {
                    let p2 = ((2 * k - 1) as f64 * t * p1 - (k - 1) as f64 * p0) / k as f64;
                    (p0, p1) = (p1, p2);
                }
                dp = n as f64 * (t * p1 - p0) / (t * t - 1.0);
                let dt = p1 / dp;
                t -= dt;
                if dt.abs() < 1e-15 {
                    break;
                }
            }
            x[i] = t;
            w[i] = 2.0 / ((1.0 - t * t) * dp * dp);
        }
        (x, w)
    }

    /// Rigid walls absorb nothing, so the openings put out no power: every load is a mass or
    /// a spring, the open air's radiation resistance cancelled by the room's.
    #[test]
    fn in_a_rigid_room_the_loads_are_reactive() {
        let room = Room::new([-3.0, 0.0, -1.5], [5.0, 3.5, 7.0], [[0.0; 2]; 3]).unwrap();
        let o = |x: f64, y: f64, area: f64| {
            [Opening { at: [x, y, 0.0], area, share: 1.0, pistons: 1.0, side: None, patch: None }]
        };
        let (cone, port, beside) = (o(0.3, 0.45, 0.1225), o(0.3, 0.1, 0.012), o(1.0, 0.45, 0.1225));
        for f in [23.0, 61.0, 140.0, 310.0] {
            let z = radiation_matrix(&AIR, f, &[&cone, &port, &beside], Around::Room(&room));
            for v in &z {
                assert!(v.re.abs() < 1e-9 * v.norm(), "{f} Hz: {v}");
            }
        }
    }

    #[test]
    fn far_apart_cabinets_barely_load_each_other() {
        let net = vented();
        let fs = freqs();
        let ports = net.ports(&fs).unwrap();
        let cabinet = |x: f64| Member {
            ports: &ports,
            drive: vec![C64::from(2.83); fs.len()],
            openings: vec![
                vec![Opening { at: [x, 0.45, 0.0], area: 0.1225, share: 1.0, pistons: 1.0, side: None, patch: None }],
                vec![Opening { at: [x, 0.08, 0.0], area: 0.012, share: 1.0, pistons: 1.0, side: None, patch: None }],
            ],
        };
        let alone = solve(&AIR, &[cabinet(0.0)], Around::Open(Ground::None)).unwrap();
        let far = solve(&AIR, &[cabinet(0.0), cabinet(1e4)], Around::Open(Ground::None)).unwrap();
        for r in 0..2 {
            for fi in 0..fs.len() {
                assert!((far[0][r][fi] - alone[0][r][fi]).norm() < 1e-3 * alone[0][r][fi].norm());
            }
        }
    }
}
