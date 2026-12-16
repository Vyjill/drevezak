//! The sound field of point sources in open air, over a rigid ground or none.
//!
//! For the stack view: every opening of every cabinet is a monopole whose strength is the
//! opening's volume velocity U (m³/s rms, out of the cabinet), as the network solves it.
//! - Free field: p = jωρ·U·e^(−jkr) / (4πr).
//! - Rigid ground (the plane y = 0): each source adds its mirror image under the ground.
//!   A source on the ground then gives, at 1 m, the half-space pressure the charts show.
//!
//! Not modelled: the cabinets neither shadow nor scatter, and an opening has no
//! directivity of its own. Fine while the cabinets are small against the wavelength.

use std::f64::consts::{FRAC_2_PI, FRAC_PI_2, PI};

use num_complex::Complex64 as C64;

use crate::acoustics::Air;

/// A monopole at `at` (m) of volume velocity `u` (m³/s rms).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Source {
    pub at: [f64; 3],
    pub u: C64,
}

/// What lies under the sources: the plane y = 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ground {
    /// A rigid ground: each source gets its mirror image, reflected without loss.
    #[default]
    Rigid,
    /// Free field: nothing reflects.
    None,
}

/// Distances below this count as this (m): the field at a source itself is infinite.
pub const NEAR: f64 = 0.05;

/// Returns the pressure (Pa rms) of `sources` at point `at`, at frequency `f`, over `ground`.
pub fn pressure(air: &Air, f: f64, sources: &[Source], ground: Ground, at: [f64; 3]) -> C64 {
    let k = air.wavenumber(f);
    let mut sum = C64::ZERO;
    for s in sources {
        sum += s.u * green(k, distance(s.at, at));
        if ground == Ground::Rigid {
            sum += s.u * green(k, distance([s.at[0], -s.at[1], s.at[2]], at));
        }
    }
    strength(air, f) * sum
}

/// Returns the time (s) sound takes from the nearest of `sources` to point `at`; 0 with none.
/// Measurements remove it from phase and group delay, which it would otherwise swamp.
pub fn flight(air: &Air, sources: &[Source], at: [f64; 3]) -> f64 {
    sources.iter().map(|s| distance(s.at, at)).reduce(f64::min).unwrap_or(0.0) / air.c
}

/// Returns the pressures (Pa rms) of `sources` at frequency `f` over `ground`, on the
/// horizontal plane at height `y`: one row per z of `zs`, one column per x of `xs`.
pub fn plane(air: &Air, f: f64, sources: &[Source], ground: Ground, y: f64, xs: &[f64], zs: &[f64]) -> Vec<C64> {
    let k = air.wavenumber(f);
    // each source's height above or below the plane, which the whole plane shares: direct,
    // then the images
    let mut terms: Vec<(&Source, f64)> = sources.iter().map(|s| (s, (y - s.at[1]).powi(2))).collect();
    if ground == Ground::Rigid {
        terms.extend(sources.iter().map(|s| (s, (y + s.at[1]).powi(2))));
    }
    let nx = xs.len();
    let (mut re, mut im) = (vec![0.0; nx * zs.len()], vec![0.0; nx * zs.len()]);
    for (s, dy2) in terms {
        let dx2: Vec<f64> = xs.iter().map(|x| (x - s.at[0]).powi(2)).collect();
        for (j, z) in zs.iter().enumerate() {
            let base = dy2 + (z - s.at[2]).powi(2);
            let (re, im) = (&mut re[j * nx..(j + 1) * nx], &mut im[j * nx..(j + 1) * nx]);
            for i in 0..nx {
                // u · e^(−jkr) / r
                let r = (dx2[i] + base).sqrt().max(NEAR);
                let (sin, cos) = sin_cos(k * r);
                re[i] += (s.u.re * cos + s.u.im * sin) / r;
                im[i] += (s.u.im * cos - s.u.re * sin) / r;
            }
        }
    }
    let a = strength(air, f);
    re.into_iter().zip(im).map(|(re, im)| a * C64::new(re, im)).collect()
}

/// Returns jωρ / (4π): the free-field pressure at 1 m per unit volume velocity, phase aside.
fn strength(air: &Air, f: f64) -> C64 {
    C64::new(0.0, 2.0 * PI * f * air.rho / (4.0 * PI))
}

/// Returns (sin `t`, cos `t`) within about 1e-11 for |`t`| up to 1e4: a Taylor series on
/// the quarter period around 0, then the quadrant. On WASM it is 4 to 5 times as fast as
/// libm's two calls, which dominate a map's cost.
fn sin_cos(t: f64) -> (f64, f64) {
    let q = (t * FRAC_2_PI).round();
    let x = t - q * FRAC_PI_2;
    let x2 = x * x;
    let s = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0 + x2 * (-1.0 / 5040.0 + x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0)))));
    let c = 1.0
        + x2 * (-0.5
            + x2 * (1.0 / 24.0
                + x2 * (-1.0 / 720.0 + x2 * (1.0 / 40_320.0 + x2 * (-1.0 / 3_628_800.0 + x2 / 479_001_600.0)))));
    match (q as i64).rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// Returns e^(−jkr) / r, with r floored at [`NEAR`].
fn green(k: f64, r: f64) -> C64 {
    let r = r.max(NEAR);
    C64::from_polar(1.0 / r, -k * r)
}

pub(crate) fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::charts::{db, pressure_1m};

    const AIR: Air = Air { rho: 1.205, c: 343.0 };

    #[test]
    fn a_source_on_rigid_ground_gives_the_charts_pressure_at_1_m() {
        // the charts leave out the 1 m of travel: e^(−jk)
        let u = C64::new(1e-3, 2e-4);
        let s = [Source { at: [0.0, 0.0, 0.0], u }];
        for f in [20.0, 63.0, 400.0] {
            let p = pressure(&AIR, f, &s, Ground::Rigid, [0.0, 0.0, 1.0]);
            let want = pressure_1m(&AIR, u, f) * C64::from_polar(1.0, -AIR.wavenumber(f));
            assert!((p - want).norm() < 1e-12 * p.norm());
        }
    }

    #[test]
    fn flight_is_from_the_nearest_source() {
        let s = |x: f64| Source { at: [x, 0.0, 0.0], u: C64::ONE };
        assert_eq!(flight(&AIR, &[s(0.0), s(-343.0)], [343.0, 0.0, 0.0]), 1.0);
        assert_eq!(flight(&AIR, &[], [1.0, 0.0, 0.0]), 0.0);
    }

    #[test]
    fn free_field_is_6_db_below_half_space() {
        let s = [Source { at: [0.0, 0.0, 0.0], u: C64::new(1e-3, 0.0) }];
        let half = db(pressure(&AIR, 50.0, &s, Ground::Rigid, [0.0, 0.0, 1.0]));
        let free = db(pressure(&AIR, 50.0, &s, Ground::None, [0.0, 0.0, 1.0]));
        assert!((half - free - 20.0 * 2f64.log10()).abs() < 1e-9);
    }

    #[test]
    fn coincident_sources_add_6_db() {
        let one = [Source { at: [0.0, 0.5, 0.0], u: C64::new(1e-3, 0.0) }];
        let two = [one[0], one[0]];
        let at = [3.0, 1.2, 10.0];
        let gain =
            db(pressure(&AIR, 80.0, &two, Ground::Rigid, at)) - db(pressure(&AIR, 80.0, &one, Ground::Rigid, at));
        assert!((gain - 20.0 * 2f64.log10()).abs() < 1e-9);
    }

    #[test]
    fn a_cardioid_pair_cancels_behind() {
        // two sources λ/4 apart along z, the front one delayed by the travel between them:
        // they add in front and cancel behind
        let f = 60.0;
        let d = AIR.c / f / 4.0;
        let k = AIR.wavenumber(f);
        let u = C64::new(1e-3, 0.0);
        let s = [Source { at: [0.0, 0.0, 0.0], u: u * C64::from_polar(1.0, -k * d) }, Source { at: [0.0, 0.0, -d], u }];
        let front = pressure(&AIR, f, &s, Ground::None, [0.0, 0.0, 300.0]).norm();
        let back = pressure(&AIR, f, &s, Ground::None, [0.0, 0.0, -300.0]).norm();
        assert!(back < 1e-2 * front, "front {front}, back {back}");
    }

    #[test]
    fn sin_cos_matches_libm() {
        for i in -20_000..20_000 {
            let t = f64::from(i) * 0.5123;
            let (s, c) = sin_cos(t);
            assert!((s - t.sin()).abs() < 1e-10 && (c - t.cos()).abs() < 1e-10, "{t}");
        }
    }

    #[test]
    fn the_plane_matches_pointwise_pressure() {
        let s = [
            Source { at: [0.2, 0.4, -0.3], u: C64::new(1e-3, 5e-4) },
            Source { at: [-0.6, 0.1, 0.0], u: C64::new(-2e-4, 1e-3) },
        ];
        let (xs, zs) = ([-2.0, 0.0, 3.5], [1.0, 8.0]);
        for ground in [Ground::Rigid, Ground::None] {
            let p = plane(&AIR, 90.0, &s, ground, 1.7, &xs, &zs);
            for (j, &z) in zs.iter().enumerate() {
                for (i, &x) in xs.iter().enumerate() {
                    let want = pressure(&AIR, 90.0, &s, ground, [x, 1.7, z]);
                    assert!((p[j * xs.len() + i] - want).norm() < 1e-9 * want.norm());
                }
            }
        }
    }
}
