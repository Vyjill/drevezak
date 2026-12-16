//! Acoustic networks: nodes joined by elements, solved at each frequency by modified
//! nodal analysis.
//!
//! Each node holds one acoustic pressure. Node [`GROUND`] is the ambient air (p = 0).
//! The unknowns are the pressure of every other node and one volume velocity per
//! element. The equations are the flow balance at each node and one constitutive
//! equation per element. Two-ports enter in ABCD form rather than as admittances, so
//! the system stays regular where a duct is a whole number of half-wavelengths long
//! (B = 0, where its admittance matrix does not exist).

use std::fmt;

use num_complex::Complex64 as C64;

use crate::acoustics::{self, Abcd, Air};
use crate::driver::Driver;
use crate::linalg;

/// Index of a node in a [`Network`].
pub type Node = usize;

/// The ambient air outside the cabinet: pressure 0, present in every network.
pub const GROUND: Node = 0;

/// A network element. Each one carries one volume velocity, its *flow* in [`Solution::flow`],
/// in the direction its variant gives.
#[derive(Clone, Debug, PartialEq)]
pub enum Element {
    /// Closed volume `volume` (m³) at `node`: a lumped compliance to ambient.
    /// Flow: into the volume.
    Chamber { node: Node, volume: f64 },
    /// Lumped series branch from `a` to `b`: R + jωM + 1/(jωC), with R in Pa·s/m³, M in
    /// kg/m⁴ and C in m³/Pa. `compliance: None` means no compliance (the branch passes a
    /// steady flow). Flow: from `a` to `b`.
    Branch { a: Node, b: Node, resistance: f64, mass: f64, compliance: Option<f64> },
    /// Lossless straight duct from `a` to `b`. Flow: out of end `b`.
    Duct { a: Node, b: Node, area: f64, length: f64 },
    /// Segment whose area goes linearly from `area_a` at `a` to `area_b` at `b`
    /// (see [`acoustics::par`]). Flow: out of end `b`.
    Par { a: Node, b: Node, area_a: f64, area_b: f64, length: f64 },
    /// `count` identical openings of total area `area` at `node`, each radiating into
    /// half-space: rectangles `side` across if given, else circles
    /// (see [`acoustics::radiation_impedance`]). `name` labels its curves in the charts; it
    /// must be unique. Flow: out of the cabinet.
    Radiator { node: Node, area: f64, count: u32, side: Option<f64>, name: String },
    /// `count` identical drivers wired in parallel, cone front facing `front`, rear
    /// facing `rear`. Flow: cone volume velocity, into `front` and out of `rear`.
    Driver { front: Node, rear: Node, driver: Driver, count: u32 },
}

/// What can go wrong building or solving a network.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// An element refers to a node the network does not have.
    UnknownNode(Node),
    /// An element has an invalid parameter; the message says which.
    InvalidElement(String),
    /// No element is attached to this node.
    UnconnectedNode(Node),
    /// The network has no driver.
    NoDriver,
    /// Frequencies must be finite, > 0 and strictly increasing, and there must be at least one.
    InvalidFrequencies,
    /// The drive voltage must be finite and > 0.
    InvalidVoltage,
    /// The equations have no unique solution at this frequency (Hz): typically part of
    /// the network is joined neither to ground nor to a driver.
    Singular(f64),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownNode(n) => write!(f, "node {n} does not exist"),
            Self::InvalidElement(msg) => f.write_str(msg),
            Self::UnconnectedNode(n) => write!(f, "node {n} has no element attached"),
            Self::NoDriver => f.write_str("the network has no driver"),
            Self::InvalidFrequencies => f.write_str("frequencies must be finite, > 0 and strictly increasing"),
            Self::InvalidVoltage => f.write_str("the drive voltage must be finite and > 0"),
            Self::Singular(hz) => write!(f, "no unique solution at {hz} Hz: is part of the network isolated?"),
        }
    }
}

impl std::error::Error for Error {}

/// How an element enters the equations at one frequency.
enum Stamp {
    /// p_a − p_b = z·u.
    Impedance { a: Node, b: Node, z: C64 },
    /// (p_a, u_a) = T · (p_b, u), with u the flow out of end `b`.
    TwoPort { a: Node, b: Node, t: Abcd },
    /// p_front − p_rear = p − z·u, with u the flow into `front`.
    Source { front: Node, rear: Node, p: C64, z: C64 },
}

impl Element {
    /// Returns the nodes the element touches: one for chambers and radiators, two otherwise.
    pub fn nodes(&self) -> (Node, Option<Node>) {
        match *self {
            Self::Chamber { node, .. } | Self::Radiator { node, .. } => (node, None),
            Self::Branch { a, b, .. } | Self::Duct { a, b, .. } | Self::Par { a, b, .. } => (a, Some(b)),
            Self::Driver { front, rear, .. } => (front, Some(rear)),
        }
    }

    /// Checks the parameters that do not depend on the rest of the network.
    fn validate(&self) -> Result<(), Error> {
        let invalid = |what: &str| Err(Error::InvalidElement(what.to_owned()));
        let positive = |x: f64| x.is_finite() && x > 0.0;
        match self.nodes() {
            (GROUND, None) => return invalid("chambers and radiators cannot sit on ground"),
            (a, Some(b)) if a == b => return invalid("an element cannot join a node to itself"),
            _ => {}
        }
        match self {
            Self::Chamber { volume, .. } if !positive(*volume) => invalid("chamber volume must be > 0"),
            Self::Branch { resistance, mass, compliance, .. }
                if !(*resistance >= 0.0 && resistance.is_finite() && *mass >= 0.0 && mass.is_finite())
                    || compliance.is_some_and(|c| !positive(c)) =>
            {
                invalid("branch resistance and mass must be ≥ 0, compliance > 0")
            }
            Self::Duct { area, length, .. } if !(positive(*area) && positive(*length)) => {
                invalid("duct area and length must be > 0")
            }
            Self::Par { area_a, area_b, length, .. }
                if !(positive(*area_a) && positive(*area_b) && positive(*length)) =>
            {
                invalid("Par areas and length must be > 0")
            }
            Self::Radiator { area, count, side, name, .. }
                if !positive(*area) || *count == 0 || name.is_empty() || side.is_some_and(|s| !positive(s)) =>
            {
                invalid("radiator needs an area > 0, a count ≥ 1, a name, and a side > 0 if any")
            }
            Self::Driver { driver: d, count, .. }
                if *count == 0
                    || ![d.re, d.bl, d.mms, d.cms, d.sd, d.xmax, d.p_rated].into_iter().all(positive)
                    || ![d.le, d.rms].into_iter().all(|x| x.is_finite() && x >= 0.0) =>
            {
                invalid("driver needs a count ≥ 1, Le and Rms ≥ 0, every other parameter > 0")
            }
            _ => Ok(()),
        }
    }

    fn stamp(&self, air: &Air, eg: f64, f: f64) -> Stamp {
        let w = 2.0 * std::f64::consts::PI * f;
        match self {
            Self::Chamber { node, volume } => {
                Stamp::Impedance { a: *node, b: GROUND, z: acoustics::chamber_impedance(air, *volume, f) }
            }
            Self::Radiator { node, area, count, side, .. } => Stamp::Impedance {
                a: *node,
                b: GROUND,
                z: acoustics::radiation_impedance(air, *area, *count, *side, f),
            },
            Self::Branch { a, b, resistance, mass, compliance } => {
                let zc = compliance.map_or(C64::ZERO, |c| 1.0 / C64::new(0.0, w * c));
                Stamp::Impedance { a: *a, b: *b, z: C64::new(*resistance, w * mass) + zc }
            }
            Self::Duct { a, b, area, length } => {
                Stamp::TwoPort { a: *a, b: *b, t: acoustics::duct(air, *area, *length, f) }
            }
            Self::Par { a, b, area_a, area_b, length } => {
                Stamp::TwoPort { a: *a, b: *b, t: acoustics::par(air, *area_a, *area_b, *length, f) }
            }
            Self::Driver { front, rear, driver, count } => {
                let s = driver.parallel(*count).source(eg, f);
                Stamp::Source { front: *front, rear: *rear, p: s.p, z: s.z }
            }
        }
    }
}

/// An acoustic network under construction: nodes, then the elements joining them.
#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    air: Air,
    nodes: usize,
    elements: Vec<Element>,
}

impl Default for Network {
    fn default() -> Self {
        Self::new(Air::default())
    }
}

impl Network {
    /// Returns an empty network in air `air`, holding only [`GROUND`].
    pub fn new(air: Air) -> Self {
        Self { air, nodes: 1, elements: Vec::new() }
    }

    pub fn air(&self) -> Air {
        self.air
    }

    /// Returns the number of nodes, ground included.
    pub fn node_count(&self) -> usize {
        self.nodes
    }

    pub fn elements(&self) -> &[Element] {
        &self.elements
    }

    /// Adds a node and returns its index.
    pub fn node(&mut self) -> Node {
        self.nodes += 1;
        self.nodes - 1
    }

    /// Adds `element` and returns its index, the one [`Solution::flow`] uses.
    ///
    /// Fails, leaving the network unchanged, if the element refers to an unknown node,
    /// has an invalid parameter, or is a radiator whose name is already taken.
    pub fn add(&mut self, element: Element) -> Result<usize, Error> {
        let (a, b) = element.nodes();
        if let Some(n) = [Some(a), b].into_iter().flatten().find(|&n| n >= self.nodes) {
            return Err(Error::UnknownNode(n));
        }
        element.validate()?;
        if let Element::Radiator { name, .. } = &element {
            if self.elements.iter().any(|e| matches!(e, Element::Radiator { name: m, .. } if m == name)) {
                return Err(Error::InvalidElement(format!("radiator name {name:?} is already used")));
            }
        }
        self.elements.push(element);
        Ok(self.elements.len() - 1)
    }

    /// Solves the network over `freqs` (Hz) with every driver at `eg` volts rms.
    ///
    /// Fails if `freqs` is empty, not finite, not > 0 or not strictly increasing, if `eg`
    /// is not > 0, if a node has no element, if there is no driver, or if the equations
    /// are singular at some frequency.
    pub fn solve(&self, freqs: &[f64], eg: f64) -> Result<Solution, Error> {
        self.check(freqs, eg)?;
        let np = self.nodes - 1;
        let n = np + self.elements.len();
        let (mut m, mut x) = (vec![C64::ZERO; n * n], vec![C64::ZERO; n]);
        let mut pressure = vec![vec![C64::ZERO; freqs.len()]; self.nodes];
        let mut flow = vec![vec![C64::ZERO; freqs.len()]; self.elements.len()];
        for (fi, &f) in freqs.iter().enumerate() {
            self.assemble(f, eg, true, &mut m, &mut x);
            linalg::solve_in_place(&mut m, &mut x, n).map_err(|()| Error::Singular(f))?;
            if !x.iter().all(|v| v.is_finite()) {
                return Err(Error::Singular(f));
            }
            for node in 1..self.nodes {
                pressure[node][fi] = x[node - 1];
            }
            for (j, fl) in flow.iter_mut().enumerate() {
                fl[fi] = x[np + j];
            }
        }
        Ok(Solution { freqs: freqs.to_vec(), eg, air: self.air, elements: self.elements.clone(), pressure, flow })
    }

    /// Returns the network as its radiators see it over `freqs` (Hz): see [`Ports`]. Its
    /// radiation impedances are left out, for the caller to load the radiators with.
    ///
    /// Fails as [`Network::solve`] does; the drive voltage is 1 V.
    pub fn ports(&self, freqs: &[f64]) -> Result<Ports, Error> {
        self.check(freqs, 1.0)?;
        let radiators: Vec<usize> = self
            .elements
            .iter()
            .enumerate()
            .filter(|(_, e)| matches!(e, Element::Radiator { .. }))
            .map(|(j, _)| j)
            .collect();
        let mut drivers: Vec<_> = self
            .elements
            .iter()
            .enumerate()
            .filter_map(|(i, e)| match e {
                Element::Driver { driver, count, .. } => {
                    Some((i, driver.parallel(*count), Vec::with_capacity(freqs.len() * (1 + radiators.len()))))
                }
                _ => None,
            })
            .collect();
        let (np, r) = (self.nodes - 1, radiators.len());
        let (n, k) = (np + self.elements.len(), 1 + r);
        let (mut m, mut x, mut rhs) = (vec![C64::ZERO; n * n], vec![C64::ZERO; n], vec![C64::ZERO; n * k]);
        let (mut a, mut b) = (Vec::with_capacity(freqs.len()), Vec::with_capacity(freqs.len()));
        for &f in freqs {
            self.assemble(f, 1.0, false, &mut m, &mut x);
            // column 0: the drivers at 1 V; column 1 + i: 1 Pa at radiator i
            rhs.fill(C64::ZERO);
            for (row, v) in x.iter().enumerate() {
                rhs[row * k] = *v;
            }
            for (i, &e) in radiators.iter().enumerate() {
                rhs[(np + e) * k + 1 + i] = C64::ONE;
            }
            linalg::solve_many(&mut m, &mut rhs, n, k).map_err(|()| Error::Singular(f))?;
            if !rhs.iter().all(|v| v.is_finite()) {
                return Err(Error::Singular(f));
            }
            // The same right-hand sides give each driver's flow per volt and per pascal.
            for (e, _, row) in &mut drivers {
                let start = (np + *e) * k;
                row.extend_from_slice(&rhs[start..start + k]);
            }
            b.push(radiators.iter().map(|&e| rhs[(np + e) * k]).collect());
            a.push((0..r * r).map(|ij| -rhs[(np + radiators[ij / r]) * k + 1 + ij % r]).collect());
        }
        Ok(Ports { freqs: freqs.to_vec(), radiators, a, b, drivers })
    }

    /// Checks what [`Network::solve`] needs: frequencies, voltage, a driver, no lone node.
    fn check(&self, freqs: &[f64], eg: f64) -> Result<(), Error> {
        if freqs.is_empty()
            || freqs[0] <= 0.0
            || !freqs.iter().all(|f| f.is_finite())
            || freqs.windows(2).any(|w| w[1] <= w[0])
        {
            return Err(Error::InvalidFrequencies);
        }
        if !(eg.is_finite() && eg > 0.0) {
            return Err(Error::InvalidVoltage);
        }
        if !self.elements.iter().any(|e| matches!(e, Element::Driver { .. })) {
            return Err(Error::NoDriver);
        }
        let mut used = vec![false; self.nodes];
        for (a, b) in self.elements.iter().map(Element::nodes) {
            used[a] = true;
            if let Some(b) = b {
                used[b] = true;
            }
        }
        if let Some(n) = (1..self.nodes).find(|&n| !used[n]) {
            return Err(Error::UnconnectedNode(n));
        }
        Ok(())
    }

    /// Writes the equations at `f` (Hz) into `m` (n × n, row-major) and their right-hand side,
    /// the drivers' sources at `eg` volts, into `x`. Unknowns: the pressure of each node but
    /// ground, then each element's flow. If `radiation` is false, each radiator holds its
    /// node at the pressure its row's right-hand side gives (0 in `x`) instead of loading it
    /// with its radiation impedance.
    fn assemble(&self, f: f64, eg: f64, radiation: bool, m: &mut [C64], x: &mut [C64]) {
        let np = self.nodes - 1;
        let n = np + self.elements.len();
        m.fill(C64::ZERO);
        x.fill(C64::ZERO);
        let p = |node: Node| (node != GROUND).then(|| node - 1);
        let mut add = |row: Option<usize>, col: Option<usize>, v: C64| {
            if let (Some(r), Some(c)) = (row, col) {
                m[r * n + c] += v;
            }
        };
        let one = C64::from(1.0);
        for (j, element) in self.elements.iter().enumerate() {
            let u = Some(np + j);
            let stamp = match element {
                Element::Radiator { node, .. } if !radiation => Stamp::Impedance { a: *node, b: GROUND, z: C64::ZERO },
                _ => element.stamp(&self.air, eg, f),
            };
            match stamp {
                Stamp::Impedance { a, b, z } => {
                    add(p(a), u, one);
                    add(p(b), u, -one);
                    add(u, p(a), one);
                    add(u, p(b), -one);
                    add(u, u, -z);
                }
                Stamp::TwoPort { a, b, t } => {
                    add(p(a), p(b), t.c);
                    add(p(a), u, t.d);
                    add(p(b), u, -one);
                    add(u, p(a), one);
                    add(u, p(b), -t.a);
                    add(u, u, -t.b);
                }
                Stamp::Source { front, rear, p: ps, z } => {
                    add(p(front), u, -one);
                    add(p(rear), u, one);
                    add(u, p(front), one);
                    add(u, p(rear), -one);
                    add(u, u, z);
                    x[np + j] = ps;
                }
            }
        }
    }
}

/// A network as its radiators see it, at each frequency of `freqs`: with pressure π_j held
/// at radiator j's node, in place of its radiation load, the radiators' flows (out of the
/// cabinet) are U = eg·b − A·π, the drivers at `eg` volts. Exact, the network being linear:
/// whatever loads the radiators (their own radiation, each other's, a room) then needs only
/// these. See [`crate::coupling`].
#[derive(Clone, Debug, PartialEq)]
pub struct Ports {
    pub freqs: Vec<f64>,
    /// The radiators, as element indices: the order of `a`'s rows and columns and of `b`.
    pub radiators: Vec<usize>,
    /// Per frequency, R × R row-major: radiator i's flow drop (m³/s) per pascal at radiator j.
    pub a: Vec<Vec<C64>>,
    /// Per frequency, each radiator's flow (m³/s) per volt with every radiator at ambient pressure.
    pub b: Vec<Vec<C64>>,
    pub(crate) drivers: Vec<(usize, Driver, Vec<C64>)>,
}

/// The pressures and flows of a solved network, with what is needed to interpret them.
#[derive(Clone, Debug, PartialEq)]
pub struct Solution {
    pub freqs: Vec<f64>,
    /// Drive voltage of every driver (V rms).
    pub eg: f64,
    pub air: Air,
    pub elements: Vec<Element>,
    /// Pressure (Pa rms) at each node over `freqs`. Row [`GROUND`] is all zeros.
    pub pressure: Vec<Vec<C64>>,
    /// Flow (m³/s rms) of each element over `freqs`, in the direction its [`Element`] gives.
    pub flow: Vec<Vec<C64>>,
}

impl Solution {
    /// Returns the total voice-coil current (A rms) of driver element `index`, or `None`
    /// if that element is not a driver.
    pub fn current(&self, index: usize) -> Option<Vec<C64>> {
        let Element::Driver { driver, count, .. } = self.elements.get(index)? else { return None };
        let d = driver.parallel(*count);
        Some(
            self.freqs
                .iter()
                .zip(&self.flow[index])
                .map(|(&f, &u)| d.current(self.eg, d.source(self.eg, f).zeb, u))
                .collect(),
        )
    }

    /// Returns the electrical impedance (Ω) the amplifier sees: the drive voltage over the
    /// total current of every driver element.
    pub fn impedance(&self) -> Vec<C64> {
        let mut total = vec![C64::ZERO; self.freqs.len()];
        for i in self.driver_indices() {
            for (t, c) in total.iter_mut().zip(self.current(i).unwrap_or_default()) {
                *t += c;
            }
        }
        total.into_iter().map(|i| self.eg / i).collect()
    }

    /// Returns the peak cone excursion (m) of driver element `index`, or `None` if that
    /// element is not a driver.
    pub fn excursion(&self, index: usize) -> Option<Vec<f64>> {
        let Element::Driver { driver, count, .. } = self.elements.get(index)? else { return None };
        let sd = driver.sd * f64::from(*count);
        Some(
            self.freqs
                .iter()
                .zip(&self.flow[index])
                .map(|(&f, u)| std::f64::consts::SQRT_2 * u.norm() / (sd * 2.0 * std::f64::consts::PI * f))
                .collect(),
        )
    }

    /// Returns the indices of the driver elements, in order.
    pub fn driver_indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.elements.iter().enumerate().filter(|(_, e)| matches!(e, Element::Driver { .. })).map(|(i, _)| i)
    }

    /// Returns the indices of the radiator elements, in order.
    pub fn radiator_indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.elements.iter().enumerate().filter(|(_, e)| matches!(e, Element::Radiator { .. })).map(|(i, _)| i)
    }
}
