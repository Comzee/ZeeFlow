// SPDX-License-Identifier: MIT
//! Finds samples that were cut off at a ceiling, and peaks that a limiter pressed against one.

use crate::dsp::{family, sane};

/// Two values this close count as equal: two steps of 16 bits, so that dither after the clipping does not hide it.
/// SOURCE: own | docs/dsp/source-care-notes.md "Declipping"
pub const SAME: f64 = 2.01 / 32768.0;
/// A cut-off top is left and entered with a step; a natural top of three samples or more is not. If a parabola has three
/// samples within `SAME` of the first, the next is at most 6 times `SAME` lower, with 16-bit dither on all of them 9 times.
/// SOURCE: own | docs/dsp/source-care-notes.md "Declipping"
const STEP: f64 = 12.0 * SAME;
/// Shortest run of equal samples taken as clipping. SOURCE: own | docs/dsp/source-care-notes.md "Declipping"
const RUN: usize = 3;
/// Longest, in samples at the base rate (2.9 ms): longer flat tops are square waves or silence, not cut-off music.
/// SOURCE: own | docs/dsp/source-care-notes.md "Declipping"
const LONGEST: usize = 128;
/// Runs at one level before the level is believed to be a ceiling. SOURCE: own | docs/dsp/source-care-notes.md "Declipping"
const PROOF: u32 = 3;

/// One cut-off top.
#[derive(Clone, Copy, Debug)]
pub struct Run {
    pub start: u64,
    pub len: usize,
    pub level: f64,
}

/// What is known of one side: the ceiling, once proven, and the last other level at which a run was found. A stray flat top
/// lower down does not make it forget the ceiling; the first sample above it does, for nothing passes a ceiling.
#[derive(Clone, Copy, Default)]
struct Side {
    ceiling: Option<f64>,
    level: f64,
    runs: u32,
    samples: u64,
}

/// One channel's search for flat tops.
pub struct ClipFinder {
    longest: usize,
    clock: u64,
    before: f64,
    top: f64,
    prev: f64,
    len: usize,
    loudest: f64,
    sides: [Side; 2], // positive and negative
    runs: u64,
    samples: u64,
}

impl ClipFinder {
    pub fn new(rate: u32) -> Self {
        let longest = LONGEST * family(rate).1 as usize;
        // Nothing is known before the first sample: NaN fails every test in `cut_off`.
        ClipFinder { longest, clock: 0, before: f64::NAN, top: 0.0, prev: f64::NAN, len: 0, loudest: 0.0, sides: [Side::default(); 2], runs: 0, samples: 0 }
    }

    pub fn push(&mut self, x: &[f64], mut found: impl FnMut(Run)) {
        for &v in x {
            let v = sane(v);
            if self.len > 0 && (v - self.top).abs() <= SAME {
                self.len += 1;
            } else {
                if self.len >= RUN && self.len <= self.longest {
                    if let Some(run) = self.cut_off(v) {
                        found(run);
                    }
                }
                (self.before, self.top, self.len) = (self.prev, v, 1);
                let ceiling = &mut self.sides[(v < 0.0) as usize].ceiling;
                *ceiling = ceiling.filter(|level| v.abs() <= level + 2.0 * SAME);
            }
            self.loudest = self.loudest.max(v.abs());
            self.prev = v;
            self.clock += 1;
        }
    }

    /// The run that `after` ended: a cut-off top, or just a flat stretch?
    fn cut_off(&mut self, after: f64) -> Option<Run> {
        let side = self.top.signum();
        let level = self.top.abs();
        let (up, down) = (level - side * self.before, level - side * after);
        // Both sides must fall away, one of them steeply; a jump from the opposite ceiling is a square wave's.
        let cut = up > SAME && down > SAME && up.max(down) > STEP && up.min(down) < 1.5 * level;
        // Music is cut at its loudest. SOURCE: own | docs/dsp/source-care-notes.md "Declipping"
        if !cut || level < 0.7 * self.loudest {
            return None;
        }
        let same = |other: f64| (other - level).abs() <= 2.0 * SAME;
        let s = &mut self.sides[(side < 0.0) as usize];
        if s.ceiling.is_some_and(same) {
            self.runs += 1;
            self.samples += self.len as u64;
        } else {
            // In noise three samples in a row are equal now and then, but not again and again at one level.
            if !same(s.level) {
                (s.level, s.runs, s.samples) = (level, 0, 0);
            }
            s.runs += 1;
            s.samples += self.len as u64;
            if s.runs == PROOF {
                self.runs += PROOF as u64;
                self.samples += s.samples;
                *s = Side { ceiling: Some(s.level), ..Side::default() };
            }
        }
        Some(Run { start: self.clock - self.len as u64, len: self.len, level })
    }

    /// Whether this sample lies on a proven ceiling.
    pub fn is_clipped(&self, x: f64) -> bool {
        self.sides[(x < 0.0) as usize].ceiling.is_some_and(|level| (x.abs() - level).abs() <= SAME)
    }

    /// Whether either side has a proven ceiling.
    pub fn is_proven(&self) -> bool {
        self.sides.iter().any(|s| s.ceiling.is_some())
    }

    /// Runs at levels that proved to be a ceiling, and the samples in them.
    pub fn runs(&self) -> u64 {
        self.runs
    }

    pub fn samples(&self) -> u64 {
        self.samples
    }

    pub fn reset(&mut self) {
        let longest = self.longest;
        *self = ClipFinder { longest, ..ClipFinder::new(48_000) };
    }
}

/// Peak statistics of 10 ms blocks: the mark a limiter leaves is a crowd of peaks at one level with few just below.
/// The gain a limiter applied is not in the file; the crowd tells only how far peaks went over on average.
pub struct PileUp {
    block: usize,
    fill: usize,
    peak: f64,
    energy: f64,
    shape: f64,       // sample SHAPE before the peak, relative to the peak, without its sign
    past: Vec<f64>,   // the last SHAPE samples
    at: usize,
    bins: Vec<Crowd>, // block peaks in steps of 0.05 dB below full scale + 6 dB
}

/// Block peaks of one level: how many, and the sum and square sum of their shapes.
#[derive(Clone, Copy, Default)]
struct Crowd {
    count: u32,
    sum: f64,
    square: f64,
    tonal: u32,
}

/// What the crowd says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limiting {
    /// The level the peaks were pressed to.
    pub ceiling: f64,
    /// How far they would have gone over it on average, dB, at most [`MAX_LIFT_DB`].
    pub mean_excess_db: f64,
}

/// Histogram of block peaks: 0.05 dB a step, from +6 dBFS down. SOURCE: own | docs/dsp/source-care-notes.md "Limited masters"
const STEPS_PER_DB: f64 = 20.0;
const TOP_DB: f64 = 6.0;
/// A drum machine or a steady tone also has all its peaks at one level, but there every peak is the same; a limiter
/// presses different ones to it. So the sample 0.73 ms before the peak must vary, relative to the peak, by this much
/// (standard deviation; repeating sounds under 0.01). Without the sign: the two peaks of a sawtooth or a square wave
/// differ in nothing else. SOURCE: own | docs/dsp/source-care-notes.md "Limited masters", design/steady_check.py
const SHAPE: usize = 32;
const VARIETY: f64 = 0.1;
/// Largest lift the repair may make. SOURCE: own | docs/dsp/source-care-notes.md "Limited masters", design/delimit_study.py
pub const MAX_LIFT_DB: f64 = 2.0;

impl PileUp {
    pub fn new(rate: u32) -> Self {
        PileUp {
            block: rate as usize / 100,
            fill: 0,
            peak: 0.0,
            energy: 0.0,
            shape: 0.0,
            past: vec![0.0; SHAPE * family(rate).1 as usize],
            at: 0,
            bins: vec![Crowd::default(); 2000],
        }
    }

    pub fn push(&mut self, x: &[f64]) {
        for &v in x {
            let v = sane(v);
            self.energy += v * v;
            if v.abs() > self.peak {
                (self.peak, self.shape) = (v.abs(), (self.past[self.at] / v).abs());
            }
            self.past[self.at] = v;
            self.at = (self.at + 1) % self.past.len();
            self.fill += 1;
            if self.fill == self.block {
                let below = (TOP_DB - crate::dsp::db(self.peak)) * STEPS_PER_DB;
                let last = self.bins.len() - 1;
                let bin = &mut self.bins[(below.max(0.0) as usize).min(last)];
                // SOURCE: own | docs/dsp/source-care-notes.md "Sweeps". A gliding sine changes shape but keeps its crest factor.
                let ratio = self.energy / self.block as f64;
                let power = self.peak * self.peak;
                let tonal = (ratio - 0.5 * power).abs() < 0.05 * power;
                bin.count = bin.count.saturating_add(1);
                bin.sum += self.shape;
                bin.square += self.shape * self.shape;
                bin.tonal = bin.tonal.saturating_add(tonal as u32);
                self.energy = 0.0;
                (self.fill, self.peak, self.shape) = (0, 0.0, 0.0);
            }
        }
    }

    /// The limiter's ceiling and the mean excess, if the file bears its mark.
    /// SOURCE: own | docs/dsp/source-care-notes.md "Limited masters" (exponential tail: common | mean excess of a peaks-over-threshold model)
    pub fn limiting(&self) -> Option<Limiting> {
        let first = self.bins.iter().position(|b| b.count > 0)?;
        let bins = |from: usize, to: usize| &self.bins[from.min(self.bins.len())..to.min(self.bins.len())];
        let sum = |from: usize, to: usize| bins(from, to).iter().map(|b| b.count as f64).sum::<f64>();
        let at = sum(first, first + 2); // 0.05 to 0.1 dB
        let just_below = sum(first + 2, first + 12); // the 0.5 dB under it
        let below = sum(first + 2, first + 62); // the 3 dB under it
        if at < 20.0 || at < just_below {
            return None;
        }
        let crowd = bins(first, first + 2);
        // SOURCE: own | docs/dsp/source-care-notes.md "Sweeps". Overflow bins pool unrelated levels.
        if first == 0 || first + 2 >= self.bins.len() || crowd.iter().map(|b| b.tonal as f64).sum::<f64>() >= 0.9 * at {
            return None;
        }
        let mean = crowd.iter().map(|b| b.sum).sum::<f64>() / at;
        if crowd.iter().map(|b| b.square).sum::<f64>() / at - mean * mean < VARIETY * VARIETY {
            return None;
        }
        let thinning = ((at + below) / at).ln() / 3.0; // per dB
        let mean_excess_db = (0.7 / thinning.max(1e-3)).min(MAX_LIFT_DB);
        Some(Limiting { ceiling: crate::dsp::from_db(TOP_DB - first as f64 / STEPS_PER_DB), mean_excess_db })
    }
}
