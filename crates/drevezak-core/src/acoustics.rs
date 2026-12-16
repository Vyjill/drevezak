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
        Some(w) => rect_static(w, area / w) / (2.0 * PI * area),
    }
}

/// Returns ∬∬ 1/R over an `x` × `y` rectangle twice, closed: the static part of
/// [`rect_piston`]'s integral. 0 if a side is 0.
fn rect_static(x: f64, y: f64) -> f64 {
    if x <= 0.0 || y <= 0.0 {
        return 0.0;
    }
    let d = x.hypot(y);
    2.0 * x * x * y * ((d + y) / x).ln()
        + 2.0 * x * y * y * ((d + x) / y).ln()
        + 2.0 / 3.0 * (x.powi(3) + y.powi(3) - d.powi(3))
}

/// Returns the mutual radiation impedance of two rectangular pistons in one infinite flange,
/// their sides along the same two axes, at `f` Hz: the mean pressure on piston A per unit
/// flow (m³/s) through piston B, (jωρ/2πS_A·S_B)·∫_A∫_B e^(−jkR)/R. A is `a` (m, along the two
/// axes) centred at the origin, B is `b` centred at `d`. Symmetric in A and B; tends to
/// jωρ·e^(−jkr)/(2πr) at distances r large against both.
///
/// The integrand splits into 1/R, whose integral is closed (inclusion–exclusion over
/// [`rect_static`]: the pair's integral is a signed sum of 16 single rectangles'), and
/// (e^(−jkR) − 1)/R, smooth, integrated by Gauss–Legendre over the offsets between the two
/// pistons, weighted by their overlap.
pub fn rect_pair(air: &Air, a: [f64; 2], b: [f64; 2], d: [f64; 2], f: f64) -> C64 {
    let k = air.wavenumber(f);
    let i = pair_sum(a, b, d, rect_static) + pair_smooth(a, b, d, k);
    C64::new(0.0, f * air.rho / (a[0] * a[1] * b[0] * b[1])) * i
}

/// Returns ∫_A∫_B g over the rectangles A (`a`, centred at the origin) and B (`b`, centred at
/// `d`), from `whole`(x, y), the integral of g over an x × y rectangle twice, g depending on
/// the offset only and even in each axis: a signed sum of 16 values of `whole`.
fn pair_sum<T: Into<C64>>(a: [f64; 2], b: [f64; 2], d: [f64; 2], whole: impl Fn(f64, f64) -> T) -> C64 {
    // along each axis, B's low edge measured from A's low edge, and the four lengths and signs
    let lengths = |i: usize| {
        let lo = d[i] - b[i] / 2.0 + a[i] / 2.0;
        [(lo + b[i], 1.0), (lo, -1.0), (lo + b[i] - a[i], -1.0), (lo - a[i], 1.0)]
    };
    let mut sum = C64::ZERO;
    for (x, sx) in lengths(0) {
        for (y, sy) in lengths(1) {
            sum += whole(x.abs(), y.abs()).into() * (sx * sy);
        }
    }
    sum / 4.0
}

/// Returns ∫_A∫_B (e^(−jkR) − 1)/R over the rectangles of [`pair_sum`], by Gauss–Legendre over
/// the offsets from A to B: along each axis the offset's weight, the length over which A and B
/// overlap so offset, is a trapezoid, taken in its linear pieces (split at 0, where the
/// integrand has a kink), each with more points as k times its length grows.
fn pair_smooth(a: [f64; 2], b: [f64; 2], d: [f64; 2], k: f64) -> C64 {
    let pieces = |i: usize| {
        let (outer, inner) = ((a[i] + b[i]) / 2.0, (a[i] - b[i]).abs() / 2.0);
        let top = a[i].min(b[i]);
        let knots = [(d[i] - outer, 0.0), (d[i] - inner, top), (d[i] + inner, top), (d[i] + outer, 0.0)];
        let mut out: Vec<[(f64, f64); 2]> = Vec::new();
        for pair in knots.windows(2) {
            let [(x0, w0), (x1, w1)] = [pair[0], pair[1]];
            if x1 - x0 <= 0.0 {
                continue;
            }
            if x0 < 0.0 && x1 > 0.0 {
                let w = w0 + (w1 - w0) * (-x0) / (x1 - x0);
                out.extend([[(x0, w0), (0.0, w)], [(0.0, w), (x1, w1)]]);
            } else {
                out.push([(x0, w0), (x1, w1)]);
            }
        }
        // each piece's nodes: (offset, overlap × quadrature weight), in panels of one rule
        let mut nodes = Vec::new();
        for [(x0, w0), (x1, w1)] in out {
            let phase = k * (x1 - x0);
            let kink = x0 == 0.0 || x1 == 0.0;
            let (rule, panels): (&[(f64, f64)], usize) = match phase {
                p if p < 0.3 && !kink => (&GAUSS_2, 1),
                p if p < 1.0 && !kink => (&GAUSS_4, 1),
                p => (&GAUSS_6, (p / 3.0).ceil() as usize),
            };
            let step = 1.0 / panels as f64;
            for panel in 0..panels {
                for &(t, wt) in rule {
                    let u = step * (panel as f64 + (t + 1.0) / 2.0);
                    nodes.push((x0 + (x1 - x0) * u, (w0 + (w1 - w0) * u) * wt * step * (x1 - x0) / 2.0));
                }
            }
        }
        nodes
    };
    let h = |r: f64| {
        let x = k * r;
        if x < 1e-3 { k * C64::new(-x / 2.0, -1.0 + x * x / 6.0) } else { (C64::from_polar(1.0, -x) - 1.0) / r }
    };
    let (us, vs) = (pieces(0), pieces(1));
    let mut sum = C64::ZERO;
    for &(u, wu) in &us {
        for &(v, wv) in &vs {
            sum += h(u.hypot(v)) * (wu * wv);
        }
    }
    sum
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

/// Gauss–Legendre nodes and weights on [−1, 1]: 2, 4, 6 and 12 points.
const GAUSS_2: [(f64, f64); 2] = [(-0.577_350_269_189_625_8, 1.0), (0.577_350_269_189_625_8, 1.0)];
const GAUSS_4: [(f64, f64); 4] = [
    (-0.861_136_311_594_052_6, 0.347_854_845_137_453_8),
    (-0.339_981_043_584_856_3, 0.652_145_154_862_546_1),
    (0.339_981_043_584_856_3, 0.652_145_154_862_546_1),
    (0.861_136_311_594_052_6, 0.347_854_845_137_453_8),
];
const GAUSS_6: [(f64, f64); 6] = [
    (-0.932_469_514_203_152, 0.171_324_492_379_170_4),
    (-0.661_209_386_466_264_5, 0.360_761_573_048_138_6),
    (-0.238_619_186_083_196_9, 0.467_913_934_572_691),
    (0.238_619_186_083_196_9, 0.467_913_934_572_691),
    (0.661_209_386_466_264_5, 0.360_761_573_048_138_6),
    (0.932_469_514_203_152, 0.171_324_492_379_170_4),
];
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The pair integral ∫_A∫_B e^(−jkR)/R, exact: 16 rectangles' integrals, each by `rect_wedge`.
    fn pair_exact(a: [f64; 2], b: [f64; 2], d: [f64; 2], k: f64) -> C64 {
        pair_sum(a, b, d, |x, y| {
            if x == 0.0 || y == 0.0 { C64::ZERO } else { 4.0 * (rect_wedge(x, y, k) + rect_wedge(y, x, k)) }
        })
    }

    /// Pairs as the stack meets them: squares side by side, slots end to end and one above
    /// the other, a slot and a square apart in both axes, a pair far apart.
    const PAIRS: [([f64; 2], [f64; 2], [f64; 2]); 6] = [
        ([0.3, 0.3], [0.3, 0.3], [0.3, 0.0]),
        ([1.14, 0.08], [1.14, 0.08], [1.176, 0.0]),
        ([1.14, 0.08], [1.14, 0.1], [0.0, 0.644]),
        ([1.14, 0.08], [0.2, 0.2], [0.9, 0.5]),
        ([0.384, 0.45], [0.384, 0.45], [0.0, 0.486]),
        ([0.1, 0.1], [0.12, 0.1], [4.0, 3.0]),
    ];

    #[test]
    fn rect_pair_matches_the_exact_integral() {
        let air = Air::default();
        for (a, b, d) in PAIRS {
            assert!(
                (pair_sum(a, b, d, rect_static) - pair_exact(a, b, d, 1e-9)).norm()
                    < 1e-8 * pair_exact(a, b, d, 1e-9).norm()
            );
            for f in [10.0, 50.0, 120.0, 300.0, 1000.0] {
                let exact =
                    C64::new(0.0, f * air.rho / (a[0] * a[1] * b[0] * b[1])) * pair_exact(a, b, d, air.wavenumber(f));
                let z = rect_pair(&air, a, b, d, f);
                assert!((z - exact).norm() < 1e-5 * exact.norm(), "{a:?} {b:?} {d:?} at {f} Hz: {z} against {exact}");
            }
        }
    }

    #[test]
    fn a_rectangle_cut_in_two_keeps_its_impedance() {
        // the whole, per its total flow: its halves' own impedances and their pair's, each a quarter
        let air = Air::default();
        for (w, h) in [(0.3, 0.3), (1.14, 0.08), (0.384, 0.45)] {
            for f in [20.0, 100.0, 400.0] {
                let along = (rect_piston(&air, 2.0 * w, h, f), rect_pair(&air, [w, h], [w, h], [w, 0.0], f));
                let across = (rect_piston(&air, w, 2.0 * h, f), rect_pair(&air, [w, h], [w, h], [0.0, h], f));
                for (whole, pair) in [along, across] {
                    let halves = (rect_piston(&air, w, h, f) + pair) / 2.0;
                    assert!(
                        (halves - whole).norm() < 1e-5 * whole.norm(),
                        "{w} × {h} at {f} Hz: {halves} against {whole}"
                    );
                }
            }
        }
    }

    #[test]
    fn rect_pair_is_symmetric_and_tends_to_two_flanged_monopoles() {
        let air = Air::default();
        let (a, b, d) = ([1.14, 0.08], [0.2, 0.2], [0.9, 0.5]);
        let (ab, ba) = (rect_pair(&air, a, b, d, 80.0), rect_pair(&air, b, a, [-d[0], -d[1]], 80.0));
        assert!((ab - ba).norm() < 1e-9 * ab.norm());
        let (r, f) = (5.0, 100.0);
        let far = C64::new(0.0, 2.0 * PI * f * air.rho / (2.0 * PI * r)) * C64::from_polar(1.0, -air.wavenumber(f) * r);
        let z = rect_pair(&air, [0.05, 0.05], [0.05, 0.05], [3.0, 4.0], f);
        assert!((z - far).norm() < 1e-3 * far.norm(), "{z} against {far}");
    }
}
