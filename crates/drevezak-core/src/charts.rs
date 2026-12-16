//! Display-ready curves from a [`Solution`]: the set the prototypes plot.
//!
//! Units: dB (SPL re 20 µPa at 1 m, half-space), degrees, ms, Ω, mm peak, m/s rms.
//! Outlets add as if they were at the same point: path differences are ignored.

use std::f64::consts::PI;

use num_complex::Complex64 as C64;

use crate::acoustics::{self, Air};
use crate::network::{Element, Solution};

/// Curves of one radiator.
#[derive(Clone, Debug, PartialEq)]
pub struct OutletCurves {
    pub name: String,
    /// SPL at 1 m (dB).
    pub spl: Vec<f64>,
    /// Radiated power, as the SPL it would give at 1 m in half-space (dB).
    pub power: Vec<f64>,
    /// Air velocity through the opening (m/s rms).
    pub air_velocity: Vec<f64>,
}

/// Every curve of a solved network.
#[derive(Clone, Debug, PartialEq)]
pub struct Charts {
    /// SPL at 1 m of all outlets together (dB).
    pub spl: Vec<f64>,
    /// Total radiated power, as the SPL it would give at 1 m in half-space (dB).
    pub power: Vec<f64>,
    /// Phase of the combined pressure (°).
    pub phase: Vec<f64>,
    /// Group delay of the combined pressure (ms).
    pub group_delay: Vec<f64>,
    /// Electrical impedance the amplifier sees (Ω).
    pub impedance: Vec<C64>,
    /// One entry per radiator, in element order.
    pub outlets: Vec<OutletCurves>,
    /// Peak cone excursion of each driver element, in element order (mm).
    pub excursion: Vec<Vec<f64>>,
    /// SPL when the first driver reaches its Xmax (dB).
    pub xmax_limit: Vec<f64>,
    /// SPL when the first driver reaches its rated power, taken as √(P·Re) volts (dB).
    pub thermal_limit: Vec<f64>,
}

impl Charts {
    /// Builds every curve from solution `s`.
    pub fn new(s: &Solution) -> Self {
        let nf = s.freqs.len();
        let mut p_total = vec![C64::ZERO; nf];
        let mut w_total = vec![0.0; nf];
        let mut outlets = Vec::new();
        for i in s.radiator_indices() {
            let Element::Radiator { area, count, side, name, .. } = &s.elements[i] else { unreachable!() };
            let u = &s.flow[i];
            let mut spl = Vec::with_capacity(nf);
            let mut power = Vec::with_capacity(nf);
            for (fi, (&f, &u)) in s.freqs.iter().zip(u).enumerate() {
                let p = pressure_1m(&s.air, u, f);
                let w = acoustics::radiation_impedance(&s.air, *area, *count, *side, f).re * u.norm_sqr();
                p_total[fi] += p;
                w_total[fi] += w;
                spl.push(db(p));
                power.push(power_db(&s.air, w));
            }
            let air_velocity = u.iter().map(|u| u.norm() / area).collect();
            outlets.push(OutletCurves { name: name.clone(), spl, power, air_velocity });
        }

        let spl: Vec<f64> = p_total.iter().map(|&p| db(p)).collect();
        let angle: Vec<f64> = p_total.iter().map(|p| p.arg()).collect();
        let omega: Vec<f64> = s.freqs.iter().map(|f| 2.0 * PI * f).collect();
        let excursion: Vec<Vec<f64>> = s.driver_indices().map(|i| s.excursion(i).unwrap_or_default()).collect();

        let drivers: Vec<_> = s
            .driver_indices()
            .map(|i| match &s.elements[i] {
                Element::Driver { driver, .. } => *driver,
                _ => unreachable!(),
            })
            .collect();
        let xmax_ratio =
            (0..nf).map(|fi| drivers.iter().zip(&excursion).map(|(d, x)| d.xmax / x[fi]).fold(f64::INFINITY, f64::min));
        let v_rated = drivers.iter().map(|d| (d.p_rated * d.re).sqrt()).fold(f64::INFINITY, f64::min);

        Self {
            power: w_total.iter().map(|&w| power_db(&s.air, w)).collect(),
            phase: angle.iter().map(|a| a.to_degrees()).collect(),
            group_delay: gradient(&unwrap(&angle), &omega).into_iter().map(|g| -g * 1e3).collect(),
            impedance: s.impedance(),
            outlets,
            xmax_limit: spl.iter().zip(xmax_ratio).map(|(l, r)| l + 20.0 * r.log10()).collect(),
            thermal_limit: spl.iter().map(|l| l + 20.0 * (v_rated / s.eg).log10()).collect(),
            excursion: excursion.into_iter().map(|x| x.into_iter().map(|v| v * 1e3).collect()).collect(),
            spl,
        }
    }
}

/// Returns the pressure at 1 m in half-space from a small source of volume velocity `u`.
pub fn pressure_1m(air: &Air, u: C64, f: f64) -> C64 {
    C64::new(0.0, 2.0 * PI * f * air.rho) * u / (2.0 * PI)
}

/// Returns the SPL (dB re 20 µPa) of pressure `p`; −∞ for 0.
pub fn db(p: C64) -> f64 {
    20.0 * (p.norm() / 2e-5).log10()
}

/// Returns acoustic power `w` (W) as the SPL it would give at 1 m in half-space,
/// flooring `w` at 1e-30 W.
pub fn power_db(air: &Air, w: f64) -> f64 {
    10.0 * (w.max(1e-30) * air.rho * air.c / (2.0 * PI) / 4e-10).log10()
}

/// Returns phase `p` (rad) with its 2π jumps removed, as `numpy.unwrap` does.
pub fn unwrap(p: &[f64]) -> Vec<f64> {
    let mut out = p.to_vec();
    let mut correction = 0.0;
    for i in 1..p.len() {
        let d = p[i] - p[i - 1];
        let mut dm = (d + PI).rem_euclid(2.0 * PI) - PI;
        if dm == -PI && d > 0.0 {
            dm = PI;
        }
        if d.abs() >= PI {
            correction += dm - d;
        }
        out[i] += correction;
    }
    out
}

/// Returns dy/dx on the grid `x`, as `numpy.gradient` does: second-order central differences
/// inside, first-order one-sided at both ends. All NaN for fewer than two points.
pub fn gradient(y: &[f64], x: &[f64]) -> Vec<f64> {
    let n = y.len();
    if n < 2 {
        return vec![f64::NAN; n];
    }
    let mut g = vec![0.0; n];
    g[0] = (y[1] - y[0]) / (x[1] - x[0]);
    g[n - 1] = (y[n - 1] - y[n - 2]) / (x[n - 1] - x[n - 2]);
    for i in 1..n - 1 {
        let (h1, h2) = (x[i] - x[i - 1], x[i + 1] - x[i]);
        g[i] = -h2 / (h1 * (h1 + h2)) * y[i - 1] + (h2 - h1) / (h1 * h2) * y[i] + h1 / (h2 * (h1 + h2)) * y[i + 1];
    }
    g
}
