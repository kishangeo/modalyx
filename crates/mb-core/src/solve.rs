//! Small dense solvers: Gaussian elimination and exact bounded least squares.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

/// Solve M x = r by Gaussian elimination with partial pivoting. None if singular.
pub fn solve_lin(mut m: Vec<Vec<f64>>, mut r: Vec<f64>) -> Option<Vec<f64>> {
    let n = r.len();
    let scale = m.iter().flatten().fold(0.0f64, |a, v| a.max(v.abs()));
    if scale == 0.0 {
        return None;
    }
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| m[i][c].abs().total_cmp(&m[j][c].abs()))?;
        if m[p][c].abs() < 1e-11 * scale {
            return None;
        }
        m.swap(c, p);
        r.swap(c, p);
        for i in c + 1..n {
            let f = m[i][c] / m[c][c];
            if f != 0.0 {
                for k in c..n {
                    let v = m[c][k];
                    m[i][k] -= f * v;
                }
                r[i] -= f * r[c];
            }
        }
    }
    let mut x = vec![0.0; n];
    for c in (0..n).rev() {
        let s: f64 = (c + 1..n).map(|k| m[c][k] * x[k]).sum();
        x[c] = (r[c] - s) / m[c][c];
    }
    Some(x)
}

/// Determinant by elimination (used for the scaled Gram rank diagnostic).
pub fn det(mut m: Vec<Vec<f64>>) -> f64 {
    let n = m.len();
    let mut d = 1.0;
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| m[i][c].abs().total_cmp(&m[j][c].abs())).unwrap();
        if m[p][c] == 0.0 {
            return 0.0;
        }
        if p != c {
            m.swap(c, p);
            d = -d;
        }
        d *= m[c][c];
        for i in c + 1..n {
            let f = m[i][c] / m[c][c];
            for k in c..n {
                let v = m[c][k];
                m[i][k] -= f * v;
            }
        }
    }
    d
}

pub struct Sol {
    pub x: Vec<f64>,
    /// Sum of squared residuals |A x - b|^2.
    pub ss: f64,
}

/// Minimise |A x - b|^2 subject to x >= 0 and, optionally, sum of x over `sum_one` = 1.
/// `a` is row-major (m rows of n). Returns None when the equality cannot be met or n > 16.
///
/// The problem is convex, so its optimum is the best of the equality-constrained
/// least-squares solutions over all supports whose solution is non-negative.
// ponytail: enumerates all 2^n supports; exact and instant for n <= 16 unknowns
// (phases + load fractions). Swap in Lawson-Hanson active-set NNLS if n grows.
pub fn bounded_ls(a: &[Vec<f64>], b: &[f64], n: usize, sum_one: Option<&[usize]>) -> Option<Sol> {
    if n > 16 {
        return None; // callers name the limit in their message
    }
    let m = a.len();
    let mut g = vec![vec![0.0; n]; n];
    let mut c = vec![0.0; n];
    for r in 0..m {
        for i in 0..n {
            c[i] += a[r][i] * b[r];
            for j in 0..n {
                g[i][j] += a[r][i] * a[r][j];
            }
        }
    }
    let ss_of = |x: &[f64]| -> f64 {
        (0..m)
            .map(|r| {
                let e: f64 = (0..n).map(|i| a[r][i] * x[i]).sum::<f64>() - b[r];
                e * e
            })
            .sum()
    };
    let mut best: Option<Sol> = match sum_one {
        None => Some(Sol { x: vec![0.0; n], ss: ss_of(&vec![0.0; n]) }),
        Some(_) => None,
    };
    for mask in 1u32..(1u32 << n) {
        let s: Vec<usize> = (0..n).filter(|i| mask >> i & 1 == 1).collect();
        let k = s.len();
        let eq: Vec<f64> = match sum_one {
            Some(e) => s.iter().map(|i| if e.contains(i) { 1.0 } else { 0.0 }).collect(),
            None => vec![],
        };
        if sum_one.is_some() && eq.iter().all(|v| *v == 0.0) {
            continue;
        }
        let dim = k + sum_one.is_some() as usize;
        let mut mm = vec![vec![0.0; dim]; dim];
        let mut rr = vec![0.0; dim];
        for (p, &i) in s.iter().enumerate() {
            rr[p] = c[i];
            for (q, &j) in s.iter().enumerate() {
                mm[p][q] = g[i][j];
            }
            if sum_one.is_some() {
                mm[p][k] = eq[p];
                mm[k][p] = eq[p];
            }
        }
        if sum_one.is_some() {
            rr[k] = 1.0;
        }
        let Some(sol) = solve_lin(mm, rr) else { continue };
        if sol[..k].iter().any(|v| !v.is_finite() || *v < 0.0) {
            continue;
        }
        let mut x = vec![0.0; n];
        for (p, &i) in s.iter().enumerate() {
            x[i] = sol[p];
        }
        let ss = ss_of(&x);
        if best.as_ref().is_none_or(|b| ss < b.ss) {
            best = Some(Sol { x, ss });
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nonnegative_and_sum_one() {
        // Unconstrained optimum is (2, -1); the bounded optimum must sit on x1 = 0.
        let a = vec![vec![1.0, 1.0], vec![1.0, 2.0]];
        let b = [1.0, 0.0];
        let s = bounded_ls(&a, &b, 2, None).unwrap();
        assert!(s.x[1] == 0.0 && (s.x[0] - 0.5).abs() < 1e-12);
        let s = bounded_ls(&a, &b, 2, Some(&[0, 1])).unwrap();
        assert!((s.x[0] + s.x[1] - 1.0).abs() < 1e-12 && s.x[1] == 0.0);
        assert!(bounded_ls(&[vec![1.0; 17]], &[1.0], 17, None).is_none());
    }
}
