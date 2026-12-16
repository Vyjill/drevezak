//! Special functions for the acoustic elements: Bessel functions of orders 0 and 1
//! (re-exported from `libm`), the Struve function H1, and the flanged-piston
//! radiation functions built on them; the Faddeeva function, for a room's sums.

use std::f64::consts::{PI, SQRT_2};
use std::sync::OnceLock;

use num_complex::Complex64 as C64;

pub use libm::{j0, j1, y0, y1};

/// Argument where [`struve_h1`] switches from the power series to the asymptotic expansion.
const STRUVE_SWITCH: f64 = 18.5;

/// Returns the Struve function H1(`x`), for `x` ≥ 0.
///
/// Below `x` = 18.5 it sums the power series, above it uses Y1 plus the asymptotic
/// expansion. Relative error against SciPy: below 2e-13 for `x` < 10, at worst ~3e-9
/// where the two methods meet, below 1e-12 again past `x` = 25.
pub fn struve_h1(x: f64) -> f64 {
    if x < STRUVE_SWITCH {
        let q = 0.25 * x * x;
        let mut term = 2.0 * x * x / (3.0 * PI);
        let mut sum = term;
        let mut k = 0.0;
        while term.abs() > 1e-17 * sum.abs() {
            term *= -q / ((k + 1.5) * (k + 2.5));
            sum += term;
            k += 1.0;
        }
        sum
    } else {
        let r = 4.0 / (x * x);
        let (mut term, mut sum, mut k) = (1.0_f64, 1.0_f64, 1.0_f64);
        loop {
            let next = term * (k - 0.5) * (1.5 - k) * r;
            if next.abs() >= term.abs() || next.abs() < 1e-17 {
                break;
            }
            term = next;
            sum += term;
            k += 1.0;
        }
        y1(x) + 2.0 / PI * sum
    }
}

/// Returns the normalised radiation resistance of a flanged circular piston,
/// 1 − 2 J1(`x`)/`x`, with `x` = 2ka.
///
/// Below `x` = 2 it sums the power series, which avoids the cancellation of the closed form.
pub fn piston_resistance(x: f64) -> f64 {
    if x < 2.0 {
        let q = 0.25 * x * x;
        let mut term = 0.5 * q;
        let mut sum = term;
        let mut k = 1.0;
        while term.abs() > 1e-17 * sum.abs() {
            term *= -q / ((k + 1.0) * (k + 2.0));
            sum += term;
            k += 1.0;
        }
        sum
    } else {
        1.0 - 2.0 * j1(x) / x
    }
}

/// Returns the normalised radiation reactance of a flanged circular piston,
/// 2 H1(`x`)/`x`, with `x` = 2ka. Returns 0 at `x` = 0.
pub fn piston_reactance(x: f64) -> f64 {
    if x == 0.0 { 0.0 } else { 2.0 * struve_h1(x) / x }
}

/// Terms of [`faddeeva`]'s rational approximation.
const FADDEEVA_TERMS: usize = 32;

/// Returns the Faddeeva function w(`z`) = e^(−z²)·erfc(−jz), for Im `z` ≥ 0.
///
/// Weideman's rational approximation (SIAM J. Numer. Anal. 31, 1994) with 32 terms, about
/// 100 floating-point operations: relative error against SciPy below 1e-12 over the room
/// sums' range (|z| up to 6).
pub fn faddeeva(z: C64) -> C64 {
    static COEFFICIENTS: OnceLock<[f64; FADDEEVA_TERMS]> = OnceLock::new();
    let c = COEFFICIENTS.get_or_init(weideman);
    let l = C64::from(weideman_l());
    let iz = C64::I * z;
    let (up, down) = (l + iz, l - iz);
    let ratio = up / down;
    let p = c.iter().rev().fold(C64::ZERO, |p, c| p * ratio + c);
    2.0 * p / (down * down) + 1.0 / (PI.sqrt() * down)
}

/// The scale L = √(N/√2) of Weideman's approximation.
fn weideman_l() -> f64 {
    (FADDEEVA_TERMS as f64 / SQRT_2).sqrt()
}

/// Returns the coefficients of Weideman's approximation: the cosine transform, over 2M = 4N
/// points, of F(t) = e^(−t²)·(L² + t²) at t = L·tan(kπ/2M).
fn weideman() -> [f64; FADDEEVA_TERMS] {
    let m = 2 * FADDEEVA_TERMS;
    let l = weideman_l();
    let f = |k: usize| {
        let t = l * (k as f64 * PI / (2 * m) as f64).tan();
        (-t * t).exp() * (l * l + t * t)
    };
    std::array::from_fn(|i| {
        let n = (i + 1) as f64;
        let sum = f(0) + 2.0 * (1..m).map(|k| f(k) * (PI * k as f64 * n / m as f64).cos()).sum::<f64>();
        sum / (2 * m) as f64
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faddeeva_matches_reference_values() {
        // scipy.special.wofz
        let cases = [
            ((0.0, 0.0), (1.0, 0.0)),
            ((1.77, 0.0), (0.043591199296478596, 0.39979965163520154)),
            ((0.3, 0.07), (0.8518450574246055, 0.2833025221364247)),
            ((1.2, 1.5), (0.23487031248911489, 0.15020468523948666)),
            ((1.77, 3.54), (0.12645090673670392, 0.05959052918048478)),
            ((0.05, 2.0), (0.25529120342435774, 0.0053378910852047035)),
            ((5.0, 0.1), (0.0024069117169427286, 0.11519442455072851)),
            ((0.0, 6.0), (0.09277656780053836, 0.0)),
        ];
        for ((x, y), (re, im)) in cases {
            let (w, want) = (faddeeva(C64::new(x, y)), C64::new(re, im));
            assert!((w - want).norm() < 1e-12 * want.norm(), "w({x} + {y}j) = {w}, not {want}");
        }
    }
}
