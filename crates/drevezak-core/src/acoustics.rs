//! Acoustic elements at one frequency: the air, radiation, chambers, ducts and Par segments.
//!
//! Conventions, the same as the Python prototypes:
//! - SI units; `f` is a frequency in Hz.
//! - Acoustic impedance = p / U, with U the volume velocity (m³/s).
//! - A two-port is an [`Abcd`] matrix mapping (p, U) at its output to (p, U) at its
//!   input. U flows from input to output at both ends.

use std::f64::consts::PI;

use num_complex::Complex64 as C64;

use crate::special::{j0, j1, piston_reactance, piston_resistance, y0, y1};

/// The air the cabinet works in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    /// Density (kg/m³).
    pub rho: f64,
    /// Speed of sound (m/s).
    pub c: f64,
}

impl Default for Air {
    /// Air at about 20 °C, as in the prototypes.
    fn default() -> Self {
        Self { rho: 1.205, c: 343.0 }
    }
}

impl Air {
    /// Returns the wavenumber (rad/m) at frequency `f`.
    pub fn wavenumber(&self, f: f64) -> f64 {
        2.0 * PI * f / self.c
    }

    /// Returns the characteristic impedance ρc/S of a duct of area `area`.
    pub fn characteristic_impedance(&self, area: f64) -> f64 {
        self.rho * self.c / area
    }
}

/// Two-port matrix [[a, b], [c, d]]: (p_in, U_in) = M · (p_out, U_out).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Abcd {
    pub a: C64,
    pub b: C64,
    pub c: C64,
    pub d: C64,
}

impl Abcd {
    /// Returns the determinant; 1 for every reciprocal element.
    pub fn det(&self) -> C64 {
        self.a * self.d - self.b * self.c
    }

    /// Returns the same two-port traversed backwards: its output becomes its input.
    pub fn reversed(&self) -> Self {
        let det = self.det();
        Self { a: self.d / det, b: self.b / det, c: self.c / det, d: self.a / det }
    }
}

/// Returns `n` frequencies from `lo` to `hi` Hz, both included, evenly spaced on a log scale.
pub fn log_frequencies(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    let (a, b) = (lo.log10(), hi.log10());
    let step = if n > 1 { (b - a) / (n - 1) as f64 } else { 0.0 };
    (0..n).map(|i| 10f64.powf(a + i as f64 * step)).collect()
}

/// Returns the radiation impedance of `count` identical openings sharing the total area
/// `area`. Each radiates into half-space as a flanged circular piston of its own area.
pub fn radiation_impedance(air: &Air, area: f64, count: u32, f: f64) -> C64 {
    let one = area / f64::from(count);
    let x = 2.0 * air.wavenumber(f) * (one / PI).sqrt();
    C64::new(piston_resistance(x), piston_reactance(x)) * (air.characteristic_impedance(one) / f64::from(count))
}

/// Returns the impedance of a closed, lossless volume `volume`: the compliance V/(ρc²).
pub fn chamber_impedance(air: &Air, volume: f64, f: f64) -> C64 {
    1.0 / C64::new(0.0, 2.0 * PI * f * volume / (air.rho * air.c * air.c))
}

/// Returns the ABCD matrix of a lossless straight duct of area `area` and length `length`.
pub fn duct(air: &Air, area: f64, length: f64, f: f64) -> Abcd {
    let (s, c) = (air.wavenumber(f) * length).sin_cos();
    let zc = air.characteristic_impedance(area);
    Abcd { a: c.into(), b: C64::new(0.0, zc * s), c: C64::new(0.0, s / zc), d: c.into() }
}

/// Returns the exact ABCD matrix of a segment of length `length` whose area goes
/// linearly from `area_in` to `area_out`.
///
/// That is a 2D wedge of constant depth (a parabolic horn, "Par" in Hornresp), solved
/// with Bessel functions of orders 0 and 1. If the areas match within 0.01 %, it is a
/// plain [`duct`]. If `area_out` < `area_in`, the expanding segment is solved and reversed.
pub fn par(air: &Air, area_in: f64, area_out: f64, length: f64, f: f64) -> Abcd {
    if (area_in - area_out).abs() <= 1e-4 * area_out {
        return duct(air, area_in, length, f);
    }
    if area_out < area_in {
        return par(air, area_out, area_in, length, f).reversed();
    }
    let k = air.wavenumber(f);
    let x_in = length * area_in / (area_out - area_in);
    let wave = |x: f64, area: f64| {
        let (z, g) = (k * x, C64::new(0.0, -area / (air.rho * air.c)));
        (C64::from(j0(z)), C64::from(y0(z)), g * j1(z), g * y1(z))
    };
    let (a1, b1, c1, d1) = wave(x_in, area_in);
    let (a2, b2, c2, d2) = wave(x_in + length, area_out);
    let det = a2 * d2 - b2 * c2;
    Abcd {
        a: (a1 * d2 - b1 * c2) / det,
        b: (b1 * a2 - a1 * b2) / det,
        c: (c1 * d2 - d1 * c2) / det,
        d: (d1 * a2 - c1 * b2) / det,
    }
}
