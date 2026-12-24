// SPDX-License-Identifier: MIT
//! Analogue low-pass prototypes for the recursive filters.
// SOURCE: common | elliptic (Cauer) and inverse Chebyshev filter design; elliptic functions by Landen's transformation, as in S. J. Orfanidis, "Lecture Notes on Elliptic Filter Design"

use rustfft::num_complex::Complex;
use std::f64::consts::{FRAC_PI_2, PI};

type C = Complex<f64>;

/// Zeros (on the imaginary axis) and poles in the upper half plane; each stands for itself and its conjugate.
/// The gain at DC is 1.
pub struct Prototype {
    pub zeros: Vec<C>,
    pub poles: Vec<C>,
    /// Stopband depth in dB.
    pub attenuation: f64,
}

/// Elliptic low-pass: passband to `pass` with `ripple` dB, stopband from `stop` with whatever depth `order` gives.
pub fn elliptic(order: usize, pass: f64, stop: f64, ripple: f64) -> Prototype {
    assert!(order.is_multiple_of(2) && 0.0 < pass && pass < stop && ripple > 0.0);
    let n = order as f64;
    let k = pass / stop;
    let k1 = degree(n, k);
    let ep = ((ripple / 10.0 * 10f64.ln()).exp_m1()).sqrt();
    let attenuation = 10.0 * (1.0 + (ep / k1).powi(2)).log10();
    let v0 = C::new(0.0, inverse_sn(1.0 / ep, k1) / n);
    let steps = landen(k);
    let (mut zeros, mut poles) = (Vec::new(), Vec::new());
    for i in 0..order / 2 {
        let u = C::new((2 * i + 1) as f64 / n, 0.0);
        zeros.push(C::new(0.0, stop) / cd(u, &steps));
        poles.push(C::i() * pass * cd(u - v0, &steps));
    }
    poles.iter_mut().for_each(|p| p.im = p.im.abs());
    Prototype { zeros, poles, attenuation }
}

/// Inverse Chebyshev low-pass: no passband ripple, -3 dB at `half_power`, stopband from `stop`.
pub fn inverse_chebyshev(order: usize, half_power: f64, stop: f64) -> Prototype {
    assert!(order.is_multiple_of(2) && 0.0 < half_power && half_power < stop);
    let n = order as f64;
    // Depth 1 / es at the stop edge; at `half_power` the loss is 3.01 dB.
    let es = (n * (stop / half_power).acosh()).cosh();
    let (sinh, cosh) = ((es.asinh() / n).sinh(), (es.asinh() / n).cosh());
    let (mut zeros, mut poles) = (Vec::new(), Vec::new());
    for i in 0..order / 2 {
        let angle = (2 * i + 1) as f64 * PI / (2.0 * n);
        zeros.push(C::new(0.0, stop / angle.cos()));
        poles.push(stop / C::new(-sinh * angle.sin(), -cosh * angle.cos()));
    }
    Prototype { zeros, poles, attenuation: 10.0 * (1.0 + es * es).log10() }
}

/// The modulus k1 that an elliptic filter of order `n` reaches from selectivity `k`, by nomes: q1 = q^n.
fn degree(n: f64, k: f64) -> f64 {
    let nome = |k: f64| (-PI * quarter_period((1.0 - k * k).sqrt()) / quarter_period(k)).exp();
    let q1 = nome(k).powf(n);
    let mut k1 = 4.0 * q1.sqrt();
    let mut q = q1;
    // Each round squares the error away; 40 are far more than 64 bits can show.
    for m in 1..40 {
        k1 *= ((1.0 + q1.powi(2 * m)) / (1.0 + q)).powi(4);
        q *= q1 * q1;
    }
    k1
}

/// Solves sn(j r K, k) = j y for r.
fn inverse_sn(mut y: f64, k: f64) -> f64 {
    let mut before = k;
    for v in landen(k) {
        y *= 2.0 / ((1.0 + v) * (1.0 + (1.0 + (y * before).powi(2)).sqrt()));
        before = v;
    }
    y.asinh() / FRAC_PI_2
}

/// Complete elliptic integral of the first kind by the arithmetic-geometric mean.
fn quarter_period(k: f64) -> f64 {
    let (mut a, mut b) = (1.0, ((1.0 - k) * (1.0 + k)).sqrt());
    // Converges quadratically; ten rounds are plenty for any k < 1 - 1e-16.
    for _ in 0..10 {
        (a, b) = ((a + b) / 2.0, (a * b).sqrt());
    }
    FRAC_PI_2 / a
}

/// Falling sequence of moduli of Landen's transformation, until they no longer change a 64-bit result.
fn landen(mut k: f64) -> Vec<f64> {
    let mut steps = Vec::new();
    while k > 1e-17 {
        k = (k / (1.0 + ((1.0 - k) * (1.0 + k)).sqrt())).powi(2);
        steps.push(k);
    }
    steps
}

/// Jacobi's cd(u K, k), with u in units of the quarter period.
fn cd(u: C, steps: &[f64]) -> C {
    steps.iter().rev().fold((u * FRAC_PI_2).cos(), |w, &v| w * (1.0 + v) / (w * w * v + 1.0))
}
