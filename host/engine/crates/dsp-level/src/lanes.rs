// SPDX-License-Identifier: MIT
//! Sums and maxima eight lanes wide: the compiler may not reorder floating-point work by itself.

const LANES: usize = 8;

/// Both slices of one length.
#[inline]
pub fn dot(a: &[f64], b: &[f64]) -> f64 {
    let (a8, b8) = (a.chunks_exact(LANES), b.chunks_exact(LANES));
    let rest: f64 = a8.remainder().iter().zip(b8.remainder()).map(|(a, b)| a * b).sum();
    let mut sums = [0.0; LANES];
    for (a, b) in a8.zip(b8) {
        for i in 0..LANES { sums[i] += a[i] * b[i]; }
    }
    sums.iter().sum::<f64>() + rest
}

/// Largest magnitude, 0 for an empty slice.
#[inline]
pub fn largest(x: &[f64]) -> f64 {
    let max = |a: f64, b: f64| if a > b { a } else { b };
    let chunks = x.chunks_exact(LANES);
    let rest = chunks.remainder().iter().fold(0.0, |a, b| max(a, b.abs()));
    let mut tops = [0.0; LANES];
    for c in chunks {
        for i in 0..LANES { tops[i] = max(tops[i], c[i].abs()); }
    }
    tops.iter().fold(rest, |a, &b| max(a, b))
}
