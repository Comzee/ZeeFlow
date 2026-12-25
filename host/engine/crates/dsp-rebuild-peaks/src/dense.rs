// SPDX-License-Identifier: MIT
//! Small dense systems. The wide path uses the same operations in the same order without fused ones: every processor gives the same bits.

/// Inverse of a symmetric positive matrix of `l` rows (its lower half is used and lost) by Cholesky factors.
/// SOURCE: common | Cholesky factorisation; row oriented, so that every inner product runs over contiguous memory
pub fn invert(mat: &mut [f64], tri: &mut [f64], inv: &mut [f64], l: usize) -> bool {
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        #[target_feature(enable = "avx2")]
        unsafe fn wide(mat: &mut [f64], tri: &mut [f64], inv: &mut [f64], l: usize) -> bool {
            invert_plain(mat, tri, inv, l)
        }
        // SAFETY: the processor has AVX2, asked just above.
        return unsafe { wide(mat, tri, inv, l) };
    }
    invert_plain(mat, tri, inv, l)
}

#[inline(always)]
fn invert_plain(mat: &mut [f64], tri: &mut [f64], inv: &mut [f64], l: usize) -> bool {
    for i in 0..l {
        let (done, rest) = mat.split_at_mut(i * l);
        let row = &mut rest[..l];
        for j in 0..i {
            let up = &done[j * l..j * l + j + 1];
            row[j] = (row[j] - dot(&row[..j], &up[..j])) / up[j];
        }
        let s = row[i] - dot(&row[..i], &row[..i]);
        if !(s > 0.0) || !s.is_finite() { return false }
        row[i] = s.sqrt();
    }
    // rows of tri: columns of the factor's inverse, so tri[c][r] = (L^-1)[r][c]
    // by rows of L^-1: row r = -(1/L_rr) sum L_rk row_k
    for r in 0..l {
        let (done, rest) = tri.split_at_mut(r * l);
        let row = &mut rest[..l];
        row.fill(0.0);
        for k in 0..r {
            let f = mat[r * l + k];
            for (x, y) in row[..=k].iter_mut().zip(&done[k * l..k * l + k + 1]) { *x -= f * y }
        }
        let d = 1.0 / mat[r * l + r];
        row[..r].iter_mut().for_each(|x| *x *= d);
        row[r] = d;
    }
    inv[..l * l].fill(0.0);
    for r in 0..l {
        for i in 0..=r {
            let f = tri[r * l + i];
            for (x, y) in inv[i * l..i * l + i + 1].iter_mut().zip(&tri[r * l..r * l + i + 1]) { *x += f * y }
        }
    }
    for i in 0..l {
        for j in 0..i { inv[j * l + i] = inv[i * l + j] }
    }
    true
}

/// SOURCE: common | loop unrolling, as in dsp-source-care
#[inline(always)]
pub fn dot(a: &[f64], b: &[f64]) -> f64 {
    let mut lanes = [0.0; 8];
    let (ca, cb) = (a.chunks_exact(8), b.chunks_exact(8));
    let tail: f64 = ca.remainder().iter().zip(cb.remainder()).map(|(x, y)| x * y).sum();
    for (x, y) in ca.zip(cb) {
        for i in 0..8 { lanes[i] += x[i] * y[i] }
    }
    lanes.iter().sum::<f64>() + tail
}

/// Solves a small symmetric positive system, lower half given. SOURCE: common | Cholesky factorisation
pub fn solve<const M: usize>(g: &mut [[f64; M]; M], b: &[f64; M]) -> Option<[f64; M]> {
    let mut x = *b;
    for i in 0..M {
        for j in 0..=i {
            let s = g[i][j] - (0..j).map(|k| g[i][k] * g[j][k]).sum::<f64>();
            if i == j {
                if !(s > 0.0) || !s.is_finite() { return None }
                g[i][i] = s.sqrt();
            } else {
                g[i][j] = s / g[j][j];
            }
        }
        x[i] = (x[i] - (0..i).map(|k| g[i][k] * x[k]).sum::<f64>()) / g[i][i];
    }
    for i in (0..M).rev() {
        x[i] = (x[i] - (i + 1..M).map(|k| g[k][i] * x[k]).sum::<f64>()) / g[i][i];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// Adds R R' + S S' to the lower half of `g`, and -R r to `b`: `rows` holds the rows R and r after them, `width` long, `more` the rows S.
pub fn normal<const J: usize>(rows: &[f64], width: usize, more: &[f64], length: usize, g: &mut [[f64; J]; J], b: &mut [f64; J]) {
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        #[target_feature(enable = "avx2")]
        unsafe fn wide<const J: usize>(rows: &[f64], width: usize, more: &[f64], length: usize, g: &mut [[f64; J]; J], b: &mut [f64; J]) {
            normal_plain(rows, width, more, length, g, b)
        }
        // SAFETY: the processor has AVX2, asked just above.
        return unsafe { wide(rows, width, more, length, g, b) };
    }
    normal_plain(rows, width, more, length, g, b)
}

#[inline(always)]
fn normal_plain<const J: usize>(rows: &[f64], width: usize, more: &[f64], length: usize, g: &mut [[f64; J]; J], b: &mut [f64; J]) {
    let (row, side) = (|j: usize| &rows[j * width..(j + 1) * width], |j: usize| &more[j * length..(j + 1) * length]);
    for i in 0..J {
        for j in 0..=i { g[i][j] += dot(row(i), row(j)) + dot(side(i), side(j)) }
        b[i] -= dot(row(i), row(J));
    }
}
