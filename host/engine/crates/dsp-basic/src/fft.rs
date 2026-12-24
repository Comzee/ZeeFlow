// SPDX-License-Identifier: MIT
//! A fast Fourier transform of real signals whose length is a power of two.
//!
//! The textbook way: a real signal of N samples is packed into N/2 complex ones, transformed with a radix-2 FFT, and the
//! two halves are separated afterwards. Real and imaginary parts live in separate arrays, which compilers turn into vector
//! code by themselves.

use std::f64::consts::PI;

/// A complex radix-2 FFT of a fixed length.
struct Complex {
    n: usize,
    reversed: Vec<u32>,
    /// cos and -sin for every stage, one stage after the other: 1, 2, 4 ... n/2 values.
    cos: Vec<f64>,
    sin: Vec<f64>,
}

impl Complex {
    fn new(n: usize) -> Complex {
        assert!(n.is_power_of_two() && n <= 1 << 31);
        let bits = n.trailing_zeros();
        let reversed = (0..n as u32).map(|i| if bits == 0 { 0 } else { i.reverse_bits() >> (32 - bits) }).collect();
        let (mut cos, mut sin) = (Vec::with_capacity(n), Vec::with_capacity(n));
        let mut half = 1;
        while half < n {
            for k in 0..half {
                let a = -PI * k as f64 / half as f64;
                cos.push(a.cos());
                sin.push(a.sin());
            }
            half *= 2;
        }
        Complex { n, reversed, cos, sin }
    }

    /// In place, unscaled. The inverse is the same call with `re` and `im` exchanged.
    fn forward(&self, re: &mut [f64], im: &mut [f64]) {
        let (re, im) = (&mut re[..self.n], &mut im[..self.n]);
        for (i, &r) in self.reversed.iter().enumerate() {
            let r = r as usize;
            if i < r {
                re.swap(i, r);
                im.swap(i, r);
            }
        }
        let mut half = 1;
        while half < self.n {
            let (wr, wi) = (&self.cos[half - 1..2 * half - 1], &self.sin[half - 1..2 * half - 1]);
            for (r, i) in re.chunks_exact_mut(2 * half).zip(im.chunks_exact_mut(2 * half)) {
                let (r0, r1) = r.split_at_mut(half);
                let (i0, i1) = i.split_at_mut(half);
                for k in 0..half {
                    let (tr, ti) = (r1[k] * wr[k] - i1[k] * wi[k], r1[k] * wi[k] + i1[k] * wr[k]);
                    (r1[k], i1[k]) = (r0[k] - tr, i0[k] - ti);
                    (r0[k], i0[k]) = (r0[k] + tr, i0[k] + ti);
                }
            }
            half *= 2;
        }
    }
}

/// The transform of `len` real samples: `len / 2 + 1` complex bins, from 0 Hz to half the sample rate.
pub struct RealFft {
    len: usize,
    half: Complex,
    /// cos and -sin of 2 pi k / len, for k up to len / 2.
    cos: Vec<f64>,
    sin: Vec<f64>,
}

impl RealFft {
    /// `len` is a power of two, 2 or more.
    pub fn new(len: usize) -> RealFft {
        assert!(len >= 2 && len.is_power_of_two());
        let angle = |k: usize| -2.0 * PI * k as f64 / len as f64;
        RealFft {
            len,
            half: Complex::new(len / 2),
            cos: (0..=len / 2).map(|k| angle(k).cos()).collect(),
            sin: (0..=len / 2).map(|k| angle(k).sin()).collect(),
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        false
    }
    /// `len / 2 + 1`.
    pub fn bins(&self) -> usize {
        self.len / 2 + 1
    }

    /// `signal` has `len` samples, `re` and `im` have `bins` values.
    pub fn forward(&self, signal: &[f64], re: &mut [f64], im: &mut [f64]) {
        let m = self.len / 2;
        for (k, pair) in signal[..self.len].chunks_exact(2).enumerate() {
            (re[k], im[k]) = (pair[0], pair[1]);
        }
        self.half.forward(&mut re[..m], &mut im[..m]);
        let (r0, i0) = (re[0], im[0]);
        (re[0], im[0]) = (r0 + i0, 0.0);
        (re[m], im[m]) = (r0 - i0, 0.0);
        for k in 1..=m / 2 {
            let j = m - k;
            // The transforms of the even and of the odd samples.
            let (er, ei) = (0.5 * (re[k] + re[j]), 0.5 * (im[k] - im[j]));
            let (or, oi) = (0.5 * (im[k] + im[j]), 0.5 * (re[j] - re[k]));
            let (tr, ti) = (or * self.cos[k] - oi * self.sin[k], or * self.sin[k] + oi * self.cos[k]);
            (re[k], im[k]) = (er + tr, ei + ti);
            (re[j], im[j]) = (er - tr, ti - ei);
        }
    }

    /// The signal of a spectrum, scaled so that `inverse(forward(x)) = x`. Uses `re` and `im` as working space.
    pub fn inverse(&self, re: &mut [f64], im: &mut [f64], signal: &mut [f64]) {
        let m = self.len / 2;
        let (r0, rm) = (re[0], re[m]);
        (re[0], im[0]) = (0.5 * (r0 + rm), 0.5 * (r0 - rm));
        for k in 1..=m / 2 {
            let j = m - k;
            let (er, ei) = (0.5 * (re[k] + re[j]), 0.5 * (im[k] - im[j]));
            let (dr, di) = (0.5 * (re[k] - re[j]), 0.5 * (im[k] + im[j]));
            // The forward step's rotation, undone.
            let (or, oi) = (dr * self.cos[k] + di * self.sin[k], di * self.cos[k] - dr * self.sin[k]);
            (re[k], im[k]) = (er - oi, ei + or);
            (re[j], im[j]) = (er + oi, or - ei);
        }
        self.half.forward(&mut im[..m], &mut re[..m]);
        let scale = 1.0 / m as f64;
        for (k, pair) in signal[..self.len].chunks_exact_mut(2).enumerate() {
            (pair[0], pair[1]) = (re[k] * scale, im[k] * scale);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(n: usize) -> Vec<f64> {
        let mut s = 1u64;
        (0..n)
            .map(|_| {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                (s >> 32) as f64 / 2f64.powi(31) - 1.0
            })
            .collect()
    }

    #[test]
    fn equals_the_definition() {
        for n in [2usize, 4, 8, 64] {
            let (x, f) = (noise(n), RealFft::new(n));
            let (mut re, mut im) = (vec![0.0; f.bins()], vec![0.0; f.bins()]);
            f.forward(&x, &mut re, &mut im);
            for k in 0..f.bins() {
                let (mut r, mut i) = (0.0, 0.0);
                for (t, v) in x.iter().enumerate() {
                    let a = -2.0 * PI * (k * t % n) as f64 / n as f64;
                    r += v * a.cos();
                    i += v * a.sin();
                }
                assert!((r - re[k]).abs() < 1e-12 && (i - im[k]).abs() < 1e-12, "length {n}, bin {k}: {r} {i}, got {} {}", re[k], im[k]);
            }
        }
    }

    #[test]
    fn there_and_back() {
        for n in [2usize, 4, 1024, 65536] {
            let (x, f) = (noise(n), RealFft::new(n));
            let (mut re, mut im, mut y) = (vec![0.0; f.bins()], vec![0.0; f.bins()], vec![0.0; n]);
            f.forward(&x, &mut re, &mut im);
            f.inverse(&mut re, &mut im, &mut y);
            assert!(x.iter().zip(&y).all(|(a, b)| (a - b).abs() < 1e-14), "length {n}");
        }
    }
}
