// SPDX-License-Identifier: MIT
//! Fourier transforms for the design routines. They use the scalar transform on purpose: it does not depend on the
//! processor's vector units, so a design comes out the same, bit for bit, on every run.

use num_complex::Complex64 as C;
use rustfft::FftPlannerScalar;
use std::f64::consts::TAU;

/// Bins 0 ..= n/2 of the spectrum of `x`, padded with zeros to `n`.
pub fn forward(x: &[f64], n: usize) -> Vec<C> {
    let mut v: Vec<C> = x.iter().take(n).map(|x| C::new(*x, 0.0)).collect();
    v.resize(n, C::new(0.0, 0.0));
    FftPlannerScalar::new().plan_fft_forward(n).process(&mut v);
    v.truncate(n / 2 + 1);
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
