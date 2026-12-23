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
/// The problem is convex: a non-negative solution on some support, with no gain from any phase outside it,
/// is the optimum. The active-set method goes there in a few steps; where it does not arrive or the optimum is
/// not the only one (phases that cannot be told apart), every support is tried and the best solution kept.
pub fn bounded_ls(a: &[Vec<f64>], b: &[f64], n: usize, sum_one: Option<&[usize]>) -> Option<Sol> {
    if n > 16 {
        return None; // callers name the limit in their message
    }
    let p = Problem::new(a, b, n, sum_one);
    p.active_set().or_else(|| p.every_support())
}

struct Problem<'a> {
    a: &'a [Vec<f64>],
    b: &'a [f64],
    n: usize,
    /// Normal equations: A'A and A'b.
    g: Vec<Vec<f64>>,
    c: Vec<f64>,
    /// 1 for the unknowns whose sum is 1.
    eq: Option<Vec<f64>>,
}

impl<'a> Problem<'a> {
    fn new(a: &'a [Vec<f64>], b: &'a [f64], n: usize, sum_one: Option<&[usize]>) -> Self {
        let g = (0..n).map(|i| (0..n).map(|j| a.iter().map(|r| r[i] * r[j]).sum()).collect()).collect();
        let c = (0..n).map(|i| a.iter().zip(b).map(|(r, t)| r[i] * t).sum()).collect();
        let eq = sum_one.map(|e| (0..n).map(|i| e.contains(&i) as u8 as f64).collect());
        Problem { a, b, n, g, c, eq }
    }

    /// Least squares with only the unknowns in `s` free (they may come out negative), and the multiplier of the sum.
    fn on(&self, s: &[usize]) -> Option<(Vec<f64>, f64)> {
        let mut mm: Vec<Vec<f64>> = s.iter().map(|&i| s.iter().map(|&j| self.g[i][j]).collect()).collect();
        let mut rr: Vec<f64> = s.iter().map(|&i| self.c[i]).collect();
        if let Some(eq) = &self.eq {
            if s.iter().all(|&i| eq[i] == 0.0) {
                return None;
            }
            for (row, &i) in mm.iter_mut().zip(s) {
                row.push(eq[i]);
            }
            mm.push(s.iter().map(|&i| eq[i]).chain([0.0]).collect());
            rr.push(1.0);
        }
        let sol = if rr.is_empty() { vec![] } else { solve_lin(mm, rr)? };
        let mut x = vec![0.0; self.n];
        for (&i, v) in s.iter().zip(&sol) {
            x[i] = *v;
        }
        sol.iter().all(|v| v.is_finite()).then(|| (x, sol.get(s.len()).copied().unwrap_or(0.0)))
    }

    fn sol(&self, x: Vec<f64>) -> Sol {
        let ss = self.a.iter().zip(self.b).map(|(r, t)| (r.iter().zip(&x).map(|(v, x)| v * x).sum::<f64>() - t).powi(2)).sum();
        Sol { x, ss }
    }

    /// All unknowns at once when that comes out non-negative; otherwise Lawson and Hanson (1974): one unknown
    /// enters at a time, where the sum of squares falls fastest, and one that would turn negative leaves at zero.
    fn active_set(&self) -> Option<Sol> {
        if let Some((x, _)) = self.on(&(0..self.n).collect::<Vec<_>>()).filter(|(x, _)| x.iter().all(|v| *v >= 0.0)) {
            return Some(self.sol(x));
        }
        let size = self.g.iter().flatten().chain(&self.c).fold(0.0f64, |m, v| m.max(v.abs()));
        let mut x = vec![0.0; self.n];
        let (mut s, mut dependent) = (vec![], vec![]);
        if let Some(eq) = &self.eq {
            s.push(eq.iter().position(|v| *v == 1.0)?);
            x[s[0]] = 1.0;
        }
        for _ in 0..6 * self.n {
            let Some((z, l)) = self.on(&s) else {
                dependent.push(s.pop()?); // a mixture of the others: it adds nothing
                continue;
            };
            // As far towards the new solution as every unknown stays non-negative.
            let stop = s.iter().filter(|&&i| z[i] < 0.0).map(|&i| (x[i] / (x[i] - z[i]), i)).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((t, out)) = stop {
                x.iter_mut().zip(&z).for_each(|(x, z)| *x += t * (z - *x));
                x[out] = 0.0;
                s.retain(|&i| i != out);
                continue;
            }
            x = z;
            // Slope of the sum of squares along each unknown outside: a negative one would lower it.
            let slope = |i: usize| (0..self.n).map(|j| self.g[i][j] * x[j]).sum::<f64>() - self.c[i] + l * self.eq.as_ref().map_or(0.0, |e| e[i]);
            match (0..self.n).filter(|i| !s.contains(i) && !dependent.contains(i)).map(|i| (slope(i), i)).min_by(|a, b| a.0.total_cmp(&b.0)) {
                Some((d, i)) if d < -1e-12 * size => s.push(i),
                // Other mixtures fit as well: the full search names one of them, the same in every version, where it is quick.
                _ if self.n <= 10 && (!dependent.is_empty() || (0..self.n).any(|i| !s.contains(&i) && slope(i) < 1e-10 * size)) => return None,
                _ => return Some(self.sol(x)),
            }
        }
        None
    }

    fn every_support(&self) -> Option<Sol> {
        let mut best: Option<Sol> = None;
        for mask in 0u32..1 << self.n {
            let s: Vec<usize> = (0..self.n).filter(|i| mask >> i & 1 == 1).collect();
            let Some((x, _)) = self.on(&s).filter(|(x, _)| x.iter().all(|v| *v >= 0.0)) else { continue };
            let t = self.sol(x);
            if best.as_ref().is_none_or(|b| t.ss < b.ss) {
                best = Some(t);
            }
        }
        best
    }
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

    /// The active set gives what the search over every support gives, with and without the sum, for phases that
    /// leave at zero as well; and it is the one that runs.
    #[test]
    fn the_active_set_finds_the_optimum_of_the_full_search() {
        let mut rng = crate::mc::Rng(7);
        let (mut found, mut at_zero) = (0, 0);
        for k in 0..600 {
            let n: usize = 1 + k % 8;
            let a: Vec<Vec<f64>> = (0..11).map(|_| (0..n).map(|_| (60.0 * rng.uniform() - 15.0).max(0.0)).collect()).collect();
            let b: Vec<f64> = a.iter().map(|r| r.iter().enumerate().map(|(j, v)| v * if j % 3 == 1 { -0.1 } else { 1.0 / n as f64 }).sum::<f64>() + rng.normal()).collect();
            let eq: Vec<usize> = (0..n.div_ceil(2)).collect();
            for sum_one in [None, Some(&eq[..])] {
                let p = Problem::new(&a, &b, n, sum_one);
                let Some(full) = p.every_support() else { continue };
                at_zero += full.x.contains(&0.0) as u32;
                if let Some(s) = p.active_set() {
                    found += 1;
                    assert!((s.ss - full.ss).abs() < 1e-7 * (1.0 + full.ss), "{k}: {} {}", s.ss, full.ss);
                    assert!(s.x.iter().zip(&full.x).all(|(u, v)| *u >= 0.0 && (u - v).abs() < 1e-6), "{k}: {:?} {:?}", s.x, full.x);
                }
            }
        }
        assert!(found > 1000 && at_zero > 300, "{found} {at_zero}");
    }
}
