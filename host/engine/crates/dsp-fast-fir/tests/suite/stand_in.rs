// SPDX-License-Identifier: MIT
//! STAND-IN for the filter designs, which are another part's work: a plain windowed sinc, for tests, the
//! command-line tool and measurements. Not meant for listening. And a noise to feed it with.

#![allow(dead_code)]

use dsp_api::{Fir, Phase};

/// Kaiser-windowed sinc, 6 dB down at 0.45 of the lower of the two rates.
// SOURCE: common | Kaiser window design; the parameter 18 gives about 170 dB
pub fn sinc(up: u32, down: u32, taps: usize) -> Fir {
    let bessel = |x: f64| {
        let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
        while term > 1e-17 * sum {
            term *= (x / (2.0 * k)).powi(2);
            sum += term;
            k += 1.0;
        }
        sum
    };
    let centre = (taps - 1) as f64 / 2.0;
    let cut = 0.9 / up.max(down) as f64;
    let tap = |i: usize| {
        let t = i as f64 - centre;
        let x = std::f64::consts::PI * cut * t;
        let window = bessel(18.0 * (1.0 - (t / (centre + 1.0)).powi(2)).sqrt());
        window * if t == 0.0 { 1.0 } else { x.sin() / x }
    };
    let mut h: Vec<f64> = (0..taps).map(tap).collect();
    let gain = up as f64 / h.iter().sum::<f64>();
    h.iter_mut().for_each(|h| *h *= gain);
    Fir { name: "stand-in sinc", up, down, taps: h, centre, phase: Phase::Linear }
}

/// White noise between -1 and 1, the same every time for the same `seed`.
// SOURCE: common | xorshift64 (Marsaglia), from his example's starting value
pub fn noise(n: usize, seed: u64) -> Vec<f64> {
    let mut s = 88172645463325252 ^ seed;
    let next = |_| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 11) as f64 / 2f64.powi(52) - 1.0
    };
    (0..n).map(next).collect()
}
