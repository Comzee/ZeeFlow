// SPDX-License-Identifier: MIT
//! Helpers shared by the tests.
#![allow(dead_code)]
use num_complex::Complex64 as C;
use std::f64::consts::TAU;

/// Repeatable random numbers, even over -1 to 1.
pub struct Noise(pub u64);
impl Noise {
    pub fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }
    pub fn vec(&mut self, n: usize) -> Vec<f64> {
        (0..n).map(|_| self.next()).collect()
    }
}

pub fn db(x: f64) -> f64 {
    20.0 * x.max(1e-300).log10()
}
pub fn rms_db(x: impl IntoIterator<Item = f64>) -> f64 {
    let (n, s) = x.into_iter().fold((0.0, 0.0), |(n, s), v| (n + 1.0, s + v * v));
    10.0 * (s / n + 1e-60).log10()
}
/// Frequencies evenly spaced on a log scale.
pub fn sweep(from: f64, to: f64, n: usize) -> impl Iterator<Item = f64> {
    (0..n).map(move |i| from * (to / from).powf(i as f64 / (n - 1) as f64))
}
/// Spectrum of `x` at one frequency, time zero at index `zero`.
pub fn dft(x: &[f64], zero: usize, w: f64) -> C {
    x.iter().enumerate().map(|(i, v)| C::from_polar(*v, -w * (i as f64 - zero as f64))).sum()
}
pub fn omega(f: f64, rate: u32) -> f64 {
    TAU * f / rate as f64
}

/// A number as the unevaluated sum of two doubles: about 32 digits, to judge the running code.
#[derive(Clone, Copy)]
pub struct Dd(pub f64, pub f64);
impl From<f64> for Dd {
    fn from(x: f64) -> Dd {
        Dd(x, 0.0)
    }
}
impl std::ops::Add for Dd {
    type Output = Dd;
    fn add(self, o: Dd) -> Dd {
        let s = self.0 + o.0;
        let b = s - self.0;
        let e = (self.0 - (s - b)) + (o.0 - b) + self.1 + o.1;
        let r = s + e;
        Dd(r, e - (r - s))
    }
}
impl std::ops::Neg for Dd {
    type Output = Dd;
    fn neg(self) -> Dd {
        Dd(-self.0, -self.1)
    }
}
impl std::ops::Mul for Dd {
    type Output = Dd;
    fn mul(self, o: Dd) -> Dd {
        let p = self.0 * o.0;
        let e = self.0.mul_add(o.0, -p) + self.0 * o.1 + self.1 * o.0;
        let r = p + e;
        Dd(r, e - (r - p))
    }
}
