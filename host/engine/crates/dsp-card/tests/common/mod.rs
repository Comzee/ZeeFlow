// SPDX-License-Identifier: MIT
//! Helpers shared by the tests.
#![allow(dead_code)]
use dsp_api::{Fir, Phase, Resampler};
use dsp_card::{Channel};

/// White noise in ±1, the same on every run.
// SOURCE: common | xorshift generator (Marsaglia)
pub fn noise(n: usize, seed: u64) -> Vec<f64> {
    let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    (0..n).map(|_| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s >> 11) as f64 / (1u64 << 52) as f64 - 1.0 }).collect()
}

/// A windowed-sinc lowpass, as a stand-in for the filters of other parts.
// SOURCE: common | sinc with a Blackman window
pub fn lowpass(taps: usize, up: u32, down: u32) -> Fir {
    let c = (taps as f64 - 1.0) / 2.0;
    let band = 0.45 / up.max(down) as f64;
    let mut h: Vec<f64> = (0..taps).map(|i| {
        let t = i as f64 - c;
        let x = std::f64::consts::PI * 2.0 * band * t;
        let sinc = if x.abs() < 1e-9 { 1.0 } else { x.sin() / x };
        let w = 2.0 * std::f64::consts::PI * (i as f64 + 0.5) / taps as f64;
        sinc * (0.42 - 0.5 * w.cos() + 0.08 * (2.0 * w).cos())
    }).collect();
    let gain = up as f64 / h.iter().sum::<f64>();
    h.iter_mut().for_each(|v| *v *= gain);
    Fir { name: "test-lowpass", up, down, taps: h, centre: c, phase: Phase::Linear }
}

pub fn random_fir(taps: usize, up: u32, down: u32) -> Fir {
    let scale = 1.0 / (taps as f64 / up as f64).sqrt();
    Fir { name: "test-noise", up, down, taps: noise(taps, 77).into_iter().map(|v| v * scale).collect(), centre: 0.0, phase: Phase::Minimum }
}

/// The whole output for `x`, fed in pieces of `piece` samples.
pub fn play(c: &mut Channel, x: &[f64], piece: usize) -> Vec<f64> {
    let mut y = Vec::new();
    for p in x.chunks(piece) { c.process(p, &mut y); }
    c.flush(&mut y);
    y
}

pub fn rms(v: impl Iterator<Item = f64>) -> f64 {
    let (n, s) = v.fold((0u64, 0.0), |(n, s), x| (n + 1, s + x * x));
    (s / n.max(1) as f64).sqrt()
}
pub fn db(v: f64) -> f64 { 20.0 * v.max(1e-300).log10() }
