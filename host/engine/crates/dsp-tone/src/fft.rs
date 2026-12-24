// SPDX-License-Identifier: MIT
//! Fourier transforms for the design routines. They use the scalar transform on purpose: it does not depend on the
//! processor's vector units, so a design comes out the same, bit for bit, on every run.

use num_complex::Complex64 as C;
use rustfft::FftPlannerScalar;
use std::f64::consts::TAU;

/// Bins 0 ..= n/2 of the spectrum of `x`, padded with zeros to an even `n`.
// SOURCE: common | the transform of a real sequence from a complex one of half the length, which holds the even samples as real
// and the odd ones as imaginary parts: half the memory, which counts with millions of taps
pub fn forward(x: &[f64], n: usize) -> Vec<C> {
    let half = n / 2;
    let at = |i: usize| x.get(i).copied().unwrap_or(0.0);
    let mut v = Vec::with_capacity(half + 1);
    v.extend((0..half).map(|i| C::new(at(2 * i), at(2 * i + 1))));
    FftPlannerScalar::new().plan_fft_forward(half).process(&mut v);
    v.push(v[0]);
    for k in 0..=half / 2 {
        let (a, b) = (v[k], v[half - k].conj());
        let (even, odd) = (0.5 * (a + b), C::from_polar(0.5, -bin(k, n)) * C::new(0.0, -1.0) * (a - b));
        v[k] = even + odd;
        v[half - k] = (even - odd).conj();
    }
    v
}

/// The real sequence of length `n` that has these bins 0 ..= n/2.
pub fn inverse(half: Vec<C>, n: usize) -> Vec<f64> {
    let mut v = half;
    v.resize(n, C::new(0.0, 0.0));
    v[0].im = 0.0;
    if n % 2 == 0 {
        v[n / 2].im = 0.0;
    }
    for k in 1..n.div_ceil(2) {
        v[n - k] = v[k].conj();
    }
    FftPlannerScalar::new().plan_fft_inverse(n).process(&mut v);
    v.into_iter().map(|c| c.re / n as f64).collect()
}

/// Angular frequency of bin `k`, radians per sample.
pub fn bin(k: usize, n: usize) -> f64 {
    TAU * k as f64 / n as f64
}
