// SPDX-License-Identifier: MIT
//! Small shared mathematics: windows, low-pass design, minimum phase, decibels.

use num_complex::Complex;
use realfft::RealFftPlanner;
use std::f64::consts::PI;

/// A sample fit to compute with. NaN, infinity and absurd values (over +120 dBFS) become silence, so that no
/// filter state can be poisoned. SOURCE: own | docs/dsp/source-care-notes.md "Safety"
#[inline]
pub fn sane(x: f64) -> f64 {
    if x.abs() <= 1e6 { x } else { 0.0 }
}

pub fn db(amplitude: f64) -> f64 {
    20.0 * amplitude.max(1e-20).log10()
}

pub fn db_power(power: f64) -> f64 {
    10.0 * power.max(1e-40).log10()
}

pub fn from_db(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// How many times the base rate (44.1 or 48 kHz) a rate is, at least 1, and the base rate itself.
/// Rates of neither family are treated as 48 kHz ones. SOURCE: common | the two sample-rate families
pub fn family(rate: u32) -> (u32, u32) {
    let base = if rate % 44_100 == 0 { 44_100 } else { 48_000 };
    (base, (rate / base).max(1))
}

pub fn sinc(x: f64) -> f64 {
    if x == 0.0 { 1.0 } else { (PI * x).sin() / (PI * x) }
}

/// Modified Bessel function I0 by its power series. SOURCE: common | Abramowitz & Stegun 9.6.12
fn bessel_i0(x: f64) -> f64 {
    let q = x * x / 4.0;
    let (mut term, mut sum, mut k) = (1.0, 1.0, 1.0);
    while term > sum * 1e-17 {
        term *= q / (k * k);
        sum += term;
        k += 1.0;
    }
    sum
}

/// Kaiser window at position `r` from -1 to 1. SOURCE: common | Kaiser window
pub fn kaiser(r: f64, beta: f64) -> f64 {
    bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / bessel_i0(beta)
}

/// Kaiser's beta for a stop band `atten` dB down (over 50 dB). SOURCE: common | Kaiser's design formulas
pub fn kaiser_beta(atten: f64) -> f64 {
    0.1102 * (atten - 8.7)
}

/// Odd length that reaches `atten` dB over a transition of `width` (fraction of the sample rate).
/// SOURCE: common | Kaiser's design formulas
pub fn kaiser_len(atten: f64, width: f64) -> usize {
    ((atten - 7.95) / (14.36 * width)).ceil() as usize | 1
}

/// Linear-phase Kaiser low-pass, -6 dB at `cut` (fraction of the sample rate), taps summing to 1.
/// SOURCE: common | window method
pub fn lowpass(len: usize, cut: f64, atten: f64) -> Vec<f64> {
    let (mid, beta) = ((len - 1) as f64 / 2.0, kaiser_beta(atten));
    let taps = (0..len).map(|i| {
        let t = i as f64 - mid;
        2.0 * cut * sinc(2.0 * cut * t) * kaiser(t / mid.max(1.0), beta)
    });
    unit_sum(taps.collect())
}

pub fn unit_sum(mut taps: Vec<f64>) -> Vec<f64> {
    let sum: f64 = taps.iter().sum();
    taps.iter_mut().for_each(|t| *t /= sum);
    taps
}

/// The minimum-phase filter with the magnitude of `taps`, same length: folded real cepstrum.
/// SOURCE: common | homomorphic minimum phase, Oppenheim & Schafer; FFT length: own | docs/dsp/source-care-notes.md "Clean-up filters"
pub fn minimum_phase(taps: &[f64]) -> Vec<f64> {
    let n = (taps.len() * 64).next_power_of_two();
    let mut planner = RealFftPlanner::<f64>::new();
    let (fwd, inv) = (planner.plan_fft_forward(n), planner.plan_fft_inverse(n));
    let mut time = vec![0.0; n];
    time[..taps.len()].copy_from_slice(taps);
    let mut spec = fwd.make_output_vec();
    fwd.process(&mut time, &mut spec).expect("lengths match");
    let peak = spec.iter().map(|c| c.norm()).fold(0.0, f64::max);
    for c in spec.iter_mut() {
        // the logarithm needs a floor where the magnitude has zeros: 200 dB down, under every stop band here
        *c = Complex::new(c.norm().max(peak * 1e-10).ln() / n as f64, 0.0);
    }
    inv.process(&mut spec, &mut time).expect("lengths match");
    time[1..n / 2].iter_mut().for_each(|c| *c *= 2.0);
    time[n / 2 + 1..].fill(0.0);
    fwd.process(&mut time, &mut spec).expect("lengths match");
    for c in spec.iter_mut() {
        *c = c.exp() / n as f64;
    }
    spec[0].im = 0.0;
    spec[n / 2].im = 0.0;
    inv.process(&mut spec, &mut time).expect("lengths match");
    unit_sum(time[..taps.len()].to_vec())
}

/// Sum of products, in eight lanes so that the compiler can use vector instructions. SOURCE: common | loop unrolling
#[inline]
pub fn dot(a: &[f64], b: &[f64]) -> f64 {
    let mut lanes = [0.0; 8];
    let (ca, cb) = (a.chunks_exact(8), b.chunks_exact(8));
    let tail: f64 = ca.remainder().iter().zip(cb.remainder()).map(|(x, y)| x * y).sum();
    for (x, y) in ca.zip(cb) {
        for i in 0..8 {
            lanes[i] += x[i] * y[i];
        }
    }
    lanes.iter().sum::<f64>() + tail
}
