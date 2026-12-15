//! Filters a DSP puts before an amplifier channel, as their analog prototypes.
//!
//! At bass frequencies the analog response is what a 48 kHz DSP gives: the bilinear
//! transform's frequency warping is negligible there.

use std::f64::consts::PI;

use crate::Complex64 as C64;

/// The family of a high- or low-pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Maximally flat: −3 dB at the corner, 6 dB per octave per order.
    Butterworth,
    /// A Butterworth of half the order, squared: −6 dB at the corner, so that a high- and a
    /// low-pass at the same corner sum flat. Even orders only.
    LinkwitzRiley,
}

/// A high- or low-pass of family `kind`, order `order` (6 dB per octave each) and corner
/// `frequency` (Hz).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    kind: Kind,
    order: u8,
    frequency: f64,
}

impl Filter {
    /// Returns the filter of `kind`, `order` and corner `frequency` (Hz). Fails unless the
    /// order is 1 to 8 (2, 4, 6 or 8 for a Linkwitz–Riley) and the frequency above 0.
    pub fn new(kind: Kind, order: u8, frequency: f64) -> Result<Self, String> {
        let even = kind == Kind::Butterworth || order % 2 == 0;
        if !(1..=8).contains(&order) || !even {
            return Err(format!("a {kind:?} filter cannot have order {order}"));
        }
        if !(frequency > 0.0 && frequency.is_finite()) {
            return Err(format!("a filter's frequency must be above 0 Hz, not {frequency}"));
        }
        Ok(Self { kind, order, frequency })
    }

    /// Returns the response at `f` (Hz) of the filter as a low-pass.
    pub fn low(&self, f: f64) -> C64 {
        self.prototype(C64::new(0.0, f / self.frequency))
    }

    /// Returns the response at `f` (Hz) of the filter as a high-pass: the low-pass at 1/s.
    pub fn high(&self, f: f64) -> C64 {
        if f <= 0.0 {
            return C64::ZERO;
        }
        self.prototype(C64::new(0.0, f / self.frequency).inv())
    }

    /// Returns the normalised low-pass at complex frequency `s` (1 at the corner).
    fn prototype(&self, s: C64) -> C64 {
        match self.kind {
            Kind::Butterworth => butterworth(self.order, s),
            Kind::LinkwitzRiley => butterworth(self.order / 2, s).powi(2),
        }
    }
}

/// Returns the normalised Butterworth low-pass of order `n` at `s`: 1 / Π (s − pₖ), its poles
/// pₖ evenly spread on the left half of the unit circle.
fn butterworth(n: u8, s: C64) -> C64 {
    let n = f64::from(n);
    let poles = (1..=n as u32).map(|k| C64::from_polar(1.0, PI * (2.0 * f64::from(k) + n - 1.0) / (2.0 * n)));
    poles.map(|p| s - p).product::<C64>().inv()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db(h: C64) -> f64 {
        20.0 * h.norm().log10()
    }

    #[test]
    fn a_butterworth_is_3_db_down_at_its_corner_and_falls_6_db_per_octave_per_order() {
        for order in 1..=8 {
            let f = Filter::new(Kind::Butterworth, order, 50.0).unwrap();
            assert!((db(f.low(50.0)) + 3.0103).abs() < 1e-3);
            assert!((db(f.high(50.0)) + 3.0103).abs() < 1e-3);
            // far from the corner, 20·order dB per decade
            assert!((db(f.low(5000.0)) + 40.0 * f64::from(order)).abs() < 1e-3);
            assert!((db(f.high(0.5)) + 40.0 * f64::from(order)).abs() < 1e-3);
            assert!(db(f.low(0.5)).abs() < 1e-3 && db(f.high(5000.0)).abs() < 1e-3);
        }
    }

    #[test]
    fn linkwitz_riley_high_and_low_pass_sum_to_an_all_pass() {
        // LR4 and LR8 in phase; LR2 and LR6 with one side inverted
        for (order, sign) in [(2, -1.0), (4, 1.0), (6, -1.0), (8, 1.0)] {
            let f = Filter::new(Kind::LinkwitzRiley, order, 80.0).unwrap();
            assert!((db(f.low(80.0)) + 6.0206).abs() < 1e-3);
            for hz in [10.0, 40.0, 80.0, 120.0, 400.0] {
                assert!(((f.low(hz) + sign * f.high(hz)).norm() - 1.0).abs() < 1e-12, "LR{order} at {hz} Hz");
            }
        }
    }

    #[test]
    fn a_second_order_butterworth_is_the_textbook_one() {
        let f = Filter::new(Kind::Butterworth, 2, 100.0).unwrap();
        let s = C64::new(0.0, 0.7);
        let want = 1.0 / (s * s + 2f64.sqrt() * s + 1.0);
        assert!((f.low(70.0) - want).norm() < 1e-12);
    }

    #[test]
    fn bad_filters_are_refused() {
        assert!(Filter::new(Kind::LinkwitzRiley, 3, 80.0).is_err());
        assert!(Filter::new(Kind::Butterworth, 0, 80.0).is_err());
        assert!(Filter::new(Kind::Butterworth, 9, 80.0).is_err());
        assert!(Filter::new(Kind::Butterworth, 2, 0.0).is_err());
        assert!(Filter::new(Kind::Butterworth, 2, f64::NAN).is_err());
    }
}
