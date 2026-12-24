// SPDX-License-Identifier: MIT
//! Shared by the tests: noise, an exact reference, error levels.
#![allow(dead_code)]

pub mod standin;

use dsp_api::{Fir, Phase, Resampler};
use dsp_convolver::plan::{Channel, Options, Plan, Run, Timing};

/// Repeatable noise in -1..1.
// SOURCE: common | SplitMix64
pub struct Noise(pub u64);
impl Noise {
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) as i64 as f64 / 9.3e18
    }
    pub fn take(&mut self, n: usize) -> Vec<f64> {
        (0..n).map(|_| self.next()).collect()
    }
}

/// Unstructured taps: the hardest case for the bookkeeping, since no symmetry can hide a slip.
pub fn random_fir(up: u32, down: u32, len: usize, centre: usize) -> Fir {
    let mut noise = Noise(len as u64 + 1000 * up as u64);
    let taps = (0..len).map(|_| noise.next() * up as f64 / len as f64).collect();
    Fir { name: "random", up, down, taps, centre: centre as f64, phase: Phase::Linear }
}

/// Output sample at tap time `t`: the defining sum, in double-double arithmetic (about 32 digits).
// SOURCE: common | TwoSum and TwoProduct (Knuth; Dekker), as in Ogita, Rump and Oishi's Dot2
pub fn exact(fir: &Fir, x: &[f64], t: i64) -> f64 {
    let up = fir.up as i64;
    let (mut hi, mut lo) = (0.0f64, 0.0f64);
    let first = ((t - fir.taps.len() as i64 + 1).max(0) + up - 1) / up;
    for n in first..=t.div_euclid(up).min(x.len() as i64 - 1) {
        let (a, b) = (x[n as usize], fir.taps[(t - n * up) as usize]);
        let p = a * b;
        let e = a.mul_add(b, -p);
        let s = hi + p;
        let z = s - hi;
        lo += (hi - (s - z)) + (p - z) + e;
        hi = s;
    }
    hi + lo
}

pub fn options(run: Run) -> Options {
    Options { run, ..Options::default() }
}

pub fn whole(run: Run) -> Options {
    Options { run, timing: Timing::Whole, ..Options::default() }
}

/// Feeds `x` in the given pieces (repeated as needed) and flushes.
pub fn convert(channel: &mut Channel, x: &[f64], pieces: &[usize]) -> Vec<f64> {
    let mut out = Vec::new();
    let (mut rest, mut i) = (x, 0);
    while !rest.is_empty() {
        let (now, later) = rest.split_at(pieces[i % pieces.len()].min(rest.len()));
        channel.process(now, &mut out);
        rest = later;
        i += 1;
    }
    channel.flush(&mut out);
    out
}

pub fn run(firs: &[&Fir], options: &Options, x: &[f64]) -> Vec<f64> {
    convert(&mut Plan::new(firs, options).unwrap().channel(), x, &[4096])
}

pub fn db(x: f64) -> f64 {
    20.0 * x.max(1e-30).log10()
}

pub fn peak(x: impl IntoIterator<Item = f64>) -> f64 {
    x.into_iter().fold(0.0, |m, v| m.max(v.abs()))
}

/// Largest difference, in dB below full scale.
pub fn difference(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    db(peak(a.iter().zip(b).map(|(x, y)| x - y)))
}

/// Largest difference, in dB below the loudest sample of `b`. For filters whose gain is not 1.
pub fn relative(a: &[f64], b: &[f64]) -> f64 {
    difference(a, b) - db(peak(b.iter().copied()))
}
