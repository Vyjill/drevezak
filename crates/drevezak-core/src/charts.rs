//! Display-ready curves from a [`Solution`]: the set the prototypes plot.
//!
//! Units: dB (SPL re 20 µPa at 1 m, half-space), degrees, ms, Ω, mm peak, m/s rms.
//! Isolated networks sum co-located outlets. [`packed`] uses their actual positions.

use std::f64::consts::{LN_2, PI};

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

/// Combines identical loaded cabinets on rigid ground. Each source in a cabinet maps to
/// (radiator index, opening area) in `openings`. Normalize the 10 m ground mic to 1 m.
pub fn packed(
    net: &crate::Network,
    freqs: &[f64],
    voltage: f64,
    openings: &[(usize, f64)],
    sources: &[Vec<crate::field::Source>],
    responses: &[crate::coupling::Response],
) -> Result<Charts, String> {
    use crate::field::{self, Ground};
    let Some(first) = responses.first() else { return Err("No cabinets".into()) };
    if openings.is_empty() {
        return Err("No radiators".into());
    }
    let air = net.air();
    let n = freqs.len();
    let mut outlets: Vec<_> = net
        .elements()
        .iter()
        .filter_map(|e| match e {
            Element::Radiator { name, .. } => {
                Some(OutletCurves { name: name.clone(), spl: Vec::new(), power: Vec::new(), air_velocity: vec![0.; n] })
            }
            _ => None,
        })
        .collect();
    let drivers: Vec<_> = net
        .elements()
        .iter()
        .filter_map(|e| match e {
            Element::Driver { driver, .. } => Some(driver),
            _ => None,
        })
        .collect();
    let rated = drivers.iter().map(|d| (d.p_rated * d.re).sqrt()).fold(f64::INFINITY, f64::min);
    let mut excursion = vec![vec![0_f64; n]; drivers.len()];
    let (mut spl, mut power, mut angle, mut xmax_limit) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let omega: Vec<_> = freqs.iter().map(|f| 2. * PI * f).collect();
    let at = [0., 0., 10.];
    let flight = field::flight(&air, &sources[0], at);
    for (i, (&f, src)) in freqs.iter().zip(sources).enumerate() {
        let mut pressures = vec![C64::ZERO; outlets.len()];
        for (s, &(j, area)) in src.iter().zip(openings.iter().cycle()) {
            pressures[j] += 10. * field::pressure(&air, f, std::slice::from_ref(s), Ground::Rigid, at);
            let v = &mut outlets[j].air_velocity[i];
            *v = v.max(s.u.norm() / area);
        }
        let mut watts = 0.;
        let mut total = C64::ZERO;
        for (j, (o, p)) in outlets.iter_mut().zip(pressures).enumerate() {
            let w: f64 = responses.iter().map(|c| c.power[j][i]).sum();
            watts += w;
            total += p;
            o.power.push(power_db(&air, w));
            o.spl.push(db(p));
        }
        power.push(power_db(&air, watts));
        spl.push(db(total));
        angle.push((total * C64::from_polar(1., omega[i] * flight)).arg());
        for c in responses {
            for (x, y) in excursion.iter_mut().zip(&c.excursion) {
                x[i] = x[i].max(y[i]);
            }
        }
        let limit = drivers.iter().zip(&excursion).map(|(d, x)| 1e3 * d.xmax / x[i]).fold(f64::INFINITY, f64::min);
        xmax_limit.push(db(total) + 20. * limit.log10());
    }
    Ok(Charts {
        thermal_limit: spl.iter().map(|l| l + 20. * (rated / voltage).log10()).collect(),
        phase: angle.iter().map(|a| a.to_degrees()).collect(),
        group_delay: gradient(&unwrap(&angle), &omega).into_iter().map(|g| -g * 1e3).collect(),
        impedance: first.impedance.clone(),
        spl,
        power,
        outlets,
        excursion,
        xmax_limit,
    })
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

/// Subdivides room sweep intervals towards 0.125 Hz, bounded to 16 subdivisions
/// for wide sweeps. Returns the exact indices of the original display frequencies.
pub fn room_grid(display: &[f64]) -> (Vec<f64>, Vec<usize>) {
    let mut dense = Vec::new();
    let mut indices = Vec::new();
    for (i, &f) in display.iter().enumerate() {
        indices.push(dense.len());
        dense.push(f);
        if let Some(&next) = display.get(i + 1) {
            let steps = ((next - f) * 8.).ceil().clamp(1., 16.) as usize;
            dense.extend((1..steps).map(|j| f + (next - f) * j as f64 / steps as f64));
        }
    }
    (dense, indices)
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

/// How [`smooth`] and [`smooth_phase`] average a curve over frequency, as REW's smoothing options
/// do: under a Gaussian window in log frequency, its area that of a rectangle [`Self::width`]
/// wide, truncated at ±4σ (where points entering it weigh 0.03 %: no visible steps on steep
/// slopes), cut short near the ends of the curve, where the mean is over what is left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Smoothing {
    /// A fixed width, in octaves: 1/3 for third-octave smoothing.
    Octaves(f64),
    /// 1/3 octave below 100 Hz, 1/6 above 1 kHz, between them in proportion to log f; a cubic
    /// mean of the pressure, which weights the peaks, as the ear hears them.
    Psychoacoustic,
    /// The ear's equivalent rectangular bandwidth, 107.77·f + 24.673 Hz (f in kHz), centred on f
    /// in log frequency: about 0.9 octave at 50 Hz, 1/3 at 200 Hz, 1/5 at 1 kHz.
    Erb,
}

impl Smoothing {
    /// Returns its width (octaves) at `f` (Hz).
    pub fn width(self, f: f64) -> f64 {
        match self {
            Self::Octaves(w) => w,
            Self::Psychoacoustic => {
                let t = (f / 100.0).log10().clamp(0.0, 1.0);
                (1.0 - t) / 3.0 + t / 6.0
            }
            Self::Erb => {
                let b = 107.77 * f / 1000.0 + 24.673;
                2.0 * (b / (2.0 * f)).asinh() / LN_2
            }
        }
    }

    /// Returns the power of the pressure it averages: 3 for the cubic mean, 2 (energy) otherwise.
    fn exponent(self) -> f64 {
        if self == Self::Psychoacoustic { 3.0 } else { 2.0 }
    }
}

/// Returns `mean(i, window)` at each of `freqs` (Hz, increasing): `window` lists the points
/// under `smoothing`'s window at point `i`, as (index, offset from `i` in octaves, weight); the
/// point alone, at weight 1, where the width is not positive.
fn windowed(freqs: &[f64], smoothing: Smoothing, mean: impl Fn(usize, &[(usize, f64, f64)]) -> f64) -> Vec<f64> {
    let n = freqs.len();
    let x: Vec<f64> = freqs.iter().map(|f| f.log2()).collect();
    // each point's share of the axis: half the gaps on either side
    let dx: Vec<f64> = (0..n).map(|i| (x[(i + 1).min(n - 1)] - x[i.saturating_sub(1)]) / 2.0).collect();
    let mut window = Vec::new();
    (0..n)
        .map(|i| {
            window.clear();
            let sigma = smoothing.width(freqs[i]) / (2.0 * PI).sqrt();
            if n < 2 || sigma.is_nan() || sigma <= 0.0 {
                window.push((i, 0.0, 1.0));
            } else {
                let from = x.partition_point(|&v| v < x[i] - 4.0 * sigma);
                for j in from..n {
                    let d = (x[j] - x[i]) / sigma;
                    if d > 4.0 {
                        break;
                    }
                    window.push((j, x[j] - x[i], (-0.5 * d * d).exp() * dx[j]));
                }
            }
            mean(i, &window)
        })
        .collect()
}

/// Returns curve `db` (dB, of a pressure or of a power, over `freqs`: Hz, increasing) smoothed
/// by `smoothing`: at each frequency, the mean of the pressure squared (cubed for
/// [`Smoothing::Psychoacoustic`]) under its window. NaN values are left out; a point with
/// nothing left to average is NaN. The power, not the complex pressure: what differs in phase
/// would cancel, and a reflection would lower the level.
pub fn smooth(freqs: &[f64], db: &[f64], smoothing: Smoothing) -> Vec<f64> {
    let n = freqs.len().min(db.len());
    let q = smoothing.exponent();
    windowed(&freqs[..n], smoothing, |_, window| {
        let (mut sum, mut weight) = (0.0, 0.0);
        for &(j, _, g) in window.iter().filter(|(j, ..)| !db[*j].is_nan()) {
            sum += g * 10f64.powf(q * db[j] / 20.0);
            weight += g;
        }
        if weight > 0.0 { 20.0 / q * (sum / weight).log10() } else { f64::NAN }
    })
}

/// Returns phase `phase` (°, over `freqs`: Hz, increasing) smoothed by `smoothing`, and its
/// group delay (ms). The phase is unwrapped first, as the group delay's slope takes it, then
/// fitted with a straight line in log frequency under the window, read at its centre: the
/// mean inside the range, a trend kept to the ends. So it turns as many times as the curve
/// smoothed, ±π per deep null at most, and late sound keeps the turns it adds: unlike the
/// complex pressure's mean, which would leave the early sound only. NaN values are left out.
pub fn smooth_phase(freqs: &[f64], phase: &[f64], smoothing: Smoothing) -> (Vec<f64>, Vec<f64>) {
    fit_phase(freqs, phase, smoothing, false)
}

/// Fits phase in degrees. If `continuous`, preserve turns resolved on a denser grid.
pub fn fit_phase(freqs: &[f64], phase: &[f64], smoothing: Smoothing, continuous: bool) -> (Vec<f64>, Vec<f64>) {
    let n = freqs.len().min(phase.len());
    let finite: Vec<usize> = (0..n).filter(|&j| phase[j].is_finite()).collect();
    let mut unwrapped = vec![f64::NAN; n];
    let radians = finite.iter().map(|&j| phase[j].to_radians()).collect::<Vec<_>>();
    let turned = if continuous { radians } else { unwrap(&radians) };
    for (&j, a) in finite.iter().zip(turned) {
        unwrapped[j] = a;
    }
    let angle = windowed(&freqs[..n], smoothing, |_, window| {
        // weighted least squares of y = a + b·t, t the offset: a at the centre
        let mut s = [0.0; 5];
        for &(j, t, g) in window.iter().filter(|(j, ..)| !unwrapped[*j].is_nan()) {
            let y = unwrapped[j];
            for (k, v) in [g, g * t, g * t * t, g * y, g * t * y].into_iter().enumerate() {
                s[k] += v;
            }
        }
        let det = s[0] * s[2] - s[1] * s[1];
        if s[0] <= 0.0 {
            f64::NAN
        } else if det > 1e-9 * s[0] * s[2] {
            (s[2] * s[3] - s[1] * s[4]) / det
        } else {
            s[3] / s[0]
        }
    });
    let omega: Vec<f64> = freqs[..n].iter().map(|f| 2.0 * PI * f).collect();
    let delay = gradient(&angle, &omega).into_iter().map(|g| -g * 1e3).collect();
    let wrapped = angle.iter().map(|a| (a + PI).rem_euclid(2.0 * PI) - PI).map(f64::to_degrees).collect();
    (wrapped, delay)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Smoothing; 4] =
        [Smoothing::Octaves(1.0 / 48.0), Smoothing::Octaves(1.0 / 3.0), Smoothing::Psychoacoustic, Smoothing::Erb];

    #[test]
    fn a_flat_curve_stays_flat_to_its_ends() {
        let f = acoustics::log_frequencies(10.0, 500.0, 400);
        for s in ALL {
            assert!(smooth(&f, &vec![93.0; f.len()], s).iter().all(|v| (v - 93.0).abs() < 1e-9), "{s:?}");
        }
    }

    /// A single point of power p spreads as the window: at its own frequency, p·dx/width.
    #[test]
    fn a_spike_spreads_over_the_width() {
        let f = acoustics::log_frequencies(10.0, 1000.0, 1201);
        let dx = (f[1] / f[0]).log2();
        let mut db = vec![f64::NEG_INFINITY; f.len()];
        db[600] = 0.0;
        for w in [1.0, 1.0 / 3.0, 1.0 / 12.0] {
            let out = smooth(&f, &db, Smoothing::Octaves(w));
            assert!((out[600] - 10.0 * (dx / w).log10()).abs() < 0.001, "1/{} octave: {}", 1.0 / w, out[600]);
            // about half a width away: the Gaussian of the same area, exp(−π/4) of the peak there
            let k = (w / 2.0 / dx).round() as usize;
            let d = k as f64 * dx / (w / (2.0 * PI).sqrt());
            assert!(
                (out[600 + k] - out[600] + 10.0 * 0.5 * d * d * std::f64::consts::LOG10_E).abs() < 1e-6,
                "{}",
                out[600 + k]
            );
        }
    }

    #[test]
    fn the_widths_follow_rew() {
        let psy = |f: f64| Smoothing::Psychoacoustic.width(f);
        assert_eq!([psy(50.0), psy(2000.0)], [1.0 / 3.0, 1.0 / 6.0]);
        assert!((psy(10f64.powf(2.5)) - 0.25).abs() < 1e-12);
        let erb = |f: f64| Smoothing::Erb.width(f);
        assert!(
            (erb(50.0) - 0.86).abs() < 0.01
                && (erb(200.0) - 1.0 / 3.0).abs() < 0.01
                && (erb(1000.0) - 0.19).abs() < 0.01
        );
    }

    /// Two levels side by side: the cubic mean lies above the energy mean, which lies above
    /// the mean of the dB.
    #[test]
    fn the_cubic_mean_weights_the_peaks() {
        let f = acoustics::log_frequencies(100.0, 400.0, 200);
        let db: Vec<f64> = (0..f.len()).map(|i| if i % 2 == 0 { 90.0 } else { 70.0 }).collect();
        let mid = f.len() / 2;
        let energy = smooth(&f, &db, Smoothing::Octaves(1.0 / 3.0))[mid];
        let cubic = smooth(&f, &db, Smoothing::Psychoacoustic)[mid];
        assert!((energy - 10.0 * ((1e9 + 1e7) / 2.0f64).log10()).abs() < 0.01, "{energy}");
        assert!(cubic > energy + 0.5 && energy > 80.0 + 5.0, "{cubic} {energy}");
    }

    #[test]
    fn missing_values_are_left_out() {
        let f = acoustics::log_frequencies(20.0, 200.0, 100);
        let mut db = vec![80.0; f.len()];
        db[50] = f64::NAN;
        let out = smooth(&f, &db, Smoothing::Octaves(1.0 / 6.0));
        assert!(out.iter().all(|v| (v - 80.0).abs() < 1e-9));
        assert!(smooth(&f, &vec![f64::NAN; f.len()], Smoothing::Erb).iter().all(|v| v.is_nan()));
        let mut phase = vec![30.0; f.len()];
        phase[20] = f64::NAN;
        let (ph, gd) = smooth_phase(&f, &phase, Smoothing::Octaves(1.0 / 6.0));
        assert!(ph.iter().all(|v| (v - 30.0).abs() < 1e-9) && gd.iter().all(|v| v.abs() < 1e-9));
    }

    /// Returns the turns of phase `deg` (°) from its first point to its last, unwrapped.
    fn turns(deg: &[f64]) -> f64 {
        deg.windows(2).map(|w| (w[1] - w[0] + 180.0).rem_euclid(360.0) - 180.0).sum::<f64>() / 360.0
    }

    /// The exact phase and group delay of 1/(1 + jf/fc) at 20 Hz to 2 kHz, every 1/96 octave.
    fn low_pass(fc: f64) -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) {
        let f = acoustics::log_frequencies(20.0, 2000.0, 638);
        let h: Vec<C64> = f.iter().map(|f| 1.0 / C64::new(1.0, f / fc)).collect();
        let delay = f.iter().map(|f| 1e3 / (2.0 * PI * fc) / (1.0 + (f / fc).powi(2))).collect();
        (h.iter().map(|&h| db(h)).collect(), h.iter().map(|h| h.arg().to_degrees()).collect(), delay, f)
    }

    /// Smooth curves keep their phase and group delay under narrow windows, to the ends.
    #[test]
    fn a_smooth_phase_stays() {
        let (_, phase, _, f) = low_pass(100.0);
        let (ph, gd) = smooth_phase(&f, &phase, Smoothing::Octaves(1.0 / 48.0));
        // the unsmoothed slope, as the charts take it
        let (_, delay) = smooth_phase(&f, &phase, Smoothing::Octaves(0.0));
        for i in 0..f.len() {
            assert!((ph[i] - phase[i]).abs() < 0.01, "{} Hz: {}° vs {}°", f[i], ph[i], phase[i]);
            assert!((gd[i] - delay[i]).abs() < 0.005, "{} Hz: {} vs {} ms", f[i], gd[i], delay[i]);
        }
    }

    /// A reflection 50 ms late, at half the direct sound's pressure: its ripples average out
    /// under a third of an octave, leaving the direct sound's phase and group delay.
    #[test]
    fn late_sound_cancels() {
        let (level, phase, delay, f) = low_pass(100.0);
        let p: Vec<C64> = level
            .iter()
            .zip(&phase)
            .zip(&f)
            .map(|((l, a), f)| {
                C64::from_polar(10f64.powf(l / 20.0), a.to_radians()) * (1.0 + 0.5 * C64::cis(-2.0 * PI * f * 0.05))
            })
            .collect();
        let pr: Vec<f64> = p.iter().map(|p| p.arg().to_degrees()).collect();
        let (ph, gd) = smooth_phase(&f, &pr, Smoothing::Octaves(1.0 / 3.0));
        let (_, raw) = smooth_phase(&f, &pr, Smoothing::Octaves(0.0));
        for i in (0..f.len()).filter(|&i| (200.0..1000.0).contains(&f[i])) {
            assert!((ph[i] - phase[i]).abs() < 0.5, "{} Hz: {}° vs {}°", f[i], ph[i], phase[i]);
            assert!((gd[i] - delay[i]).abs() < 0.05, "{} Hz: {} vs {} ms", f[i], gd[i], delay[i]);
        }
        assert!(raw.iter().fold(0.0f64, |m, g| m.max(*g)) > 15.0);
    }

    /// Smoothing keeps the turns: a 5 ms delay turns 10 times from 20 Hz to 2 kHz, and an echo
    /// twice as loud as the direct sound adds one turn per ripple.
    #[test]
    fn the_turns_stay() {
        let f = acoustics::log_frequencies(20.0, 2000.0, 638);
        let curves: [Vec<f64>; 2] = [
            f.iter().map(|f| (-2.0 * PI * f * 0.005).to_degrees()).collect(),
            f.iter().map(|f| (1.0 + 2.0 * C64::cis(-2.0 * PI * f * 0.005)).arg().to_degrees()).collect(),
        ];
        for phase in curves {
            assert!((turns(&phase) + 9.9).abs() < 0.1, "{}", turns(&phase));
            for s in ALL {
                let (ph, _) = smooth_phase(&f, &phase, s);
                assert!((turns(&ph) - turns(&phase)).abs() < 0.1, "{s:?}: {} vs {}", turns(&ph), turns(&phase));
            }
        }
    }
}
