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
//! - **Between openings** ([`Room::reflections`], for [`crate::coupling`]): what the room adds
//!   to the open air over a rigid floor, wherever the points are. Split as Ewald sums are: the
//!   modes give every image of a source as a Gaussian of width s; the rest of each image's
//!   field, which vanishes a few s away, comes from its closed form (complementary error
//!   functions) for the images that near. The images added that way are those of rigid walls,
//!   which a lightly damped room's nearby images barely differ from.
//!
//! Not modelled: the cabinets neither shadow nor scatter.

use std::f64::consts::{PI, SQRT_2};

use num_complex::Complex64 as C64;

use crate::acoustics::Air;
use crate::field::{self, NEAR, Source};
use crate::special::faddeeva;

/// The largest k·s: the correction e^(k²s²/2) stays below 23, far from cancellation.
const KS_MAX: f64 = 2.5;
/// The Gaussian weight is cut where it falls below 10⁻⁴ of the correction: e^(−9.2).
const CUT: f64 = 18.4;
/// The width (m) of the sources for maps, whose levels within 1 m of a source are off scale.
const S_MAP: f64 = 0.25;
/// The widths (m) for points, a third of their distance to the nearest source within these.
const S_POINTS: (f64, f64) = (0.25, 1.5);
/// The width (m) of the sources for the reflections between openings.
const S_OPENINGS: f64 = 1.0;
/// How many widths away an image's field is the Gaussian's: beyond, the rest is below 10⁻⁴.
const REACH: f64 = 5.0;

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

    /// Returns, for each pair of `groups`, the pressure (Pa rms) at the first per unit flow
    /// (m³/s rms) of the second, at frequency `f`, less what the open air over a rigid floor
    /// gives there (the direct sound and its mirror image in the floor): what the walls and the
    /// ceiling add, and the floor's absorption takes. A group is a source spread over points (m),
    /// each with its share of the flow; its pressure is theirs averaged with the same weights.
    /// Row-major, symmetric, finite for a group with itself.
    pub fn reflections(&self, air: &Air, f: f64, groups: &[&[([f64; 3], f64)]]) -> Vec<C64> {
        let k = air.wavenumber(f);
        let jwr = C64::new(0.0, 2.0 * PI * f * air.rho);
        let s = S_OPENINGS.min(KS_MAX / k);
        self.beyond(C64::from(k), k, s, groups).into_iter().map(|g| g * jwr).collect()
    }

    /// Returns what [`Self::reflections`] gives, over jωρ, for wavenumber `kappa` (complex only
    /// in tests, for a lossy medium) and sources of width `s`. `k` sets the modes' cut and damping.
    fn beyond(&self, kappa: C64, k: f64, s: f64, groups: &[&[([f64; 3], f64)]]) -> Vec<C64> {
        let ng = groups.len();
        let points: Vec<(usize, [f64; 3], f64)> =
            groups.iter().enumerate().flat_map(|(g, ps)| ps.iter().map(move |&(at, w)| (g, at, w))).collect();
        // the modes see each group as one source per depth it spans: a unit
        let mut depths: Vec<f64> = Vec::new();
        let mut units: Vec<(usize, usize)> = Vec::new();
        let unit: Vec<usize> = points
            .iter()
            .map(|&(g, at, _)| {
                let d = depths.iter().position(|z| (z - at[2]).abs() < 1e-9).unwrap_or_else(|| {
                    depths.push(at[2]);
                    depths.len() - 1
                });
                units.iter().position(|&u| u == (g, d)).unwrap_or_else(|| {
                    units.push((g, d));
                    units.len() - 1
                })
            })
            .collect();
        let modal = self.pairs(kappa * kappa, k, s, &points, &unit, &units, &depths);
        let nu = units.len();
        let correction = (kappa * kappa * s * s / 2.0).exp();
        let mut out = vec![C64::ZERO; ng * ng];
        for u in 0..nu {
            for v in 0..nu {
                out[units[u].0 * ng + units[v].0] += modal[u * nu + v] * correction;
            }
        }
        let split = Split::new(kappa, s);
        let mut axes: [Vec<(f64, bool, bool)>; 3] = Default::default();
        for (a, &(i, at, wa)) in points.iter().enumerate() {
            for (b, &(j, src, wb)) in points.iter().enumerate().skip(a) {
                let floor = [src[0], 2.0 * self.min[1] - src[1], src[2]];
                let mut v = -split.long(field::distance(at, src)) - split.long(field::distance(at, floor));
                self.images(src, at, split.reach, &mut axes, |r| v += split.short(r));
                let v = v * (wa * wb);
                out[i * ng + j] += v;
                if a != b {
                    out[j * ng + i] += v;
                }
            }
        }
        out
    }

    /// Calls `f` with the distance (m) from `at` to each image of `src` within `reach`, but
    /// `src` itself and its mirror image in the floor (the low wall on axis 1). `axes` is scratch
    /// space, reused between calls.
    fn images(
        &self,
        src: [f64; 3],
        at: [f64; 3],
        reach: f64,
        axes: &mut [Vec<(f64, bool, bool)>; 3],
        mut f: impl FnMut(f64),
    ) {
        // per axis: each image coordinate's offset from `at`, whether it is the source's own
        // coordinate, and whether it is mirrored in the low wall alone
        for (a, v) in axes.iter_mut().enumerate() {
            let (u, x, l) = (src[a] - self.min[a], at[a] - self.min[a], self.size[a]);
            v.clear();
            for sign in [1.0, -1.0] {
                let first = ((x - reach - sign * u) / (2.0 * l)).ceil() as i64;
                let last = ((x + reach - sign * u) / (2.0 * l)).floor() as i64;
                for m in first..=last {
                    v.push((sign * u + 2.0 * m as f64 * l - x, sign > 0.0 && m == 0, sign < 0.0 && m == 0));
                }
            }
        }
        for &(dx, x, _) in &axes[0] {
            for &(dy, y, mirrored) in &axes[1] {
                for &(dz, z, _) in &axes[2] {
                    let r = (dx * dx + dy * dy + dz * dz).sqrt();
                    if !(x && z && (y || mirrored)) && r <= reach {
                        f(r);
                    }
                }
            }
        }
    }

    /// Returns Σ Ψ_u·Ψ_v·W over the modes for each pair of `units`, W as in [`Self::points`]:
    /// U × U, row-major, symmetric. A unit is a group at one depth (index into `depths`): Ψ_u
    /// is the sum of w·ψ over its points, `points` giving each point's group, position and
    /// weight w, and `unit` its unit.
    #[allow(clippy::too_many_arguments)]
    fn pairs(
        &self,
        k2: C64,
        k: f64,
        s: f64,
        points: &[(usize, [f64; 3], f64)],
        unit: &[usize],
        units: &[(usize, usize)],
        depths: &[f64],
    ) -> Vec<C64> {
        let modes = self.modes(k, s);
        let (n, nu, nd) = (points.len(), units.len(), depths.len());
        let at = |a: usize| points.iter().map(|p| p.1[a]).collect::<Vec<_>>();
        let (px, py, pz) =
            (self.table(&modes, 0, &at(0)), self.table(&modes, 1, &at(1)), self.table(&modes, 2, depths));
        let mut across = vec![0.0; nu];
        let mut along = vec![C64::ZERO; nd * nd];
        let mut row = vec![C64::ZERO; nd];
        let mut out = vec![C64::ZERO; nu * nu];
        modes.each(k2, k, |l, m, w| {
            across.fill(0.0);
            for (i, p) in points.iter().enumerate() {
                across[unit[i]] += p.2 * px[l * n + i] * py[m * n + i];
            }
            // Σ_n W·cos(kz·z_p)·cos(kz·z_q) for each pair of depths
            along.fill(C64::ZERO);
            for (r, w) in w.iter().enumerate() {
                let cz = &pz[r * nd..(r + 1) * nd];
                for p in 0..nd {
                    let wp = w * cz[p];
                    for q in p..nd {
                        along[p * nd + q] += wp * cz[q];
                    }
                }
            }
            for u in 0..nu {
                // unit u's factor for each depth of v
                let du = units[u].1;
                for (q, r) in row.iter_mut().enumerate() {
                    *r = along[du.min(q) * nd + du.max(q)] * across[u];
                }
                for (v, o) in out[u * nu + u..(u + 1) * nu].iter_mut().enumerate() {
                    *o += row[units[u + v].1] * across[u + v];
                }
            }
        });
        for u in 0..nu {
            for v in 0..u {
                out[u * nu + v] = out[v * nu + u];
            }
        }
        out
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

/// The free-field Green's function g(r) = e^(−jκr)/(4πr) as the sum of a long part, the field
/// of a Gaussian source of width s, which the modes give, and a short part, which vanishes a
/// few s away (Ewald's split): with η = 1/(s√2) and b = κs/√2,
/// short(r) = [e^(−jκr)·erfc(ηr − jb) + e^(jκr)·erfc(ηr + jb)] / (8πr).
struct Split {
    kappa: C64,
    eta: f64,
    b: C64,
    /// Beyond this distance (m) the short part is taken as 0.
    reach: f64,
}

impl Split {
    fn new(kappa: C64, s: f64) -> Self {
        Self { kappa, eta: 1.0 / (s * SQRT_2), b: kappa * s / SQRT_2, reach: REACH * s }
    }

    fn g(&self, r: f64) -> C64 {
        (-C64::I * self.kappa * r).exp() / (4.0 * PI * r)
    }

    /// Returns the short part at distance `r` (m), its point source kept [`NEAR`] away.
    fn short(&self, r: f64) -> C64 {
        if r > self.reach {
            return C64::ZERO;
        }
        if r < NEAR {
            return self.g(NEAR) - self.long(r);
        }
        self.exact_short(r)
    }

    /// Returns the long part at distance `r` (m): g − short, and at 0 its limit,
    /// [2η/√π·e^(b²) − jκ·erfc(jb)] / 4π.
    fn long(&self, r: f64) -> C64 {
        if r > self.reach {
            return self.g(r);
        }
        if r * self.eta < 1e-6 {
            let gauss = 2.0 * self.eta / PI.sqrt() * (self.b * self.b).exp();
            return (gauss - C64::I * self.kappa * erfc(C64::I * self.b)) / (4.0 * PI);
        }
        self.g(r) - self.exact_short(r)
    }

    /// Returns the short part at `r` > 0 from its formula. For a real κ its two terms are
    /// conjugate: it is e^(b² − η²r²)·Re w(b + jηr) / 4πr, w the Faddeeva function.
    fn exact_short(&self, r: f64) -> C64 {
        let x = self.eta * r;
        if self.kappa.im == 0.0 {
            let b = self.b.re;
            return C64::from((b * b - x * x).exp() * faddeeva(C64::new(b, x)).re / (4.0 * PI * r));
        }
        let e = (-C64::I * self.kappa * r).exp();
        (e * erfc(x - C64::I * self.b) + erfc(x + C64::I * self.b) / e) / (8.0 * PI * r)
    }
}

/// Returns erfc(`z`) = e^(−z²)·w(jz), for Re `z` ≥ 0 (w the Faddeeva function).
fn erfc(z: C64) -> C64 {
    debug_assert!(z.re >= 0.0, "erfc({z}) needs Re z ≥ 0");
    (-z * z).exp() * faddeeva(C64::I * z)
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

    /// Points near each other and near a wall, where the modes alone are off: a cone, a port
    /// below it, an opening behind them, all 0.4 m from the left wall, and a cabinet's cone beside.
    #[test]
    fn reflections_are_the_images_but_the_direct_sound_and_the_floor_s() {
        let size = [12.0, 5.0, 16.0];
        let room = Room::new([0.0; 3], size, HARD).unwrap();
        let points = [[0.4, 0.45, 3.0], [0.4, 0.12, 3.0], [0.4, 0.3, 3.3], [1.1, 0.45, 3.0]];
        let n = points.len();
        let alone: Vec<[([f64; 3], f64); 1]> = points.iter().map(|p| [(*p, 1.0)]).collect();
        let groups: Vec<&[([f64; 3], f64)]> = alone.iter().map(|g| g.as_slice()).collect();
        for f in [25.0, 125.0, 250.0, 480.0] {
            let k = 2.0 * PI * f / AIR.c;
            // lossier than above: the remainder is small, so the image sum must converge further
            let kappa = C64::new(k, -0.05);
            let got = room.beyond(kappa, k, S_OPENINGS.min(KS_MAX / k), &groups);
            let g = |a: [f64; 3], b: [f64; 3]| {
                let r = distance(a, b);
                (-C64::I * kappa * r).exp() / (4.0 * PI * r)
            };
            for (i, at) in points.iter().enumerate() {
                for (j, src) in points.iter().enumerate() {
                    let floor = [src[0], -src[1], src[2]];
                    let want = images(size, kappa, *src, *at, 26) - g(*src, *at) - g(floor, *at);
                    let got = got[i * n + j];
                    assert!((got - want).norm() < 5e-4 * want.norm(), "{f} Hz, {i} from {j}: {got} for {want}");
                }
            }
        }
    }

    /// A group is its points weighted, even across depths: here a port of two openings at two
    /// depths, a cone, and the port again as one group.
    #[test]
    fn a_group_is_its_points_weighted() {
        let room = Room::new([-3.0, 0.0, -1.5], [5.0, 3.5, 7.0], [[0.1; 2]; 3]).unwrap();
        let (a, b, cone) = ([0.1, 0.1, 0.0], [0.5, 0.1, -0.3], [0.3, 0.45, 0.0]);
        let air = Air { c: 343.0, rho: 1.2 };
        for f in [31.0, 87.0, 260.0] {
            let one = room.reflections(&air, f, &[&[(a, 1.0)], &[(b, 1.0)], &[(cone, 1.0)]]);
            let grouped = room.reflections(&air, f, &[&[(a, 0.4), (b, 0.6)], &[(cone, 1.0)]]);
            let mix = |row: [f64; 3], col: [f64; 3]| {
                (0..3)
                    .flat_map(|i| (0..3).map(move |j| (i, j)))
                    .map(|(i, j)| one[i * 3 + j] * row[i] * col[j])
                    .sum::<C64>()
            };
            let (port, c) = ([0.4, 0.6, 0.0], [0.0, 0.0, 1.0]);
            for (got, want) in [(grouped[0], mix(port, port)), (grouped[1], mix(port, c)), (grouped[3], mix(c, c))] {
                assert!((got - want).norm() < 1e-9 * want.norm(), "{f} Hz: {got} for {want}");
            }
        }
    }

    /// The real-κ shortcut gives the general formula.
    #[test]
    fn the_short_part_for_a_real_wavenumber_is_the_general_one() {
        let split = Split::new(C64::from(3.1), 0.4);
        for r in [0.06, 0.3, 0.9, 1.7] {
            let (e, x) = ((-C64::I * split.kappa * r).exp(), C64::from(split.eta * r));
            let general = (e * erfc(x - C64::I * split.b) + erfc(x + C64::I * split.b) / e) / (8.0 * PI * r);
            assert!((split.exact_short(r) - general).norm() < 1e-12 * general.norm(), "{r} m");
        }
    }

    #[test]
    fn erfc_matches_reference_values() {
        // scipy.special.erfc
        let cases = [
            ((0.3, 0.2), (0.6587625185278616, -0.2085288378827689)),
            ((1.5, -1.2), (-0.06412775186035706, -0.10615747258126523)),
            ((3.5, -1.77), (1.4929514008880302e-05, 4.099876233230309e-06)),
            ((0.0, 1.77), (1.0, -9.171568070794011)),
            ((2.0, 0.5), (-0.003502243313036346, -0.004740903031294336)),
        ];
        for ((x, y), (re, im)) in cases {
            let e = erfc(C64::new(x, y));
            assert!((e - C64::new(re, im)).norm() < 1e-9, "erfc({x} + {y}j) = {e}");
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
