//! Special functions for the acoustic elements: Bessel functions of orders 0 and 1
//! (re-exported from `libm`), the Struve function H1, and the flanged-piston
//! radiation functions built on them.

use std::f64::consts::PI;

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
