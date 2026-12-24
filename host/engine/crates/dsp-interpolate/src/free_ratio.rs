// SPDX-License-Identifier: MIT
//! Any rate to any other, with a ratio that may drift.
//!
//! ```text
//! up:    sharp x2 | moving kernel to 8..16 times the source rate, in the output's own family | short x2^k
//! down:  (sharp x2, or short /2^k, or nothing) | moving kernel to twice the output rate | sharp /2
//! ```
//!
//! The sharp cut is always made at the lower rate, where it is cheapest; all other stages have wide transitions.

use crate::kernel::{Kernel, best_beta, sinc};
use dsp_fir_tools::exact::bessel_i0;
use crate::short::{FixedRatio, MovingRatio, ONE};
use dsp_api::Resampler;
use std::f64::consts::PI;

/// The filter that makes the edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sharp {
    pub name: &'static str,
    /// Taps per sample of the lower rate, a multiple of 4.
    pub length: usize,
    /// Window shape. The stop band is about e^-beta deep.
    pub beta: f64,
    /// The -6 dB point as a share of the lower rate's Nyquist frequency.
    pub cut: f64,
}

pub const FREE_RATIOS: [Sharp; 2] = [
    // SOURCE: own | design/parameters.py: the shortest that keeps the edge published for a public converter of this kind (Sautium, HQPlayer atlas v1 (2026), https://sautium.net/hqplayer/atlas/ , CC BY 4.0), at -174 dB
    Sharp { name: "free-ratio", length: 160, beta: 20.0, cut: 1.0 },
    // SOURCE: own | the window's transition, 2 beta / (pi length) = 0.0373 of Nyquist wide, ends at Nyquist: nothing folds
    Sharp { name: "free-ratio-closed", length: 384, beta: 22.5, cut: 0.9627 },
];

// SOURCE: own | interpolate-notes.md "A shorter edge", design/kaiser.py, design/band.py, design/outer.py
const SHORT: Sharp = Sharp { name: "free-ratio-short", length: 128, beta: 14.964, cut: 1.0 };
const SHORT_MIDDLE: usize = 24;
const MIDDLE_BETA: f64 = 15.8;
const SHORT_OUTER: usize = 12;
const OUTER_BETA: f64 = 12.65;

// SOURCE: common | Kaiser-windowed sinc, unit DC normalisation in FixedRatio
fn kaiser(length: usize, beta: f64, stretch: usize, up: usize, down: usize) -> Stage {
    Stage::Fixed(FixedRatio::from_fn(length * stretch, up, down, |t| {
        let x = t / stretch as f64;
        let u = 2.0 * x / length as f64;
        if u.abs() >= 1.0 { 0.0 } else { sinc(x) * bessel_i0(beta * (1.0 - u * u).sqrt()) }
    }))
}

/// Lengths of the short kernels: next to the sharp stage, and on the stream of 8 or more times the music's rate.
// SOURCE: own | design/parameters.py: images of 36 taps at -227 dB, of 20 taps at -237 dB
const MIDDLE: usize = 36;
const OUTER: usize = 20;

/// Highest frequency a sharp stage lets through, in cycles per sample of the lower rate.
// SOURCE: public | Kircheis, Potts, Tasche 2024, Theorem 4.2 solved for the band edge (see kernel::best_beta)
fn band_edge(sharp: Sharp) -> f64 {
    0.5 + sharp.beta / (PI * sharp.length as f64)
}

/// The rate high / 2^k nearest above 8 * low, and 2^k.
// SOURCE: common | sharp stage first, wide stages after (Crochiere and Rabiner, "Multirate Digital Signal Processing")
// SOURCE: own | the factor 8: docs/dsp/interpolate-notes.md "Stages"
fn step_rate(low: u64, high: u64) -> (u64, usize) {
    let mut k = 0;
    while (high >> k) & 1 == 0 && (high >> (k + 1)) >= 8 * low {
        k += 1;
    }
    (high >> k, 1 << k)
}

fn fixed(length: usize, pass: f64, stretch: f64, up: usize, down: usize) -> Stage {
    Stage::Fixed(FixedRatio::new(Kernel { length, beta: best_beta(length, pass), stretch, cut: 1.0 }, up, down))
}

/// The sharp stage: x2 at the lower rate, or /2 to it.
fn sharp_up(s: Sharp, short: bool) -> Stage {
    if short { return kaiser(s.length, s.beta, 1, 2, 1); }
    Stage::Fixed(FixedRatio::new(Kernel { length: s.length, beta: s.beta, stretch: 1.0, cut: s.cut }, 2, 1))
}
fn sharp_down(s: Sharp, short: bool) -> Stage {
    if short { return kaiser(s.length, s.beta, 2, 1, 2); }
    Stage::Fixed(FixedRatio::new(Kernel { length: s.length, beta: s.beta, stretch: 2.0, cut: s.cut }, 1, 2))
}

fn raise(sharp: Sharp, source: u64, output: u64, short: bool) -> FreeRatio {
    let edge = band_edge(sharp);
    let (middle_rate, rise) = step_rate(source, output);
    // SOURCE: own | design/band.py. At 8x, 24 weights give the measured image and quarter-rate residual.
    let (length, beta) = if short { (SHORT_MIDDLE, MIDDLE_BETA) } else { (MIDDLE, best_beta(MIDDLE, edge / 2.0)) };
    // Half lengths of the first two filters, in source samples; both lengths are multiples of 4, so it is whole.
    let reach = (sharp.length / 2 + length / 4) as u64;
    // SOURCE: own | the first output is placed so that the whole delay is a whole number of outputs, docs/dsp/interpolate-notes.md "Exact time"
    let whole = reach * middle_rate / source;
    let rest = 2 * (reach * middle_rate - whole * source) as u128;
    let kernel = Kernel { length, beta, stretch: 1.0, cut: 1.0 };
    let moving = MovingRatio::new(kernel, ratio(2 * source, middle_rate), rest * ONE / middle_rate as u128);
    let mut stages = vec![sharp_up(sharp, short), Stage::Moving(moving)];
    let mut delay = whole as usize * rise;
    if rise > 1 {
        // SOURCE: own | interpolate-notes.md "A shorter edge". Only the final doubling has this image budget.
        let width = if short && rise == 2 {
            stages.push(kaiser(SHORT_OUTER, OUTER_BETA, 1, rise, 1));
            SHORT_OUTER
        } else {
            stages.push(fixed(OUTER, edge * source as f64 / middle_rate as f64, 1.0, rise, 1));
            OUTER
        };
        delay += width / 2 * rise;
    }
    FreeRatio::from(stages, delay, tail(delay, source, output))
}

fn lower(sharp: Sharp, source: u64, output: u64, short: bool) -> FreeRatio {
    let edge = band_edge(sharp);
    let mut stages = Vec::new();
    // `rate`: what the moving stage reads; `reach`: half lengths so far, in samples of that rate.
    let (rate, clock, mut reach);
    if source < 2 * output {
        // Too close for a short kernel: its images would fold back. Give it a stream of twice the rate.
        stages.push(sharp_up(sharp, short));
        (rate, clock, reach) = (2 * source, output, sharp.length as u64);
    } else {
        // SOURCE: own | interpolate-notes.md "Close and large ratios". Express both clocks in units of 1/fall Hz.
        let mut fall = 1;
        while source >= 16 * output * fall {
            fall *= 2;
        }
        (rate, clock, reach) = (source, output * fall, if fall > 1 { OUTER as u64 / 2 } else { 0 });
        if fall > 1 {
            stages.push(fixed(OUTER, edge * clock as f64 / rate as f64, fall as f64, 1, fall as usize));
        }
    }
    let stretch = (rate as f64 / (2 * clock) as f64).max(1.0);
    let kernel = Kernel { length: MIDDLE, beta: best_beta(MIDDLE, edge / 2.0), stretch, cut: 1.0 };
    reach += kernel.span() as u64 / 2;
    // SOURCE: own | as in `raise`
    let whole = reach * clock / rate;
    let rest = (reach * clock - whole * rate) as u128;
    stages.push(Stage::Moving(MovingRatio::new(kernel, ratio(rate, 2 * clock), rest * ONE / clock as u128)));
    stages.push(sharp_down(sharp, short));
    let delay = whole as usize + sharp.length / 2;
    // SOURCE: own | interpolate-notes.md "Clock faults". The final fixed stage needs its full span even at positive drift.
    let extra = (sharp.length as f64 * crate::MOST_DRIFT).ceil() as u64;
    FreeRatio::from(stages, delay, tail(delay, source, output) + (extra * source).div_ceil(output) as usize)
}

/// a / b in 64.64 fixed point, rounded.
// SOURCE: own | docs/dsp/interpolate-notes.md "Exact time"
fn ratio(a: u64, b: u64) -> u128 {
    (a as u128 * ONE + b as u128 / 2) / b as u128
}

/// Source samples that bring out the last music sample and the filter's reach behind it.
fn tail(delay: usize, source: u64, output: u64) -> usize {
    (2 * delay as u64 * source).div_ceil(output) as usize + 1
}

#[derive(Clone)]
enum Stage {
    Fixed(FixedRatio),
    Moving(MovingRatio),
}

impl Stage {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        match self {
            Stage::Fixed(s) => s.process(input, output),
            Stage::Moving(s) => s.process(input, output),
        }
    }
    fn reset(&mut self) {
        match self {
            Stage::Fixed(s) => s.reset(),
            Stage::Moving(s) => s.reset(),
        }
    }
    fn max_output(&self, n: usize) -> usize {
        match self {
            Stage::Fixed(s) => s.max_output(n),
            Stage::Moving(s) => s.max_output(n),
        }
    }
}

/// Source samples worked on at a time. Any call is cut into pieces of at most this size.
// SOURCE: own | only bounds memory
const PIECE: usize = 256;

/// Magnitudes outside this range count as silence: NaN, infinity, absurd values, and numbers so small that the processor
/// would slow down on them.
// SOURCE: own | 240 dB over and 1200 dB under full scale
fn clean(x: f64) -> f64 {
    if (1e-60..1e12).contains(&x.abs()) { x } else { 0.0 }
}

/// One channel. Clone it for further channels, which then share the tables, and give all of them the same `set_drift` calls at
/// the same place.
pub struct FreeRatio {
    stages: Vec<Stage>,
    /// `buffers[i]` is the input of stage i.
    buffers: Vec<Vec<f64>>,
    /// Delay of the filters in output samples: a whole number, so that a player can cut it off exactly.
    delay: usize,
    /// Silence to feed at the end until the last music sample has left, in source samples.
    tail: usize,
}

/// By hand, because the copy of an empty buffer has no room, and the copy would then allocate while music runs.
impl Clone for FreeRatio {
    fn clone(&self) -> FreeRatio {
        FreeRatio::from(self.stages.clone(), self.delay, self.tail)
    }
}

impl FreeRatio {
    /// Whether [`FreeRatio::new`] has an answer: unless a rate is 0, or one is more than 16,384 times the other, which
    /// would need tables of hundreds of megabytes.
    // SOURCE: own | interpolate-notes.md "Close and large ratios". Compare without truncation or u32 overflow.
    pub fn offers(source_hz: u32, output_hz: u32) -> bool {
        let (low, high) = (source_hz.min(output_hz), source_hz.max(output_hz));
        low > 0 && u64::from(high) <= (u64::from(low) << 14)
    }

    /// None if the two rates are not offered.
    pub fn new(sharp: Sharp, source_hz: u32, output_hz: u32) -> Option<FreeRatio> {
        Self::make(sharp, source_hz, output_hz, false)
    }

    /// A shorter Kaiser edge with the same clock control and rate range.
    pub fn short(source_hz: u32, output_hz: u32) -> Option<FreeRatio> {
        Self::make(SHORT, source_hz, output_hz, true)
    }

    fn make(sharp: Sharp, source_hz: u32, output_hz: u32, short: bool) -> Option<FreeRatio> {
        // SOURCE: own | interpolate-notes.md "Plan inputs". Reject invalid kernels before building tables.
        if !FreeRatio::offers(source_hz, output_hz) || !(4..=1 << 20).contains(&sharp.length) || !sharp.length.is_multiple_of(4)
            || !(sharp.beta > 0.0 && sharp.beta.is_finite() && band_edge(sharp) < 1.0)
            || !(sharp.cut > 0.0 && sharp.cut <= 1.0) {
            return None;
        }
        // SOURCE: own | interpolate-notes.md "Clock faults". The output can become the lower clock.
        let guard = sharp.cut < 1.0 && (output_hz as f64) < source_hz as f64 * (1.0 + crate::MOST_DRIFT);
        let make = if output_hz >= source_hz && !guard { raise } else { lower };
        Some(make(sharp, source_hz.into(), output_hz.into(), short))
    }

    fn from(stages: Vec<Stage>, delay: usize, tail: usize) -> FreeRatio {
        let mut room = PIECE;
        let mut buffers = Vec::new();
        for stage in &stages {
            buffers.push(Vec::with_capacity(room));
            room = stage.max_output(room);
        }
        FreeRatio { stages, buffers, delay, tail }
    }

    /// Tells the converter that the source clock runs faster than nominal by `drift` (20e-6 is 20 ppm; at most 5 % either
    /// way). The speed glides there evenly in `glide` steps of the inner stage, so the pitch never jumps. Takes effect at
    /// this place in the stream, whatever the block sizes.
    pub fn set_drift(&mut self, drift: f64, glide: u32) {
        for stage in &mut self.stages {
            if let Stage::Moving(moving) = stage {
                moving.set_drift(drift, glide);
            }
        }
    }

    /// Exact place of the inner stage in its input stream, as 64.64 fixed point; for tests and for clock control.
    pub fn position(&self) -> u128 {
        self.stages.iter().find_map(|s| if let Stage::Moving(m) = s { Some(m.position()) } else { None }).unwrap_or(0)
    }
}

impl Resampler for FreeRatio {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        let last = self.stages.len() - 1;
        for piece in input.chunks(PIECE) {
            self.buffers[0].clear();
            self.buffers[0].extend(piece.iter().map(|&x| clean(x)));
            for i in 0..last {
                let (left, right) = self.buffers.split_at_mut(i + 1);
                right[0].clear();
                self.stages[i].process(&left[i], &mut right[0]);
            }
            self.stages[last].process(&self.buffers[last], output);
        }
    }
    fn flush(&mut self, output: &mut Vec<f64>) {
        let mut left = self.tail;
        while left > 0 {
            let n = left.min(PIECE);
            self.process(&[0.0; PIECE][..n], output);
            left -= n;
        }
        self.reset();
    }
    fn reset(&mut self) {
        self.stages.iter_mut().for_each(Stage::reset);
    }
    fn max_output(&self, input_len: usize) -> usize {
        self.stages.iter().fold(input_len, |n, stage| stage.max_output(n))
    }
    fn delay(&self) -> f64 {
        self.delay as f64
    }
}
