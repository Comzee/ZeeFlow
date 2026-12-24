// SPDX-License-Identifier: MIT
//! Test signals and a high-precision reference. Everything comes from a seed.
#![allow(dead_code)]

use dsp_api::Process;
use dsp_source_care::dsp::{kaiser_len, lowpass};
use std::f64::consts::PI;

/// SplitMix64. SOURCE: common | Steele, Lea & Flood 2014
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    /// Even over -1 to 1.
    pub fn even(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }
    pub fn gauss(&mut self) -> f64 {
        let (u, v) = ((self.even() + 1.0) / 2.0 + 1e-300, (self.even() + 1.0) * PI);
        (-2.0 * u.ln()).sqrt() * v.cos()
    }
}

pub fn sine(rate: u32, hz: f64, peak: f64, n: usize) -> Vec<f64> {
    (0..n).map(|i| peak * (2.0 * PI * hz * i as f64 / rate as f64).sin()).collect()
}

/// Chords with a noisy percussive hit every quarter second, at any rate; hits reach 40 kHz. Faded in and out over
/// 20 ms: a hard start or stop is a click that rightly counts as reaching the band edge.
pub fn music(rate: u32, seconds: f64, seed: u64) -> Vec<f64> {
    let n = (seconds * rate as f64) as usize;
    let mut rng = Rng(seed);
    let mut x = vec![0.0; n];
    for (k, f) in [110.0, 164.8, 220.0, 277.2, 554.4, 1108.7, 2217.5].iter().enumerate() {
        let (a, p) = (0.12 / (1.0 + 0.4 * k as f64), rng.even() * PI);
        for (i, v) in x.iter_mut().enumerate() {
            let t = i as f64 / rate as f64;
            *v += a * (2.0 * PI * f * t + p).sin() * (0.7 + 0.3 * (2.0 * PI * (0.3 + 0.1 * k as f64) * t).sin());
        }
    }
    let hit = rate as usize / 4;
    for start in (hit..n).step_by(hit) {
        let (mut low, gain) = (0.0, 0.2 + 0.1 * rng.even());
        for i in 0..hit.min(n - start) {
            let t = i as f64 / rate as f64;
            // gentle first-order fall over 12 kHz, 20 ms decay
            low += (1.0 - (-2.0 * PI * 12_000.0 / rate as f64).exp()) * (rng.gauss() - low);
            x[start + i] += gain * low * (-t / 0.02).exp();
        }
    }
    let noise = 10f64.powf(-90.0 / 20.0);
    x.iter_mut().for_each(|v| *v += noise * rng.gauss());
    let fade = rate as usize / 50;
    for i in 0..fade {
        x[i] *= i as f64 / fade as f64;
        x[n - 1 - i] *= i as f64 / fade as f64;
    }
    x
}

/// Half the rate, through a last filter with these band edges (fractions of the lower rate).
pub fn halve(x: &[f64], pass: f64, stop: f64) -> Vec<f64> {
    let h = lowpass(kaiser_len(110.0, (stop - pass) / 2.0), (pass + stop) / 4.0, 110.0);
    (0..x.len() / 2).map(|i| {
        let at = 2 * i as i64 - (h.len() / 2) as i64;
        h.iter().enumerate().map(|(k, c)| c * x.get((at + k as i64) as usize).copied().unwrap_or(0.0)).sum()
    }).collect()
}

/// A half-band converter filter: folds. SOURCE: public | AK5394A datasheet edges, 0.4535 / 0.5465 (docs/research/dsp/12-decimation-adc-src-quality-mqa/adc-and-decimation-chains.md, 3)
pub const FOLDS: (f64, f64) = (0.4535, 0.5465);
/// A filter closed at the edge: folds nothing. SOURCE: public | CS5397 datasheet edges, 0.3958 / 0.4979 (same place)
pub const CLOSED: (f64, f64) = (0.3958, 0.4979);

/// Runs a process over the data in one call and returns the output with its delay still in it.
pub fn run<P: Process>(mut p: P, x: &[f64]) -> Vec<f64> {
    let mut y = x.to_vec();
    p.process(&mut y);
    y
}

/// The same with the delay removed.
pub fn aligned(p: impl Into<Any>, x: &[f64]) -> Vec<f64> {
    let Any(mut p) = p.into();
    let mut y = x.to_vec();
    y.resize(x.len() + p.delay(), 0.0);
    p.process(&mut y);
    y.split_off(p.delay())
}

/// What every process must do: give the same output for any block sizes, start afresh after a reset, and survive
/// NaN, infinity and huge values without keeping any of them.
pub fn well_behaved<P: Process>(mut make: impl FnMut() -> P, x: &[f64]) {
    let whole = run(make(), x);
    let mut p = make();
    let mut rng = Rng(9);
    let mut y = x.to_vec();
    let mut at = 0;
    while at < y.len() {
        let n = ((rng.next() % 700) as usize).min(y.len() - at);
        p.process(&mut y[at..at + n]);
        at += n;
    }
    assert!(y == whole, "block sizes change the output");
    p.reset();
    let mut y = x.to_vec();
    p.process(&mut y);
    assert!(y == whole, "reset is not clean");
    let mut bad = x.to_vec();
    for (i, v) in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, f64::MIN_POSITIVE / 4.0].into_iter().enumerate() {
        bad[1000 + 37 * i] = v;
    }
    let mut q = make();
    q.process(&mut bad);
    assert!(bad.iter().all(|v| v.is_finite() && v.abs() < 1e7), "bad input reaches the output");
    let mut again = x.to_vec();
    q.process(&mut again); // no reset: the state itself must have recovered
    let tail = again.len() / 2;
    let mut good = make();
    let mut twice = x.to_vec();
    good.process(&mut twice);
    let mut twice = x.to_vec();
    good.process(&mut twice);
    let worst = again[tail..].iter().zip(&twice[tail..]).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    assert!(worst < 1e-9, "bad input stays in the state: {worst:e}");
}

/// Sum of products in about 32 digits. SOURCE: common | Ogita, Rump & Oishi 2005, Dot2
pub fn dot2(pairs: impl Iterator<Item = (f64, f64)>) -> f64 {
    let (mut s, mut c) = (0.0f64, 0.0f64);
    for (a, b) in pairs {
        let p = a * b;
        let e = a.mul_add(b, -p);
        let t = s + p;
        let z = t - s;
        c += (s - (t - z)) + (p - z) + e;
        s = t;
    }
    s + c
}

pub fn power(x: &[f64]) -> f64 {
    x.iter().map(|v| v * v).sum::<f64>() / x.len().max(1) as f64
}

/// Response of taps at a frequency (fraction of the rate), dB.
pub fn response_db(taps: &[f64], f: f64) -> f64 {
    let w = 2.0 * PI * f;
    let re = dot2(taps.iter().enumerate().map(|(i, t)| (*t, (w * i as f64).cos())));
    let im = dot2(taps.iter().enumerate().map(|(i, t)| (*t, (w * i as f64).sin())));
    20.0 * re.hypot(im).max(1e-20).log10()
}

/// Any process, boxed or not.
pub struct Any(pub Box<dyn Process>);
impl From<Box<dyn Process>> for Any {
    fn from(p: Box<dyn Process>) -> Self {
        Any(p)
    }
}
macro_rules! any {
    ($($t:ty),*) => { $(impl From<$t> for Any { fn from(p: $t) -> Self { Any(Box::new(p)) } })* };
}
any!(dsp_source_care::declip::Declip, dsp_source_care::declip::PeakLift, dsp_source_care::edge_repair::EdgeRepair);
