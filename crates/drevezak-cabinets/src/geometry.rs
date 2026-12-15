//! 2D helpers for the sections: points, polygons and driver outlines.

use crate::build::{Shape, ShapeKind};
use crate::driver::Mounting;

/// A point or a vector in a section (m).
pub type P = [f64; 2];

pub fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}

pub fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}

pub fn mul(a: P, k: f64) -> P {
    [a[0] * k, a[1] * k]
}

pub fn norm(a: P) -> f64 {
    a[0].hypot(a[1])
}

/// Returns the area of polygon `pts` (either winding).
pub fn shoelace(pts: &[P]) -> f64 {
    let n = pts.len();
    0.5 * (0..n).map(|i| pts[i][0] * pts[(i + 1) % n][1] - pts[i][1] * pts[(i + 1) % n][0]).sum::<f64>().abs()
}

/// Returns the rectangle with corners (`x0`, `y0`) and (`x1`, `y1`).
pub fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<P> {
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

/// Returns a shape of kind `kind` through `points`, spanning the whole depth.
pub fn shape(kind: ShapeKind, points: Vec<P>) -> Shape {
    Shape { kind, points, warn: false, behind: false, z: Vec::new(), part: None }
}

/// Returns the outline shapes of a driver `m` mounted at `c` on a baffle running along unit
/// vector `u`, with unit normal `n` pointing to the magnet: basket and magnet, plus the cone
/// face on the other side of the baffle if `face`.
pub fn driver_shapes(c: P, u: P, n: P, m: &Mounting, face: bool) -> Vec<Shape> {
    let pt = |a: f64, k: f64| add(c, add(mul(u, a), mul(n, k)));
    let (r, dep) = (m.cutout / 2.0, m.depth);
    let mut out = vec![
        shape(ShapeKind::Basket, vec![pt(r, 0.0), pt(-r, 0.0), pt(-0.38 * r, dep * 0.6), pt(0.38 * r, dep * 0.6)]),
        shape(
            ShapeKind::Magnet,
            vec![pt(0.47 * r, dep * 0.6), pt(-0.47 * r, dep * 0.6), pt(-0.47 * r, dep), pt(0.47 * r, dep)],
        ),
    ];
    if face {
        out.push(shape(
            ShapeKind::Cone,
            vec![pt(0.9 * r, 0.0), pt(-0.9 * r, 0.0), pt(-0.6 * r, -0.02), pt(0.6 * r, -0.02)],
        ));
    }
    out
}

/// Returns the points of driver `m`'s body the prototypes test for collisions: the corners
/// of the basket at 60 % of the depth and of the magnet, offset `offset` from centre `c` along
/// the normal `n`; `u` runs along the baffle.
pub fn body_points(c: P, u: P, n: P, m: &Mounting, offset: f64) -> [P; 4] {
    let dep = m.depth;
    let pt = |a: f64, k: f64| add(c, add(mul(u, a), mul(n, k + offset)));
    [pt(0.15, dep * 0.6), pt(-0.15, dep * 0.6), pt(0.1, dep), pt(-0.1, dep)]
}

/// Returns `n` z ranges of width `width` spread evenly across `depth`.
pub fn spread(n: u32, width: f64, depth: f64) -> Vec<[f64; 2]> {
    (0..n).map(|i| depth * (f64::from(i) + 0.5) / f64::from(n)).map(|z| [z - width / 2.0, z + width / 2.0]).collect()
}

/// Returns the parts of [0, `depth`] that `ranges` (sorted, disjoint) leave free.
pub fn complement(ranges: &[[f64; 2]], depth: f64) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    let mut z = 0.0;
    for r in ranges {
        if r[0] > z {
            out.push([z, r[0]]);
        }
        z = r[1];
    }
    if z < depth {
        out.push([z, depth]);
    }
    out
}
