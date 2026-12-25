// SPDX-License-Identifier: MIT
//! Loudness and true peak of a track or album, for the adaptive gain. Not for the audio thread: it stores ten
//! numbers per second of music.

use dsp_api::Resampler;
use crate::lanes::dot;
use crate::loudness::{Level, Peak};
use crate::units::gain_to_db;
use std::f64::consts::PI;

/// Channel weights for loudness.
pub const STEREO: &[f64] = &[1.0, 1.0];
/// Left, right, centre, LFE, left surround, right surround.
pub const FIVE_ONE: &[f64] = &[1.0, 1.0, 1.0, 0.0, 1.41, 1.41];

/// The result for one track; `join` makes an album of several.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Analysis {
    /// Weighted power of every 100 ms.
    power: Vec<f64>,
    /// Largest sample, as a factor of full scale.
    pub sample_peak: f64,
    /// Largest value of the waveform between the samples, as a factor of full scale.
    pub true_peak: f64,
}

impl Analysis {
    /// Integrated loudness in LUFS; None for silence or less than 0.4 s.
    pub fn loudness(&self) -> Option<f64> {
        let blocks: Vec<f64> = self.power.windows(4).map(|w| w.iter().sum::<f64>() / 4.0).collect();
        let mean_above = |gate: f64| {
            let (sum, n) = blocks.iter().filter(|&&p| p > gate).fold((0.0, 0u32), |(s, n), p| (s + p, n + 1));
            (n > 0).then(|| sum / n as f64)
        };
        let silence = 10f64.powf((-70.0 + 0.691) / 10.0);
        let first = mean_above(silence)?;
        Some(-0.691 + 10.0 * mean_above(silence.max(first / 10.0))?.log10())
    }

    pub fn level(&self) -> Level {
        Level { loudness_lufs: self.loudness(), peak: (self.true_peak > 0.0).then(|| Peak::True(gain_to_db(self.true_peak))) }
    }

    /// The tracks as if played one after the other.
    pub fn join<'a>(tracks: impl IntoIterator<Item = &'a Analysis>) -> Analysis {
        tracks.into_iter().fold(Analysis::default(), |mut all, t| {
            all.power.extend_from_slice(&t.power);
            all.sample_peak = all.sample_peak.max(t.sample_peak);
            all.true_peak = all.true_peak.max(t.true_peak);
            all
        })
    }
}

pub struct Analyser {
    channels: Vec<Channel>,
    tenth: usize,       // samples in 100 ms
    filled: usize,
    interpolate: bool,
    result: Analysis,
}

struct Channel { power: f64, weight: f64, shelf: Biquad, high_pass: Biquad, chain: Box<dyn Resampler>, meter: PeakMeter, work: Vec<f64>, clean: Vec<f64> }

const BLOCK: usize = 1024;

impl Analyser {
    /// One weight per channel, for instance `STEREO`. Peaks are found by an 8 times interpolation.
    pub fn new(rate_hz: u32, weights: &[f64]) -> Self {
        let mut a = Self::through(rate_hz, weights, || Box::new(Interpolator::new()));
        a.interpolate = true;
        a
    }

    /// Finds the peak behind the real playback chain (filter, equaliser...), one from `chain` per channel. It is exact
    /// where `new` can only be near: a minimum-phase filter or an equaliser moves the peaks.
    pub fn through(rate_hz: u32, weights: &[f64], chain: impl Fn() -> Box<dyn Resampler>) -> Self {
        let channels = weights.iter().map(|&weight| {
            let chain = chain();
            let work = Vec::with_capacity(chain.max_output(BLOCK));
            Channel { power: 0.0, weight, shelf: Biquad::k_shelf(rate_hz), high_pass: Biquad::k_high_pass(rate_hz), chain, meter: PeakMeter::default(), work, clean: vec![0.0; BLOCK] }
        }).collect();
        Analyser { channels, tenth: ((rate_hz as usize + 5) / 10).max(1), filled: 0, interpolate: false, result: Analysis::default() }
    }

    /// One slice per channel, all of one length.
    pub fn feed(&mut self, input: &[&[f64]]) {
        let len = input.iter().map(|c| c.len()).min().unwrap_or(0);
        let mut done = 0;
        while done < len {
            let n = BLOCK.min(len - done).min(self.tenth - self.filled);
            for (c, x) in self.channels.iter_mut().zip(input) {
                let clean = &mut c.clean[..n];
                // SOURCE: own | docs/dsp/level-notes.md "Analysis boundaries". Same accepted domain as the library scan.
                for (y, &v) in clean.iter_mut().zip(&x[done..]) { *y = if v.abs() <= 1e6 { v } else { 0.0 }; }
                c.work.clear();
                c.chain.process(clean, &mut c.work);
                c.meter.feed(&c.work, self.interpolate);
                // SOURCE: own | docs/dsp/level-notes.md "Analysis boundaries". Fixed-order channel sums per tenth.
                for &x in clean.iter() {
                    self.result.sample_peak = self.result.sample_peak.max(x.abs());
                    let y = c.high_pass.next(c.shelf.next(x));
                    c.power += y * y;
                }
            }
            done += n;
            self.filled += n;
            if self.filled == self.tenth {
                let sum: f64 = self.channels.iter_mut().map(|c| c.weight * std::mem::take(&mut c.power)).sum();
                self.result.power.push(sum / self.tenth as f64);
                self.filled = 0;
            }
        }
    }

    pub fn finish(mut self) -> Analysis {
        for c in &mut self.channels {
            c.work.clear();
            c.chain.flush(&mut c.work);
            c.meter.feed(&c.work, self.interpolate);
            self.result.true_peak = self.result.true_peak.max(c.meter.peak);
        }
        // SOURCE: own | docs/dsp/level-notes.md "Analysis boundaries". Only the interpolator must include the source grid.
        if self.interpolate {
            self.result.true_peak = self.result.true_peak.max(self.result.sample_peak);
        }
        self.result
    }
}

/// Second-order filter, transposed direct form 2.
struct Biquad { b: [f64; 3], a: [f64; 2], s: [f64; 2] }

impl Biquad {
    /// The head filter of BS.1770-5, Annex 1, table 1.
    fn k_shelf(rate_hz: u32) -> Self {
        Self::moved(rate_hz, [1.53512485958697, -2.69169618940638, 1.19839281085285], [1.0, -1.69065929318241, 0.73248077421585])
    }

    /// The high-pass of BS.1770-5, Annex 1, table 2.
    fn k_high_pass(rate_hz: u32) -> Self {
        Self::moved(rate_hz, [1.0, -2.0, 1.0], [1.0, -1.99004745483398, 0.99007225036621])
    }

    /// The filter printed for 48 kHz at another rate: the bilinear transform there and back in one step, which is the
    /// replacement of 1/z by (r + 1/z) / (1 + r/z). Within 0.02 dB of the printed curve up to 20 kHz at every rate.
    fn moved(rate_hz: u32, b: [f64; 3], a: [f64; 3]) -> Self {
        let r = (48_000.0 - rate_hz as f64) / (48_000.0 + rate_hz as f64);
        let shift = |c: [f64; 3]| [c[0] + r * (c[1] + r * c[2]), 2.0 * r * (c[0] + c[2]) + (1.0 + r * r) * c[1], c[2] + r * (c[1] + r * c[0])];
        let (b, a) = (shift(b), shift(a));
        Biquad { b: b.map(|v| v / a[0]), a: [a[1] / a[0], a[2] / a[0]], s: [0.0; 2] }
    }

    fn next(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.s[0];
        self.s = [self.b[1] * x - self.a[0] * y + self.s[1], self.b[2] * x - self.a[1] * y];
        y
    }
}

/// Largest magnitude of a sampled curve, with a parabola through the three samples around each top.
#[derive(Default)]
struct PeakMeter { last: [f64; 2], peak: f64 }

impl PeakMeter {
    fn feed(&mut self, x: &[f64], interpolate: bool) {
        // SOURCE: own | docs/dsp/level-notes.md "Analysis boundaries". An arbitrary playback chain has no 8x grid.
        if !interpolate {
            for v in x { self.peak = self.peak.max(v.abs()); }
            return;
        }
        for &c in x {
            let [a, b] = self.last;
            let c = c.abs();
            // Between the points of a grid this fine a top is at most 2 % higher than its neighbours.
            if b >= a && b >= c && b > 0.98 * self.peak {
                let bend = 2.0 * b - a - c;
                let top = if bend > 0.0 { b + (a - c) * (a - c) / (8.0 * bend) } else { b };
                self.peak = self.peak.max(top);
            }
            self.peak = self.peak.max(c);
            self.last = [b, c];
        }
    }
}

/// 8 times interpolation, good enough to find peaks. `through` takes the player's own filter instead.
/// Flat within 0.002 dB up to 0.47 of the sample rate, half way down at 0.5 (design/analysis_check.py).
struct Interpolator { phases: Vec<[f64; TAPS]>, history: Vec<f64>, at: usize }

const TAPS: usize = 96;
const UP: usize = 8;

impl Interpolator {
    fn new() -> Self {
        let beta = 0.1102 * (80.0 - 8.7);
        let half = (TAPS / 2) as f64;
        let phases = (0..UP).map(|p| {
            let mut taps = [0.0; TAPS];
            for (k, tap) in taps.iter_mut().enumerate() {
                let t = half - k as f64 - 1.0 + p as f64 / UP as f64;
                let sinc = if t == 0.0 { 1.0 } else { (PI * t).sin() / (PI * t) };
                *tap = sinc * bessel_i0(beta * (1.0 - (t / half).powi(2)).max(0.0).sqrt()) / bessel_i0(beta);
            }
            let sum: f64 = taps.iter().sum();
            taps.map(|t| t / sum)
        }).collect();
        Interpolator { phases, history: vec![0.0; 2 * TAPS], at: 0 }
    }
}

impl Resampler for Interpolator {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        for &x in input {
            self.history[self.at] = x;
            self.history[self.at + TAPS] = x;
            self.at = (self.at + 1) % TAPS;
            let recent = &self.history[self.at..self.at + TAPS];
            for taps in &self.phases { output.push(dot(taps, recent)); }
        }
    }
    fn flush(&mut self, output: &mut Vec<f64>) { self.process(&[0.0; TAPS], output) }
    fn reset(&mut self) { self.history.fill(0.0); self.at = 0; }
    fn max_output(&self, input_len: usize) -> usize { input_len * UP }
    fn delay(&self) -> f64 { (TAPS / 2 * UP) as f64 }
}

pub(crate) fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
    while term > 1e-17 * sum { term *= (x / (2.0 * k)).powi(2); sum += term; k += 1.0; }
    sum
}
