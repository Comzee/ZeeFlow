// SPDX-License-Identifier: MIT
//! Small dense matrices, row by row in a slice: what the search for resonances and the solver need, and no more.

use num_complex::Complex64 as C;

/// Solves the symmetric positive definite system `a` x = `b`. `None` if it is not positive definite.
// SOURCE: common | Cholesky's factorisation
pub fn solve_positive(a: &mut [f64], b: &mut [f64]) -> Option<()> {
    let n = b.len();
    for j in 0..n {
        let d = a[j * n + j] - a[j * n..j * n + j].iter().map(|x| x * x).sum::<f64>();
        if !(d > 0.0 && d.is_finite()) {
            return None;
        }
        let d = d.sqrt();
        a[j * n + j] = d;
        for i in j + 1..n {
            let (upper, lower) = a.split_at_mut(i * n);
            let dot: f64 = lower[..j].iter().zip(&upper[j * n..j * n + j]).map(|(x, y)| x * y).sum();
            lower[j] = (lower[j] - dot) / d;
        }
        b[j] = (b[j] - a[j * n..j * n + j].iter().zip(&*b).map(|(x, y)| x * y).sum::<f64>()) / d;
    }
    for j in (0..n).rev() {
        b[j] = (b[j] - (j + 1..n).map(|i| a[i * n + j] * b[i]).sum::<f64>()) / a[j * n + j];
    }
    Some(())
}

/// Least squares: the `cols` columns of `a` (row by row) times x come as near to each of the `rhs` columns of `b` as they can.
/// A trace of the diagonal is added, so that columns that nearly agree share what they explain. Returns x, `cols` by `rhs`.
pub fn least_squares(a: &[C], b: &[C], cols: usize, rhs: usize) -> Vec<C> {
    let rows = a.len() / cols;
    let mut m = vec![C::default(); cols * cols];
    let mut y = vec![C::default(); cols * rhs];
    for r in 0..rows {
        for i in 0..cols {
            let c = a[r * cols + i].conj();
            (0..cols).for_each(|j| m[i * cols + j] += c * a[r * cols + j]);
            (0..rhs).for_each(|j| y[i * rhs + j] += c * b[r * rhs + j]);
        }
    }
    let ridge = 1e-10 * (0..cols).map(|i| m[i * cols + i].re).sum::<f64>().max(1e-300);
    (0..cols).for_each(|i| m[i * cols + i] += ridge);
    // SOURCE: common | Gaussian elimination with row pivots
    for k in 0..cols {
        let p = (k..cols).max_by(|x, y| m[x * cols + k].norm_sqr().total_cmp(&m[y * cols + k].norm_sqr())).unwrap_or(k);
        (0..cols).for_each(|j| m.swap(k * cols + j, p * cols + j));
        (0..rhs).for_each(|j| y.swap(k * rhs + j, p * rhs + j));
        let d = m[k * cols + k];
        for i in 0..cols {
            if i != k && d.norm_sqr() > 0.0 {
                let f = m[i * cols + k] / d;
                (k..cols).for_each(|j| m[i * cols + j] = m[i * cols + j] - f * m[k * cols + j]);
                (0..rhs).for_each(|j| y[i * rhs + j] = y[i * rhs + j] - f * y[k * rhs + j]);
            }
        }
    }
    for k in 0..cols {
        let d = m[k * cols + k];
        (0..rhs).for_each(|j| y[k * rhs + j] = if d.norm_sqr() > 0.0 { y[k * rhs + j] / d } else { C::default() });
    }
    y
}

/// Eigenvalues, largest first, and eigenvectors (as rows) of a Hermitian matrix.
// SOURCE: common | Jacobi's rotations, for complex matrices
pub fn hermitian(mut a: Vec<C>, n: usize) -> (Vec<f64>, Vec<Vec<C>>) {
    let mut v: Vec<C> = (0..n * n).map(|i| C::new(if i % (n + 1) == 0 { 1.0 } else { 0.0 }, 0.0)).collect();
    let size: f64 = a.iter().map(|x| x.norm_sqr()).sum();
    for _ in 0..60 {
        let off: f64 = (0..n).flat_map(|i| (0..n).map(move |j| (i, j))).filter(|(i, j)| i != j).map(|(i, j)| a[i * n + j].norm_sqr()).sum();
        if off <= 1e-30 * size {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                let x = a[p * n + q];
                if x.norm_sqr() <= 1e-36 * size {
                    continue;
                }
                let turn = x / x.norm();
                let theta = (a[q * n + q].re - a[p * n + p].re) / (2.0 * x.norm());
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = turn * (t * c);
                // Columns p and q, then rows p and q, then the vectors.
                for k in 0..n {
                    let (x, y) = (a[k * n + p], a[k * n + q]);
                    (a[k * n + p], a[k * n + q]) = (x * c - y * s.conj(), x * s + y * c);
                }
                for k in 0..n {
                    let (x, y) = (a[p * n + k], a[q * n + k]);
                    (a[p * n + k], a[q * n + k]) = (x * c - y * s, x * s.conj() + y * c);
                    let (x, y) = (v[k * n + p], v[k * n + q]);
                    (v[k * n + p], v[k * n + q]) = (x * c - y * s.conj(), x * s + y * c);
                }
            }
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|x, y| a[y * n + y].re.total_cmp(&a[x * n + x].re));
    (order.iter().map(|i| a[i * n + i].re).collect(), order.iter().map(|i| (0..n).map(|k| v[k * n + i]).collect()).collect())
}

/// Eigenvalues of any small complex matrix.
// SOURCE: common | the QR algorithm with Wilkinson's shift; factors by Gram and Schmidt's method
pub fn eigenvalues(mut a: Vec<C>, mut n: usize) -> Vec<C> {
    let mut out = Vec::with_capacity(n);
    let mut rounds = 0;
    while n > 0 {
        let last: f64 = (0..n - 1).map(|j| a[(n - 1) * n + j].norm()).sum();
        let size: f64 = a.iter().map(|x| x.norm()).sum::<f64>().max(1e-300);
        if n == 1 || last <= 1e-14 * size || rounds > 500 {
            out.push(a[n * n - 1]);
            let small: Vec<C> = (0..n - 1).flat_map(|i| a[i * n..i * n + n - 1].to_vec()).collect();
            (a, n, rounds) = (small, n - 1, 0);
            continue;
        }
        rounds += 1;
        let (p, q, r, s) = (a[(n - 2) * n + n - 2], a[(n - 2) * n + n - 1], a[(n - 1) * n + n - 2], a[(n - 1) * n + n - 1]);
        let (half, root) = ((p + s) * 0.5, ((p - s) * (p - s) * 0.25 + q * r).sqrt());
        let mut shift = if (half + root - s).norm() < (half - root - s).norm() { half + root } else { half - root };
        if rounds % 11 == 10 {
            shift += last; // an exception, should it turn in circles
        }
        (0..n).for_each(|i| a[i * n + i] -= shift);
        let (mut qs, mut rs) = (vec![vec![C::default(); n]; n], vec![C::default(); n * n]);
        for j in 0..n {
            let mut col: Vec<C> = (0..n).map(|i| a[i * n + j]).collect();
            for _ in 0..2 {
                for (k, done) in qs.iter().enumerate().take(j) {
                    let d: C = done.iter().zip(&col).map(|(x, y)| x.conj() * y).sum();
                    rs[k * n + j] += d;
                    col.iter_mut().zip(done).for_each(|(c, x)| *c -= d * x);
                }
            }
            let norm = col.iter().map(|x| x.norm_sqr()).sum::<f64>().sqrt();
            rs[j * n + j] = C::new(norm, 0.0);
            if norm > 1e-300 {
                qs[j] = col.into_iter().map(|x| x / norm).collect();
            }
        }
        for i in 0..n {
            for j in 0..n {
                a[i * n + j] = (i..n).map(|k| rs[i * n + k] * qs[j][k]).sum::<C>() + if i == j { shift } else { C::default() };
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_matrices_of_known_answers() {
        // A matrix made from its eigenvalues 0.9 e^{0.3 i}, 0.7, -0.5 i and a skewed basis.
        let l = [C::from_polar(0.9, 0.3), C::new(0.7, 0.0), C::new(0.0, -0.5)];
        let p = [[1.0, 0.4, 0.2], [0.1, 1.0, -0.3], [0.5, 0.2, 1.0]].map(|r| r.map(|x| C::new(x, 0.1 * x * x)));
        let id: Vec<C> = (0..9).map(|i| C::new((i % 4 == 0) as u8 as f64, 0.0)).collect();
        let flat: Vec<C> = p.concat();
        let inv = least_squares(&flat, &id, 3, 3);
        let mut a = vec![C::default(); 9];
        for i in 0..3 {
            for j in 0..3 {
                a[i * 3 + j] = (0..3).map(|k| p[i][k] * l[k] * inv[k * 3 + j]).sum();
            }
        }
        let got = eigenvalues(a.clone(), 3);
        for want in l {
            assert!(got.iter().any(|g| (g - want).norm() < 1e-7), "{got:?} lacks {want}");
        }
        // a a^H is Hermitian; its vectors give it back.
        let h: Vec<C> = (0..9).map(|i| (0..3).map(|k| a[i / 3 * 3 + k] * a[i % 3 * 3 + k].conj()).sum()).collect();
        let (values, vectors) = hermitian(h.clone(), 3);
        assert!(values.windows(2).all(|w| w[0] >= w[1]));
        for i in 0..9 {
            let back: C = (0..3).map(|k| vectors[k][i / 3] * values[k] * vectors[k][i % 3].conj()).sum();
            assert!((back - h[i]).norm() < 1e-12);
        }
        let mut m = vec![4.0, 1.0, 1.0, 3.0];
        let mut b = vec![1.0, 2.0];
        solve_positive(&mut m, &mut b).unwrap();
        assert!((b[0] - 1.0 / 11.0).abs() < 1e-15 && (b[1] - 7.0 / 11.0).abs() < 1e-15);
        assert!(solve_positive(&mut [1.0, 2.0, 2.0, 1.0], &mut [1.0, 1.0]).is_none());
    }
}
