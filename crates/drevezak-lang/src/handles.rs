//! Drags: a handle moves its parameters so that its point follows the pointer on its free
//! axes, while each `keeping` expression stays at its value before the drag.
//!
//! The equations are solved by damped Newton with a finite-difference Jacobian, at most 20
//! steps; then the parameters are clamped to their bounds. An affine handle (a corner, a slot
//! end) converges in one step. If Newton does not converge, the values stay as they were.

use drevezak_cabinets::{DriverSpec, Values};

use crate::ast::{Axis, DeclKind};
use crate::eval::{Eval, R, count};
use crate::program::Program;
use crate::value::Value;

const STEPS: usize = 20;
const TOLERANCE: f64 = 1e-10;

/// Returns `values` with handle `handle` of `prog` dragged to (`x`, `y`) with `driver`. An
/// unknown handle, or one that does not converge, returns `values` unchanged.
pub fn drag(prog: &Program, handle: &str, x: f64, y: f64, values: &Values, driver: &DriverSpec) -> Values {
    let Some(DeclKind::Handle { at, axis, moves, keeping, .. }) =
        prog.decls.iter().map(|d| &d.kind).find(|k| matches!(k, DeclKind::Handle { name, .. } if name.text == handle))
    else {
        return values.clone();
    };
    let Some(params): Option<Vec<usize>> = moves.iter().map(|m| prog.param_named(&m.text)).collect() else {
        return values.clone();
    };
    let keys: Vec<&str> = moves.iter().map(|m| m.text.as_str()).collect();
    let with = |u: &[f64]| {
        let mut v = values.clone();
        for (k, x) in keys.iter().zip(u) {
            v.insert((*k).to_owned(), *x);
        }
        v
    };
    // the residuals at parameter values `u`, kept values scaled by their size before the drag
    let kept = |v: &Values| -> R<Vec<f64>> {
        let ev = Eval::new(prog, v, driver);
        keeping.iter().map(|k| ev.num_of(k, None).map(|(x, _)| x)).collect()
    };
    let start = {
        let ev = Eval::new(prog, values, driver);
        params.iter().map(|&i| ev.param(i).map(|v| num(&v))).collect::<R<Vec<f64>>>()
    };
    let (Ok(u0), Ok(k0)) = (start, kept(values)) else { return values.clone() };
    let residual = |u: &[f64]| -> Option<Vec<f64>> {
        let v = with(u);
        let ev = Eval::new(prog, &v, driver);
        let p = ev.expr(at, None).and_then(|a| ev.point(&a, at.span)).ok()?;
        let mut r = match axis {
            None => vec![p[0] - x, p[1] - y],
            Some(Axis::X) => vec![p[0] - x],
            Some(Axis::Y) => vec![p[1] - y],
        };
        let k = kept(&v).ok()?;
        r.extend(k.iter().zip(&k0).map(|(a, b)| (a - b) / b.abs().max(1e-9)));
        Some(r)
    };
    if residual(&u0).is_none_or(|r| r.len() != u0.len()) {
        return values.clone();
    }

    let norm = |r: &[f64]| r.iter().map(|x| x * x).sum::<f64>().sqrt();
    let mut u = u0.clone();
    let mut converged = false;
    for _ in 0..STEPS {
        let Some(r) = residual(&u) else { break };
        if norm(&r) < TOLERANCE {
            converged = true;
            break;
        }
        let mut jac = vec![vec![0.0; u.len()]; r.len()];
        for j in 0..u.len() {
            let h = 1e-7 * u[j].abs().max(1e-3);
            let mut v = u.clone();
            v[j] += h;
            let Some(rj) = residual(&v) else { return values.clone() };
            for (row, (a, b)) in jac.iter_mut().zip(rj.iter().zip(&r)) {
                row[j] = (a - b) / h;
            }
        }
        let Some(du) = solve(jac, r.iter().map(|x| -x).collect()) else { break };
        let mut lambda = 1.0;
        let mut next = None;
        while lambda > 1e-3 {
            let v: Vec<f64> = u.iter().zip(&du).map(|(a, d)| a + lambda * d).collect();
            if residual(&v).is_some_and(|rv| norm(&rv) < norm(&r)) {
                next = Some(v);
                break;
            }
            lambda /= 2.0;
        }
        let Some(v) = next else { break };
        u = v;
    }
    if !converged && residual(&u).is_none_or(|r| norm(&r) >= TOLERANCE) {
        return values.clone();
    }
    let mut out = with(&u);
    let ev = Eval::new(prog, &out, driver);
    let clamped: Vec<(String, f64)> = params
        .iter()
        .zip(&keys)
        .filter_map(|(&i, k)| {
            let (lo, hi) = ev.bounds(i).ok()?;
            let v = out[*k].max(lo).min(hi);
            Some(((*k).to_owned(), if prog.is_count(i) { count(v) } else { v }))
        })
        .collect();
    drop(ev);
    out.extend(clamped);
    out
}

fn num(v: &Value) -> f64 {
    match v {
        Value::Num(x, _) => *x,
        _ => unreachable!("parameters are numbers"),
    }
}

/// Solves the square system `a` x = `b` by Gaussian elimination with partial pivoting; None
/// if it is singular.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[p][c].abs() < 1e-300 {
            return None;
        }
        a.swap(c, p);
        b.swap(c, p);
        for r in c + 1..n {
            let f = a[r][c] / a[c][c];
            for k in c..n {
                a[r][k] -= f * a[c][k];
            }
            b[r] -= f * b[c];
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        x[r] = (b[r] - (r + 1..n).map(|k| a[r][k] * x[k]).sum::<f64>()) / a[r][r];
    }
    Some(x)
}
