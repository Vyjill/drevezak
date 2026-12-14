//! Dense complex solve for the small systems a network gives (tens of unknowns).

use num_complex::Complex64 as C64;

/// Solves `a` · x = `b` in place by Gaussian elimination with partial pivoting.
///
/// `a` is `n` × `n`, row-major, and is overwritten. On success `b` holds x.
/// Returns `Err(())` if a pivot is exactly zero (the matrix is singular).
pub(crate) fn solve_in_place(a: &mut [C64], b: &mut [C64], n: usize) -> Result<(), ()> {
    for col in 0..n {
        let piv = (col..n).max_by(|&i, &j| a[i * n + col].l1_norm().total_cmp(&a[j * n + col].l1_norm())).ok_or(())?;
        if a[piv * n + col] == C64::ZERO {
            return Err(());
        }
        if piv != col {
            for c in col..n {
                a.swap(piv * n + c, col * n + c);
            }
            b.swap(piv, col);
        }
        let pivot = a[col * n + col];
        for r in col + 1..n {
            let factor = a[r * n + col] / pivot;
            if factor == C64::ZERO {
                continue;
            }
            for c in col + 1..n {
                let v = a[col * n + c];
                a[r * n + c] -= factor * v;
            }
            let v = b[col];
            b[r] -= factor * v;
        }
    }
    for r in (0..n).rev() {
        let s = (r + 1..n).fold(b[r], |s, c| s - a[r * n + c] * b[c]);
        b[r] = s / a[r * n + r];
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solves_a_system_that_needs_pivoting() {
        let c = |re: f64, im: f64| C64::new(re, im);
        let mut a = vec![c(0.0, 0.0), c(2.0, 1.0), c(1.0, -1.0), c(3.0, 0.0)];
        let x = [c(1.0, 2.0), c(-0.5, 0.25)];
        let mut b = vec![a[0] * x[0] + a[1] * x[1], a[2] * x[0] + a[3] * x[1]];
        solve_in_place(&mut a, &mut b, 2).unwrap();
        assert!((b[0] - x[0]).norm() < 1e-15 && (b[1] - x[1]).norm() < 1e-15);
    }

    #[test]
    fn rejects_a_singular_matrix() {
        let mut a = vec![C64::new(1.0, 0.0), C64::new(2.0, 0.0), C64::new(2.0, 0.0), C64::new(4.0, 0.0)];
        let mut b = vec![C64::ZERO; 2];
        assert!(solve_in_place(&mut a, &mut b, 2).is_err());
    }
}
