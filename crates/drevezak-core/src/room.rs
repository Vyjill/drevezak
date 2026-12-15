//! The sound field of point sources in a closed rectangular room (a shoebox), as the sum of
//! its modes.
//!
//! For the stack view's room, and whoever changes it. SI, the room spanning `min`..`max`.
//! - **Modes:** those of rigid walls, ψ = cos(kx·(x − x0))·cos(ky·(y − y0))·cos(kz·(z − z0)), with
//!   k = π·(l/Lx, m/Ly, n/Lz). A source U at r₀ gives
//!   p(r) = jωρ·U·Σ ψ(r)·ψ(r₀) / (V·Λ·(k_n² − k² + jk·g_n)), Λ the mean of ψ² over the room.
//! - **Absorption:** each wall's random-incidence coefficient α makes it a small real
//!   admittance β = α/8, which damps every mode: g_n = Σ_walls ε·β / L, ε being 1 for a zero
//!   index and 2 otherwise (Morse's first-order perturbation). Oblique modes then decay as
//!   Sabine's formula says; axial and tangential ones, which miss some walls, more slowly.
//!   Valid while the walls are fairly hard (α up to about 0.3); α does not depend on frequency.
//! - **Convergence:** the sum converges slowly near a source, where the field is infinite. Each
//!   mode is weighted by e^(−k_n²·s²/2), which spreads every source into a Gaussian of width s;
//!   outside it, such a source gives the point's field times e^(−k²·s²/2), which is divided back
//!   out. The result is exact from about 3·s off a source (0.75 m for the maps); closer, it is
//!   finite instead of infinite. s shrinks above 1.6 kHz/s (s in m), so the sum always covers
//!   modes up to about twice the frequency.
//!
//! Not modelled: the cabinets neither shadow nor scatter, nor does the room load them.

use std::f64::consts::PI;

use num_complex::Complex64 as C64;

use crate::acoustics::Air;
use crate::field::{NEAR, Source};

/// The largest k·s: the correction e^(k²s²/2) stays below 23, far from cancellation.
const KS_MAX: f64 = 2.5;
/// The Gaussian weight is cut where it falls below 10⁻⁴ of the correction: e^(−9.2).
const CUT: f64 = 18.4;
/// The width (m) of the sources for maps, whose levels within 1 m of a source are off scale.
const S_MAP: f64 = 0.25;
/// The widths (m) for points, a third of their distance to the nearest source within these.
const S_POINTS: (f64, f64) = (0.25, 1.5);

/// A closed rectangular room: walls at `min` and `max` on each axis, each with its own
/// absorption.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    min: [f64; 3],
    size: [f64; 3],
    absorption: [[f64; 2]; 3],
}

impl Room {
    /// Returns the room between corners `min` and `max` (m), its walls absorbing `absorption`:
    /// on each axis, the wall at the low end then the one at the high end. Fails unless every
    /// side is at least 0.1 m and every coefficient between 0 and 1.
    pub fn new(min: [f64; 3], max: [f64; 3], absorption: [[f64; 2]; 3]) -> Result<Self, String> {
        let size = [0, 1, 2].map(|a| max[a] - min[a]);
        if size.iter().any(|l| !(*l >= 0.1 && l.is_finite())) {
            return Err(format!("a room needs at least 0.1 m along each side, not {size:?}"));
        }
        if absorption.as_flattened().iter().any(|a| !(0.0..=1.0).contains(a)) {
            return Err("absorption coefficients go from 0 to 1".into());
        }
        Ok(Self { min, size, absorption })
    }

    /// Returns the corner with the lowest coordinates (m).
    pub fn min(&self) -> [f64; 3] {
        self.min
    }

    /// Returns the corner with the highest coordinates (m).
    pub fn max(&self) -> [f64; 3] {
        [0, 1, 2].map(|a| self.min[a] + self.size[a])
    }

    /// Returns whether point `at` is inside the room or on its walls, within 1 mm.
    pub fn contains(&self, at: [f64; 3]) -> bool {
        (0..3).all(|a| at[a] >= self.min[a] - 1e-3 && at[a] <= self.min[a] + self.size[a] + 1e-3)
    }

    /// Returns the room's volume (m³).
    pub fn volume(&self) -> f64 {
        self.size.iter().product()
    }

    /// Returns Sabine's reverberation time (s): 24·ln 10·V / (c·Σ S·α); infinite with rigid walls.
    pub fn reverberation(&self, air: &Air) -> f64 {
        let area: f64 =
            (0..3).map(|a| self.volume() / self.size[a] * (self.absorption[a][0] + self.absorption[a][1])).sum();
        24.0 * 10f64.ln() * self.volume() / (air.c * area)
    }

    /// Returns the Schroeder frequency (Hz), 2000·√(T/V): above it, modes overlap and the
    /// field is statistical; below, single modes dominate.
    pub fn schroeder(&self, air: &Air) -> f64 {
        2000.0 * (self.reverberation(air) / self.volume()).sqrt()
    }

    /// Returns the pressures (Pa rms) of `sources` at each of `points` at frequency `f`.
    pub fn pressure(&self, air: &Air, f: f64, sources: &[Source], points: &[[f64; 3]]) -> Vec<C64> {
        let k = air.wavenumber(f);
        let near = points.iter().flat_map(|p| sources.iter().map(|s| distance(s.at, *p))).fold(f64::INFINITY, f64::min);
        let s = (near / 3.0).clamp(S_POINTS.0, S_POINTS.1).min(KS_MAX / k);
        let sum = self.points(C64::from(k * k), k, s, sources, points);
        let scale = strength(air, f, k * k, s);
        sum.into_iter().map(|p| p * scale).collect()
    }

    /// Returns the pressures (Pa rms) of `sources` at frequency `f` on the horizontal plane at
    /// height `y`: one row per z of `zs`, one column per x of `xs`. Points outside the room
    /// get what the room's mirror images would give there.
    pub fn plane(&self, air: &Air, f: f64, sources: &[Source], y: f64, xs: &[f64], zs: &[f64]) -> Vec<C64> {
        let k = air.wavenumber(f);
        let s = S_MAP.min(KS_MAX / k);
        let sum = self.grid(C64::from(k * k), k, s, sources, y, xs, zs);
        let scale = strength(air, f, k * k, s);
        sum.into_iter().map(|p| p * scale).collect()
    }

    /// Returns the modes of the room's axes for wavenumber `k` and source width `s`.
    fn modes(&self, k: f64, s: f64) -> Modes {
        let cut2 = k * k + CUT / (s * s);
        let axes = [0, 1, 2].map(|a| {
            let l = self.size[a];
            let beta = (self.absorption[a][0] + self.absorption[a][1]) / 8.0;
            let count = (cut2.sqrt() * l / PI) as usize + 1;
            let k: Vec<f64> = (0..count).map(|i| i as f64 * PI / l).collect();
            Axis {
                weight: k.iter().map(|k| (-k * k * s * s / 2.0).exp()).collect(),
                // ε·β / L and 1/Λ = ε
                damping: (0..count).map(|i| if i == 0 { beta / l } else { 2.0 * beta / l }).collect(),
                norm: (0..count).map(|i| if i == 0 { 1.0 } else { 2.0 }).collect(),
                k,
            }
        });
        Modes { axes, cut2, volume: self.volume() }
    }

    /// Returns cos(k_i·(u − u0)) on axis `a` for each mode i of `modes`, then each of `us`: row
    /// i holds every u.
    fn table(&self, modes: &Modes, a: usize, us: &[f64]) -> Vec<f64> {
        modes.axes[a].k.iter().flat_map(|k| us.iter().map(move |u| (k * (u - self.min[a])).cos())).collect()
    }

    /// Returns Σ U·ψ(r)ψ(r₀)·W at each of `points`, where W is a mode's Gaussian weight over
    /// V·Λ·(k_n² − `k2` + j·`k`·g_n). `k2` is complex only in tests, for a lossy medium.
    fn points(&self, k2: C64, k: f64, s: f64, sources: &[Source], points: &[[f64; 3]]) -> Vec<C64> {
        let modes = self.modes(k, s);
        let drive = Drive::new(self, &modes, sources);
        let [px, py, pz] = [0, 1, 2].map(|a| self.table(&modes, a, &points.iter().map(|p| p[a]).collect::<Vec<_>>()));
        let (nd, np) = (drive.depths, points.len());
        let mut a = vec![C64::ZERO; nd];
        let mut b = vec![0.0; np];
        let mut out = vec![C64::ZERO; np];
        modes.each(k2, k, |l, m, w| {
            drive.pair(l, m, &mut a);
            for (i, b) in b.iter_mut().enumerate() {
                *b = px[l * np + i] * py[m * np + i];
            }
            for (n, w) in w.iter().enumerate() {
                let amp = w * dot(&a, &drive.sz[n * nd..(n + 1) * nd]);
                for ((o, b), c) in out.iter_mut().zip(&b).zip(&pz[n * np..(n + 1) * np]) {
                    *o += amp * (b * c);
                }
            }
        });
        out
    }

    /// Returns what [`Self::points`] gives on the plane at height `y` over `xs` × `zs`, rows
    /// along z. The modes separate: the sum runs over the plane's columns and rows apart.
    #[allow(clippy::too_many_arguments)]
    fn grid(&self, k2: C64, k: f64, s: f64, sources: &[Source], y: f64, xs: &[f64], zs: &[f64]) -> Vec<C64> {
        let modes = self.modes(k, s);
        let drive = Drive::new(self, &modes, sources);
        let (gx, gy, gz) = (self.table(&modes, 0, xs), self.table(&modes, 1, &[y]), self.table(&modes, 2, zs));
        let nd = drive.depths;
        let (nl, nn) = (modes.axes[0].k.len(), modes.axes[2].k.len());
        // b[l][n]: the sum over the y modes at the plane's height
        let mut b = vec![C64::ZERO; nl * nn];
        let mut a = vec![C64::ZERO; nd];
        modes.each(k2, k, |l, m, w| {
            drive.pair(l, m, &mut a);
            for ((b, w), n) in b[l * nn..(l + 1) * nn].iter_mut().zip(w).zip(0..) {
                *b += w * gy[m] * dot(&a, &drive.sz[n * nd..(n + 1) * nd]);
            }
        });
        // t[j][l] = Σ_n b[l][n]·cos(kz·z_j), then p[j][i] = Σ_l t[j][l]·cos(kx·x_i)
        let (nx, nz) = (xs.len(), zs.len());
        let mut t = vec![C64::ZERO; nz * nl];
        for l in 0..nl {
            for n in 0..nn {
                let v = b[l * nn + n];
                if v == C64::ZERO {
                    continue;
                }
                for j in 0..nz {
                    t[j * nl + l] += v * gz[n * nz + j];
                }
            }
        }
        let mut out = vec![C64::ZERO; nz * nx];
        for j in 0..nz {
            let row = &mut out[j * nx..(j + 1) * nx];
            for (l, v) in t[j * nl..(j + 1) * nl].iter().enumerate() {
                for (o, c) in row.iter_mut().zip(&gx[l * nx..(l + 1) * nx]) {
                    *o += v * c;
                }
            }
        }
        out
    }
}

/// The sources as the sums take them: cos tables across and up, and along z by depth, the
/// sources at one depth sharing one. Openings mostly lie on a few planes (the cabinets'
/// fronts), so this divides the work by about the number of sources per depth.
struct Drive<'a> {
    sources: &'a [Source],
    sx: Vec<f64>,
    sy: Vec<f64>,
    /// Each source's depth, an index into the depths.
    depth: Vec<usize>,
    sz: Vec<f64>,
    depths: usize,
}

impl<'a> Drive<'a> {
    fn new(room: &Room, modes: &Modes, sources: &'a [Source]) -> Self {
        let at = |a: usize| sources.iter().map(|s| s.at[a]).collect::<Vec<_>>();
        let mut zs: Vec<f64> = Vec::new();
        let depth = sources
            .iter()
            .map(|s| {
                zs.iter().position(|z| (z - s.at[2]).abs() < 1e-9).unwrap_or_else(|| {
                    zs.push(s.at[2]);
                    zs.len() - 1
                })
            })
            .collect();
        let (sx, sy, sz) = (room.table(modes, 0, &at(0)), room.table(modes, 1, &at(1)), room.table(modes, 2, &zs));
        Self { sources, sx, sy, depth, sz, depths: zs.len() }
    }

    /// Sets `a` to Σ U·cos(kx·x)·cos(ky·y) per depth for modes `l` across and `m` up.
    fn pair(&self, l: usize, m: usize, a: &mut [C64]) {
        let ns = self.sources.len();
        a.fill(C64::ZERO);
        for (i, s) in self.sources.iter().enumerate() {
            a[self.depth[i]] += s.u * (self.sx[l * ns + i] * self.sy[m * ns + i]);
        }
    }
}

/// One axis's modes: wavenumber, Gaussian weight, damping ε·β/L and 1/Λ = ε.
struct Axis {
    k: Vec<f64>,
    weight: Vec<f64>,
    damping: Vec<f64>,
    norm: Vec<f64>,
}

/// The modes of a room up to wavenumber √`cut2`.
struct Modes {
    axes: [Axis; 3],
    cut2: f64,
    volume: f64,
}

impl Modes {
    /// Calls `f(l, m, w)` for each pair of x and y modes below the cut, `w` holding the weight
    /// W = e^(−k_n²s²/2) / (V·Λ·D) of each z mode n below it, from 0.
    fn each(&self, k2: C64, k: f64, mut f: impl FnMut(usize, usize, &[C64])) {
        let [x, y, z] = &self.axes;
        let mut w = Vec::with_capacity(z.k.len());
        for l in 0..x.k.len() {
            let kl2 = x.k[l] * x.k[l];
            if kl2 > self.cut2 {
                break;
            }
            for m in 0..y.k.len() {
                let km2 = kl2 + y.k[m] * y.k[m];
                if km2 > self.cut2 {
                    break;
                }
                let (wlm, glm, nlm) = (x.weight[l] * y.weight[m], x.damping[l] + y.damping[m], x.norm[l] * y.norm[m]);
                w.clear();
                for n in 0..z.k.len() {
                    let kn2 = km2 + z.k[n] * z.k[n];
                    if kn2 > self.cut2 {
                        break;
                    }
                    let d = kn2 - k2 + C64::new(0.0, k * (glm + z.damping[n]));
                    w.push(wlm * z.weight[n] * nlm * z.norm[n] / (self.volume * d));
                }
                f(l, m, &w);
            }
        }
    }
}

/// Returns Σ aᵢ·cᵢ.
fn dot(a: &[C64], c: &[f64]) -> C64 {
    a.iter().zip(c).fold(C64::ZERO, |sum, (a, c)| sum + a * c)
}

/// Returns jωρ times the correction e^(`k2`·s²/2) for sources of width `s`.
fn strength(air: &Air, f: f64, k2: f64, s: f64) -> C64 {
    C64::new(0.0, 2.0 * PI * f * air.rho * (k2 * s * s / 2.0).exp())
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt().max(NEAR)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AIR: Air = Air { c: 343.0, rho: 1.2 };
    const HARD: [[f64; 2]; 3] = [[0.0; 2]; 3];

    fn db(p: C64) -> f64 {
        20.0 * p.norm().log10()
    }

    /// Σ e^(−jκr) / (4πr) over the image sources of `at` in a rigid room of `size` (corner at
    /// the origin), for every image within `order` room lengths on each axis.
    fn images(size: [f64; 3], kappa: C64, src: [f64; 3], at: [f64; 3], order: i32) -> C64 {
        let mut sum = C64::ZERO;
        for sign in 0..8 {
            let q = [0, 1, 2].map(|a| if sign >> a & 1 == 1 { -src[a] } else { src[a] });
            for i in -order..=order {
                for j in -order..=order {
                    for n in -order..=order {
                        let image = [
                            2.0 * f64::from(i) * size[0] + q[0],
                            2.0 * f64::from(j) * size[1] + q[1],
                            2.0 * f64::from(n) * size[2] + q[2],
                        ];
                        let r = distance(image, at);
                        sum += (-C64::i() * kappa * r).exp() / (4.0 * PI * r);
                    }
                }
            }
        }
        sum
    }

    #[test]
    fn the_modal_sum_is_the_image_sum_away_from_the_source() {
        // a rigid room in a lossy medium, where the image sum converges
        let size = [12.0, 5.0, 16.0];
        let room = Room::new([0.0; 3], size, HARD).unwrap();
        let src = [5.3, 0.4, 1.1];
        let one = [Source { at: src, u: C64::ONE }];
        for f in [25.0, 125.0, 250.0] {
            let k = 2.0 * PI * f / AIR.c;
            let kappa = C64::new(k, -0.02);
            let points = [[6.3, 1.0, 2.6], [2.3, 1.2, 7.1], [7.3, 1.4, 13.1]];
            let s = 0.25f64.min(KS_MAX / k);
            let got = room.points(kappa * kappa, k, s, &one, &points);
            for (p, g) in points.iter().zip(got) {
                let want = images(size, kappa, src, *p, 26);
                let g = g * (kappa * kappa * s * s / 2.0).exp();
                assert!((db(g) - db(want)).abs() < 0.05, "{f} Hz at {p:?}: {} dB", db(g) - db(want));
                assert!((g / want).arg().abs() < 0.01, "{f} Hz at {p:?}");
            }
            // the plane gives the same as the points on it
            let (xs, zs) = ([2.3, 6.3, 7.3], [2.6, 7.1]);
            let grid = room.grid(kappa * kappa, k, s, &one, 1.2, &xs, &zs);
            let on: Vec<[f64; 3]> = zs.iter().flat_map(|z| xs.iter().map(|x| [*x, 1.2, *z])).collect();
            for (g, p) in grid.iter().zip(room.points(kappa * kappa, k, s, &one, &on)) {
                assert!((g - p).norm() < 1e-9 * p.norm());
            }
        }
    }

    #[test]
    fn sabine_and_schroeder() {
        let room = Room::new([0.0; 3], [10.0, 4.0, 8.0], [[0.1; 2]; 3]).unwrap();
        // A = 0.1 · 2·(10·4 + 10·8 + 4·8) = 30.4 m²
        let t = 24.0 * 10f64.ln() * 320.0 / (343.0 * 30.4);
        assert!((room.reverberation(&AIR) - t).abs() < 1e-12);
        assert!((room.schroeder(&AIR) - 2000.0 * (t / 320.0).sqrt()).abs() < 1e-9);
        assert!(Room::new([0.0; 3], [1.0; 3], HARD).unwrap().reverberation(&AIR).is_infinite());
    }

    #[test]
    fn an_oblique_mode_decays_as_sabine_says() {
        // the resonance of mode (1, 1, 1) is 2δ wide (rad/s) at −3 dB, δ = 6.91 / T
        let room = Room::new([0.0; 3], [7.0, 5.0, 3.0], [[0.05; 2]; 3]).unwrap();
        let fm = AIR.c / 2.0 * (1.0 / 49.0 + 1.0 / 25.0 + 1.0 / 9.0f64).sqrt();
        let delta = 3.0 * 10f64.ln() / room.reverberation(&AIR);
        let modes = room.modes(1.0, 1.0);
        let g = modes.axes.iter().map(|a| a.damping[1]).sum::<f64>();
        assert!((AIR.c * g / 2.0 - delta).abs() < 1e-12 * delta);
        // and the response peaks there
        let one = [Source { at: [0.0, 0.0, 0.0], u: C64::ONE }];
        let level = |f: f64| db(room.pressure(&AIR, f, &one, &[[7.0, 5.0, 3.0]])[0]);
        assert!(level(fm) > level(fm - 1.5) && level(fm) > level(fm + 1.5));
    }

    #[test]
    fn a_source_at_the_centre_does_not_drive_the_first_mode() {
        let room = Room::new([0.0; 3], [6.0, 3.0, 4.0], [[0.1; 2]; 3]).unwrap();
        let first = AIR.c / 12.0; // mode (1, 0, 0)
        let at =
            |src: [f64; 3]| db(room.pressure(&AIR, first, &[Source { at: src, u: C64::ONE }], &[[5.5, 1.5, 2.0]])[0]);
        assert!(at([0.0, 0.0, 0.0]) > at([3.0, 1.5, 2.0]) + 10.0);
    }

    #[test]
    fn bad_rooms_are_refused() {
        assert!(Room::new([0.0; 3], [5.0, 0.0, 5.0], HARD).is_err());
        assert!(Room::new([0.0; 3], [5.0; 3], [[0.1, 1.2], [0.0; 2], [0.0; 2]]).is_err());
        assert!(Room::new([0.0; 3], [5.0, f64::NAN, 5.0], HARD).is_err());
    }
}
