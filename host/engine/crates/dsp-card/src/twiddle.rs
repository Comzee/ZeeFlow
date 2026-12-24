// SPDX-License-Identifier: MIT
//! Accurate roots of unity. The accuracy of a long transform is the accuracy of this table.
// SOURCE: public | Frigo and Johnson, "FFT accuracy: comments", http://www.fftw.org/accuracy/comments.html

use realfft::num_complex::Complex;

/// e^(2πi·k/n), each part right to about 0.6 units in the last place.
///
/// The angle is folded into the first octant with whole numbers; what is lost when `2π·k/n` is rounded is put back
/// to first order.
// SOURCE: common | octant symmetry, and sin(a + e) = sin a + e·cos a
// SOURCE: own | error measured in this file's test against 40-digit values from design/reference.py
pub fn root(k: usize, n: usize) -> Complex<f64> {
    use std::f64::consts::PI;
    // SOURCE: common | the part of π that a 64-bit float leaves out
    const PI_REST: f64 = 1.224_646_799_147_353_2e-16;
    let k = k % n;
    let eighths = 8 * k / n;                                 // 0..8
    // Distance to the nearest multiple of a quarter turn, as d / n turns, d >= 0.
    let quarter = eighths.div_ceil(2);                       // 0..=4
    let (d, back) = if 4 * k >= quarter * n { (4 * k - quarter * n, false) } else { (quarter * n - 4 * k, true) };
    // angle = 2π·(d/4)/n = π·d/(2n)
    let (num, den) = (d as f64, 2.0 * n as f64);
    let t = num / den;
    let t_rest = -t.mul_add(den, -num) / den;
    let a = PI * t;
    let rest = PI.mul_add(t, -a) + PI_REST * t + PI * t_rest;
    let (s, c) = a.sin_cos();
    let (s, c) = (rest.mul_add(c, s), (-rest).mul_add(s, c));
    let s = if back { -s } else { s };
    match quarter % 4 {
        0 => Complex::new(c, s),
        1 => Complex::new(-s, c),
        2 => Complex::new(-c, -s),
        _ => Complex::new(s, -c),
    }
}

/// `root(k, 2n)` for k in 0..n: the inverse transform's twiddles.
pub fn natural_table(n: usize) -> Vec<Complex<f64>> { (0..n).map(|k| root(k, 2 * n)).collect() }

/// The forward transform's twiddles, `e^(−πi·θ)` with θ the binary fraction made of g's bits read backwards.
// SOURCE: own | docs/dsp/graphics-card-notes.md "Why nothing has to be sorted"
pub fn node_table(n: usize) -> Vec<Complex<f64>> {
    let bits = n.trailing_zeros() - 1;
    (0..n / 2).map(|g| root(reverse(g, bits), n).conj()).collect()
}

/// The lowest `bits` bits of `v` in opposite order.
pub fn reverse(v: usize, bits: u32) -> usize { if bits == 0 { 0 } else { v.reverse_bits() >> (usize::BITS - bits) } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roots_match_high_precision() {
        // (k, n, cos, sin): 40-digit values from design/reference.py, rounded once.
        for line in include_str!("../tests/data/roots.txt").lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            let (k, n) = (f[0].parse().unwrap(), f[1].parse().unwrap());
            let (c, s): (f64, f64) = (f[2].parse().unwrap(), f[3].parse().unwrap());
            let w = root(k, n);
            for (got, want) in [(w.re, c), (w.im, s)] {
                assert!((got - want).abs() <= f64::EPSILON * want.abs().max(1e-300), "root({k}, {n}): {got:e} {want:e}");
            }
        }
    }

    #[test]
    fn quarter_turns_are_exact() {
        for n in [4, 8, 1 << 20] {
            let q = n / 4;
            assert_eq!([root(0, n), root(q, n), root(2 * q, n), root(3 * q, n)].map(|w| (w.re, w.im)), [(1., 0.), (0., 1.), (-1., 0.), (0., -1.)]);
        }
    }
}
