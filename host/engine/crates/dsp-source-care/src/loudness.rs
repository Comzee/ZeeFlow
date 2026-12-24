// SPDX-License-Identifier: MIT
//! Loudness after ITU-R BS.1770 and EBU R 128: momentary, short-term, integrated, loudness range. At any sample
//! rate, in fixed memory, for live display and for library scans; albums by adding up the statistics of their tracks.
//! SOURCE: public | ITU-R BS.1770-5 (2023), Annex 1; EBU Tech 3341 and 3342 (2023), https://tech.ebu.ch/docs/tech/tech3341.pdf and tech3342.pdf

use crate::dsp::{db_power, sane};
use std::f64::consts::PI;

#[derive(Clone, Copy, Default)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
}

/// The two K-weighting filters at any rate, from their analogue parameters, which give the coefficients the standard
/// prints for 48 kHz to 14 digits. SOURCE: public | constants from libebur128 (copyright (c) 2011 Jan Kokemüller, MIT, notice in LICENSE-libebur128), ebur128.c, https://github.com/jiixyj/libebur128
fn k_weighting(rate: u32) -> [Biquad; 2] {
    let fs = rate as f64;
    let (f0, gain, q) = (1681.974450955533, 3.999843853973347, 0.7071752369554196);
    let k = (PI * f0 / fs).tan();
    let vh = 10f64.powf(gain / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0 = 1.0 + k / q + k * k;
    let shelf = Biquad {
        b: [(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0],
        a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
    };
    let (f0, q) = (38.13547087602444, 0.5003270373238773);
    let k = (PI * f0 / fs).tan();
    let a0 = 1.0 + k / q + k * k;
    let a = [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0];
    // The standard prints 1, -2, 1 above, which passes the treble at 48 kHz 0.043 dB louder than it came. That is part of
    // the curve, so it is the same at every rate. SOURCE: own | docs/dsp/source-care-notes.md "Levels and displays"
    // SOURCE: public | ITU-R BS.1770-5, Annex 1, Table 2 (the coefficients at 48 kHz), https://www.itu.int/rec/R-REC-BS.1770
    let b = (1.0 - a[0] + a[1]) / (1.0 + 1.99004745483398 + 0.99007225036621);
    let high = Biquad { b: [b, -2.0 * b, b], a };
    [shelf, high]
}

/// Loudness values in steps of 0.01 LU from the absolute gate up, each with its count and energy: the gates and
/// percentiles need no more, and two tracks' statistics simply add. SOURCE: own | docs/dsp/source-care-notes.md "Levels and displays"
#[derive(Clone)]
struct Levels {
    count: Vec<u64>,
    energy: Vec<f64>,
}

/// Absolute gate, LUFS. SOURCE: public | ITU-R BS.1770-5, Annex 1
const GATE: f64 = -70.0;
const STEP: f64 = 0.01;
const STEPS: usize = 10_000; // to +30 LUFS

impl Levels {
    fn new() -> Self {
        Levels { count: vec![0; STEPS], energy: vec![0.0; STEPS] }
    }
    fn index(loudness: f64) -> usize {
        (((loudness - GATE) / STEP).max(0.0) as usize).min(STEPS - 1)
    }
    fn add(&mut self, energy: f64) {
        let l = lufs(energy);
        if l > GATE {
            self.count[Self::index(l)] += 1;
            self.energy[Self::index(l)] += energy;
        }
    }
    fn merge(&mut self, other: &Levels) {
        self.count.iter_mut().zip(&other.count).for_each(|(a, b)| *a += b);
        self.energy.iter_mut().zip(&other.energy).for_each(|(a, b)| *a += b);
    }
    /// Mean energy from a step up.
    fn mean(&self, from: usize) -> Option<f64> {
        let n: u64 = self.count[from..].iter().sum();
        (n > 0).then(|| self.energy[from..].iter().sum::<f64>() / n as f64)
    }
    /// First step above a gate `below` LU under the mean of everything over the absolute gate.
    fn gate(&self, below: f64) -> Option<usize> {
        self.mean(0).map(|e| Self::index(lufs(e) - below))
    }
}

fn lufs(energy: f64) -> f64 {
    db_power(energy) - 0.691
}

/// Windows in steps of 10 ms. The maxima are taken at every step, the gated statistics at every tenth, which is the
/// overlap of 75 % that the standard asks for. SOURCE: public | EBU Tech 3341 (2023), Table 1, cases 13 and 14 (tones that start at multiples of 20 ms)
const MOMENTARY: usize = 40;
const SHORT: usize = 300;

/// Loudness of a programme of any number of channels.
#[derive(Clone)]
pub struct Loudness {
    filters: [Biquad; 2],
    weights: Vec<f64>,
    state: Vec<[[f64; 2]; 2]>,
    step: usize, // samples in 10 ms
    fill: usize,
    sums: Vec<f64>,
    recent: [f64; SHORT], // energies of the last 3 s
    seen: u64,
    blocks: Levels, // 400 ms blocks, for the integrated loudness
    shorts: Levels, // 3 s windows, for the range
    max_momentary: f64,
    max_short: f64,
}

impl Loudness {
    /// One weight per channel: 1 for the front, 1.41 for surrounds, 0 for the bass channel.
    pub fn new(rate: u32, weights: &[f64]) -> Self {
        Loudness {
            filters: k_weighting(rate),
            weights: weights.to_vec(),
            state: vec![[[0.0; 2]; 2]; weights.len()],
            step: (rate as usize / 100).max(1),
            fill: 0,
            sums: vec![0.0; weights.len()],
            recent: [0.0; SHORT],
            seen: 0,
            blocks: Levels::new(),
            shorts: Levels::new(),
            max_momentary: 0.0,
            max_short: 0.0,
        }
    }

    /// The usual weights for a channel count, in the order L R C LFE Ls Rs (5 channels: no LFE).
    /// SOURCE: public | ITU-R BS.1770-5, Annex 1, Table 3
    pub fn weights(channels: usize) -> Vec<f64> {
        match channels {
            5 => vec![1.0, 1.0, 1.0, 1.41, 1.41],
            6 => vec![1.0, 1.0, 1.0, 0.0, 1.41, 1.41],
            n => vec![1.0; n],
        }
    }

    /// The same stretch of every channel.
    pub fn push(&mut self, channels: &[&[f64]]) {
        let n = channels.iter().map(|c| c.len()).min().unwrap_or(0);
        let mut from = 0;
        while from < n {
            let to = n.min(from + self.step - self.fill);
            // SOURCE: own | docs/dsp/source-care-notes.md "Meter boundaries". No reduction across callback boundaries.
            for (((x, w), z), sum) in channels.iter().zip(&self.weights).zip(&mut self.state).zip(&mut self.sums) {
                if *w > 0.0 {
                    *sum = energy(&self.filters, z, &x[from..to], *sum);
                }
            }
            self.fill += to - from;
            from = to;
            if self.fill == self.step {
                self.tick();
            }
        }
    }

    fn tick(&mut self) {
        // SOURCE: own | docs/dsp/source-care-notes.md "Meter boundaries". Also clear inaudible filter tails on this clock.
        let mut total = 0.0;
        for ((w, sum), state) in self.weights.iter().zip(&mut self.sums).zip(&mut self.state) {
            if *w > 0.0 && w.is_finite() { total += w * std::mem::take(sum); }
            for z in state.iter_mut().flatten() {
                if z.abs() < 1e-200 { *z = 0.0; }
            }
        }
        self.recent[(self.seen % SHORT as u64) as usize] = total / self.step as f64;
        self.seen += 1;
        self.fill = 0;
        let gated = self.seen % 10 == 0;
        if self.seen >= MOMENTARY as u64 {
            let e = self.window(MOMENTARY);
            self.max_momentary = self.max_momentary.max(e);
            if gated {
                self.blocks.add(e);
            }
        }
        if self.seen >= SHORT as u64 {
            let e = self.window(SHORT);
            self.max_short = self.max_short.max(e);
            if gated {
                self.shorts.add(e);
            }
        }
    }

    fn window(&self, steps: usize) -> f64 {
        let newest = (self.seen % SHORT as u64) as usize + SHORT;
        (1..=steps).map(|i| self.recent[(newest - i) % SHORT]).sum::<f64>() / steps as f64
    }

    /// Loudness of the last 400 ms, LUFS.
    pub fn momentary(&self) -> f64 {
        lufs(self.window(MOMENTARY))
    }
    /// Loudness of the last 3 s, LUFS.
    pub fn short_term(&self) -> f64 {
        lufs(self.window(SHORT))
    }
    pub fn max_momentary(&self) -> f64 {
        lufs(self.max_momentary)
    }
    pub fn max_short_term(&self) -> f64 {
        lufs(self.max_short)
    }

    /// Integrated loudness, LUFS; None for silence. Gates at -70 LUFS and 10 LU under the mean.
    pub fn integrated(&self) -> Option<f64> {
        self.blocks.mean(self.blocks.gate(10.0)?).map(lufs)
    }

    /// Loudness range, LU: from the 10th to the 95th percentile of the 3 s loudness over a gate 20 LU under the mean.
    /// SOURCE: public | EBU Tech 3342 (2023), sections 2 and 3
    pub fn range(&self) -> Option<f64> {
        let from = self.shorts.gate(20.0)?;
        let n: u64 = self.shorts.count[from..].iter().sum();
        let at = |percent: f64| {
            let mut left = ((n - 1) as f64 * percent / 100.0).round() as u64;
            (from..STEPS).find(|&i| {
                let here = self.shorts.count[i];
                let hit = left < here;
                left = left.saturating_sub(here);
                hit
            })
        };
        Some((at(95.0)? as f64 - at(10.0)? as f64) * STEP)
    }

    /// Adds another programme's statistics: the loudness of an album is that of its tracks in a row.
    pub fn merge(&mut self, other: &Loudness) {
        self.blocks.merge(&other.blocks);
        self.shorts.merge(&other.shorts);
        self.max_momentary = self.max_momentary.max(other.max_momentary);
        self.max_short = self.max_short.max(other.max_short);
    }
}

/// Energy of a stretch after K-weighting. SOURCE: common | transposed direct form II
fn energy(filters: &[Biquad; 2], state: &mut [[f64; 2]; 2], x: &[f64], mut sum: f64) -> f64 {
    for &v in x {
        let mut v = sane(v);
        for (f, z) in filters.iter().zip(state.iter_mut()) {
            let y = f.b[0] * v + z[0];
            z[0] = f.b[1] * v - f.a[0] * y + z[1];
            z[1] = f.b[2] * v - f.a[1] * y;
            v = y;
        }
        sum += v * v;
    }
    sum
}

#[cfg(test)]
mod tests {
    /// SOURCE: public | ITU-R BS.1770-5, Annex 1, Tables 1 and 2 (48 kHz)
    #[test]
    fn k_weighting_has_the_standards_coefficients() {
        let [shelf, high] = super::k_weighting(48_000);
        let printed = [
            (shelf.b[0], 1.53512485958697), (shelf.b[1], -2.69169618940638), (shelf.b[2], 1.19839281085285),
            (shelf.a[0], -1.69065929318241), (shelf.a[1], 0.73248077421585),
            (high.a[0], -1.99004745483398), (high.a[1], 0.99007225036621), (high.b[0], 1.0), (high.b[1], -2.0), (high.b[2], 1.0),
        ];
        for (ours, theirs) in printed {
            assert!((ours - theirs).abs() < 1e-12, "{ours} {theirs}");
        }
    }

    #[test]
    fn k_weighting_is_one_curve_at_every_rate() {
        let gain = |rate: u32, hz: f64| super::k_weighting(rate).iter().map(|f| {
            let at = |c: [f64; 3]| {
                let w = std::f64::consts::TAU * hz / rate as f64;
                (c[0] + c[1] * w.cos() + c[2] * (2.0 * w).cos()).hypot(c[1] * w.sin() + c[2] * (2.0 * w).sin())
            };
            20.0 * (at(f.b) / at([1.0, f.a[0], f.a[1]])).log10()
        }).sum::<f64>();
        for rate in [44_100, 88_200, 96_000, 192_000, 768_000] {
            for hz in [40.0, 100.0, 1000.0, 3000.0, 8000.0, 16_000.0] {
                let off = gain(rate, hz) - gain(48_000, hz);
                assert!(off.abs() < 0.021, "{rate}: {off:.4} dB at {hz} Hz");
            }
        }
    }
}
