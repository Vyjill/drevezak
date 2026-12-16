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
/// `area`, each a piston radiating into half-space from an infinite flange. With `side`, each
/// is a rectangle `side` (m) across and its area over `side` along ([`rect_piston`]);
/// without, a circle.
pub fn radiation_impedance(air: &Air, area: f64, count: u32, side: Option<f64>, f: f64) -> C64 {
    let n = f64::from(count);
    let one = area / n;
    match side {
        Some(s) => rect_piston(air, s, one / s, f) / n,
        None => {
            let x = 2.0 * air.wavenumber(f) * (one / PI).sqrt();
            C64::new(piston_resistance(x), piston_reactance(x)) * (air.characteristic_impedance(one) / n)
        }
    }
}

/// Returns the end correction (m) of one flanged opening of area `area`: the length of duct
/// whose air weighs what its radiation mass does at low frequency. With `side`, the opening
/// is a rectangle `side` across ([`rect_piston`]); without, a circle: (8/3π)·√(area/π).
pub fn flange_end(area: f64, side: Option<f64>) -> f64 {
    match side {
        None => 8.0 / (3.0 * PI) * (area / PI).sqrt(),
        Some(w) => {
            let h = area / w;
            let d = w.hypot(h);
            let i = 2.0 * w * w * h * ((d + h) / w).ln()
                + 2.0 * w * h * h * ((d + w) / h).ln()
                + 2.0 / 3.0 * (w.powi(3) + h.powi(3) - d.powi(3));
            i / (2.0 * PI * area)
        }
    }
}

/// Returns the radiation impedance of a `w` × `h` rectangular piston moving as one in an
/// infinite flange, at `f` Hz: (jωρ/2πS²)·∬∬ e^(−jkR)/R over the piston twice, exactly.
///
/// The double integral is one over the rectangle's autocorrelation (w − |x|)(h − |y|), taken
/// in polar coordinates: the radial integrals are closed forms, the angular ones Gauss–Legendre
/// over panels short enough for the phase kR to turn by at most 1 rad each, in a variable
/// that keeps the integrand smooth for slots of any aspect ratio.
pub fn rect_piston(air: &Air, w: f64, h: f64, f: f64) -> C64 {
    let k = air.wavenumber(f);
    let i = 4.0 * (rect_wedge(w, h, k) + rect_wedge(h, w, k));
    C64::new(0.0, f * air.rho / (w * h * w * h)) * i
}

/// Returns ∫ (ab·m₀ − (a·sinθ + b·cosθ)·m₁ + sinθ·cosθ·m₂) dθ over θ from 0 to atan(b/a),
/// mₙ = ∫₀^R rⁿ e^(−jkr) dr up to R = a/cosθ: the part of the w × h autocorrelation integral
/// (a, b) = (w, h) below the diagonal, (h, w) above it. Integrates in v, θ = gd(v), where
/// R = a·cosh v and dθ = cosθ·dv.
fn rect_wedge(a: f64, b: f64, k: f64) -> C64 {
    let top = (b / a).asinh();
    let panels = 1 + (k * (a.hypot(b) - a)).ceil() as usize + top.ceil() as usize;
    let step = top / panels as f64;
    let mut sum = C64::ZERO;
    for p in 0..panels {
        for (x, wt) in GAUSS_12 {
            let v = step * (p as f64 + (x + 1.0) / 2.0);
            let (sech, tanh) = (1.0 / v.cosh(), v.tanh());
            let [m0, m1, m2] = radial_moments(k, a * v.cosh());
            sum += (a * b * m0 - (a * tanh + b * sech) * m1 + sech * tanh * m2) * (wt * sech);
        }
    }
    sum * (step / 2.0)
}

/// Returns ∫₀^r sⁿ e^(−jks) ds for n = 0, 1, 2: by series below kr = 1/2, where the closed
/// forms lose digits, else closed.
fn radial_moments(k: f64, r: f64) -> [C64; 3] {
    let x = k * r;
    if x < 0.5 {
        let mut m = [C64::ZERO; 3];
        let mut term = C64::ONE;
        for i in 0..24 {
            for (n, mn) in m.iter_mut().enumerate() {
                *mn += term / (n + i + 1) as f64;
            }
            term *= C64::new(0.0, -x) / (i + 1) as f64;
        }
        [m[0] * r, m[1] * r * r, m[2] * r * r * r]
    } else {
        let e = C64::from_polar(1.0, -x);
        let (jk, jx) = (C64::new(0.0, k), C64::new(0.0, x));
        [(1.0 - e) / jk, (1.0 - e * (1.0 + jx)) / (jk * jk), (2.0 - e * (2.0 + 2.0 * jx + jx * jx)) / (jk * jk * jk)]
    }
}

/// Gauss–Legendre nodes and weights on [−1, 1], 12 points.
const GAUSS_12: [(f64, f64); 12] = [
    (-0.981_560_634_246_719_3, 0.047_175_336_386_511_83),
    (-0.904_117_256_370_474_9, 0.106_939_325_995_318_43),
    (-0.769_902_674_194_304_7, 0.160_078_328_543_346_23),
    (-0.587_317_954_286_617_4, 0.203_167_426_723_065_92),
    (-0.367_831_498_998_180_2, 0.233_492_536_538_354_8),
    (-0.125_233_408_511_468_9, 0.249_147_045_813_402_8),
    (0.125_233_408_511_468_9, 0.249_147_045_813_402_8),
    (0.367_831_498_998_180_2, 0.233_492_536_538_354_8),
    (0.587_317_954_286_617_4, 0.203_167_426_723_065_92),
    (0.769_902_674_194_304_7, 0.160_078_328_543_346_23),
    (0.904_117_256_370_474_9, 0.106_939_325_995_318_43),
    (0.981_560_634_246_719_3, 0.047_175_336_386_511_83),
];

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
