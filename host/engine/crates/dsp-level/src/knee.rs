// SPDX-License-Identifier: MIT
//! The quick limiter: back to the full level 0.2 s after a peak, or, with the long hold, after 4 s. Its gain is worked out
//! once per millisecond, so it costs the same small time per sample at every rate.
//!
//! How it works. The signal is cut into steps of 1 ms. The largest sample of a step says which gain it needs. A new lower
//! gain is taken at once and held; then it returns along a smooth curve in 160 ms. A cubic B-spline through the gains of
//! four neighbouring steps gives the gain of every sample.
//!
//! Why nothing gets past. The gain of a sample is a mean of four step gains, and each of the four is kept at or below what
//! the sample's own step needs. The delay of 5 ms is there so that they can be. The final clamp takes only the last bit.

use crate::{spline::Span, volume::silence_if_broken as clean};
use dsp_api::Process;

const DELAY_HOPS: usize = 5;
const RELEASE: usize = 160;

#[derive(Clone, Copy, Debug)]
pub enum Hold {
    /// 40 ms, then 160 ms back: the level returns at once.
    Short,
    /// 4.1 s, longer than a bar of music: the level stands still.
    Long,
}

/// What came in, counted as it comes in, so ahead of the output.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Meter {
    /// Runs of samples beyond full scale.
    pub events: u64,
    /// Samples beyond full scale.
    pub overs: u64,
    /// Largest input, as a factor of full scale.
    pub peak: f64,
}

/// One channel, full scale 1.
pub struct KneeLimiter {
    hold: usize,
    hop: usize,
    audio: Box<[f64]>,
    cursor: usize,
    peak: f64,
    prior_peak: f64,
    recent: [f64; 3],
    envelope: Envelope,
    knots: [f64; 4],
    span: Span,
    meter: Meter,
    over: bool,
}

struct Envelope {
    start: f64,
    age: usize,
}

impl Envelope {
    const REST: Self = Self { start: 1., age: 0 };

    fn step(&mut self, demand: f64, hold: usize) -> f64 {
        self.age = (self.age + 1).min(hold + RELEASE);
        let returning = if self.age <= hold {
            self.start
        } else if self.age == hold + RELEASE {
            1.
        } else {
            let t = (self.age - hold) as f64 / RELEASE as f64;
            self.start + (1. - self.start) * (t * t * (3. - 2. * t))
        };
        if demand <= returning {
            self.start = demand;
            self.age = 0;
            demand
        } else {
            returning
        }
    }
}

/// The gain a step with this peak needs. The knee is as wide as the *next* step's over, at most 1/8, so a signal that
/// stays below full scale never meets it.
fn demand(peak: f64, next: f64) -> f64 {
    let w = (next - 1.).clamp(0., 0.125);
    let inside = w - (peak - 1.).abs();
    let excess = if inside > 0. {
        inside * (inside / w) * 0.25
    } else { 0. };
    (peak.max(1.) + excess).recip()
}

impl KneeLimiter {
    pub fn new(rate_hz: u32, hold: Hold) -> Self {
        let hop = ((rate_hz as usize + 500) / 1000).max(1);
        let hold = match hold { Hold::Short => 40, Hold::Long => 4100 };
        Self {
            hold, hop,
            audio: vec![0.; DELAY_HOPS * hop].into_boxed_slice(),
            cursor: 0, peak: 0., prior_peak: 0.,
            recent: [1.; 3], envelope: Envelope::REST,
            knots: [1.; 4], span: Span::new([1.; 4]),
            meter: Meter::default(), over: false,
        }
    }

    pub fn meter(&self) -> Meter {
        self.meter
    }

    fn advance(&mut self) {
        let needed = demand(self.prior_peak, self.peak);
        self.prior_peak = self.peak;
        self.peak = 0.;
        let bound = self.recent.iter().copied().fold(needed, f64::min);
        self.recent.rotate_left(1);
        self.recent[2] = needed;

        self.knots.rotate_left(1);
        self.knots[3] = self.envelope.step(bound, self.hold - self.recent.len());
        self.span = Span::new(self.knots);
    }

    fn detect(&mut self, input: &[f64]) {
        let mut peak: f64 = 0.;
        for &x in input {
            let v = clean(x).abs();
            if v > peak { peak = v; }
        }
        self.peak = self.peak.max(peak);
        self.meter.peak = self.meter.peak.max(peak);
        if peak <= 1. {
            self.over = false;
            return;
        }
        for &x in input {
            let v = clean(x).abs();
            if v > 1. {
                self.meter.overs = self.meter.overs.saturating_add(1);
                if !self.over {
                    self.meter.events = self.meter.events.saturating_add(1);
                }
            }
            self.over = v > 1.;
        }
    }

    fn render(&mut self, part: &mut [f64], pos: usize) {
        let line = &mut self.audio[self.cursor..self.cursor + part.len()];
        if let Some(g) = self.span.constant() {
            for (x, slot) in part.iter_mut().zip(line) {
                let delayed = std::mem::replace(slot, clean(*x));
                *x = (delayed * g).clamp(-1., 1.);
            }
        } else {
            let step = 1. / self.hop as f64;
            for (i, (x, slot)) in part.iter_mut().zip(line).enumerate() {
                let delayed = std::mem::replace(slot, clean(*x));
                let g = self.span.at((pos + i) as f64 * step);
                *x = (delayed * g).clamp(-1., 1.);
            }
        }
    }
}

impl Process for KneeLimiter {
    fn process(&mut self, mut block: &mut [f64]) {
        while !block.is_empty() {
            let pos = self.cursor % self.hop;
            let n = block.len().min(self.hop - pos);
            let (part, rest) = block.split_at_mut(n);
            self.detect(part);
            self.render(part, pos);
            self.cursor += n;
            if pos + n == self.hop {
                self.advance();
                if self.cursor == self.audio.len() { self.cursor = 0; }
            }
            block = rest;
        }
    }

    fn delay(&self) -> usize { self.audio.len() }

    fn reset(&mut self) {
        self.audio.fill(0.);
        self.cursor = 0;
        self.peak = 0.;
        self.prior_peak = 0.;
        self.recent = [1.; 3];
        self.envelope = Envelope::REST;
        self.knots = [1.;4];
        self.span = Span::new(self.knots);
        self.meter = Meter::default();
        self.over = false;
    }
}
