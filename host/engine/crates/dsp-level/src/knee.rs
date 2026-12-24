// SPDX-License-Identifier: MIT
//! The quick limiter, back to the full level 0.2 s after a peak, the steady one, which keeps it down for 4 s, and the one that keeps it down until the stream ends. The gain is
//! worked out once per millisecond, so it costs the same small time per sample at every rate.
//!
//! How it works. The signal is cut into steps of 1 ms. The largest sample of a step says which gain it needs. The lowest gain
//! needed in the last 40 ms holds; when it runs out, the gain returns along a smooth curve in 160 ms. A cubic B-spline through
//! the gains of four neighbouring steps gives the gain of every sample.
//!
//! Why nothing gets past. The gain of a sample is a mean of four step gains, and each of the four is kept at or below what
//! the sample's own step needs. The delay of 5 ms is there so that they can be. The final clamp takes only the last bit.

use crate::{spline::Span, volume::silence_if_broken as clean};
use dsp_api::Process;

const DELAY_HOPS: usize = 5;
const RELEASE: usize = 160;
/// The gain that a step needs holds for 40 more: longer than the 25 ms between two crests of a 20 Hz tone.
/// SOURCE: own | docs/dsp/level-notes.md "Quick limiter"
const HOLD: usize = 41;
/// What `Memory` works in, 0.1 s, and how many of them it looks back.
/// SOURCE: own | docs/dsp/level-notes.md "Holding a tone"
/// SOURCE: public | a reduction by a lasting tone is still there 4 s later:
/// Sautium, HQPlayer atlas, "Level tests" of the filter pages (CC BY 4.0), https://sautium.net/hqplayer/atlas/method/
const BLOCK: usize = 100;
const BLOCKS: usize = 41;

#[derive(Clone, Copy, Debug)]
pub enum Hold {
    /// 40 ms, then 160 ms back: the level returns at once.
    Short,
    /// 4.1 s, longer than a bar of music, after every peak: the level stands still.
    Long,
    /// For good: only `reset` or a new limiter gives the level back.
    Always,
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
    hop: usize,
    audio: Box<[f64]>,
    cursor: usize,
    peak: f64,
    prior_peak: f64,
    envelope: Envelope,
    memory: Option<Memory>,
    knots: [f64; 4],
    span: Span,
    meter: Meter,
    over: bool,
}

/// The gain of a step: the lowest that it or one of the 40 before it needs, or on its way back from there. The lowest is
/// looked up anew at each step; a clock started at the lowest would run out between the crests of a low tone.
/// SOURCE: own | docs/dsp/level-notes.md "Quick limiter"
struct Envelope {
    needed: [f64; HOLD],
    at: usize,
    start: f64,
    age: usize,
}

impl Envelope {
    const REST: Self = Self { needed: [1.; HOLD], at: 0, start: 1., age: 0 };

    fn step(&mut self, needed: f64, kept: f64) -> f64 {
        self.needed[self.at] = needed;
        self.at = (self.at + 1) % HOLD;
        let bound = self.needed.iter().copied().fold(kept, f64::min);
        self.age = (self.age + 1).min(RELEASE);
        let t = self.age as f64 / RELEASE as f64;
        let returning = if t == 1. { 1. } else { self.start + (1. - self.start) * (t * t * (3. - 2. * t)) };
        if bound <= returning {
            self.start = bound;
            self.age = 0;
            bound
        } else {
            returning
        }
    }
}

/// Keeps every gain that was needed for the block it came in and `BLOCKS` more.
/// SOURCE: own | docs/dsp/level-notes.md "Holding a tone"
struct Memory {
    /// Nothing is ever forgotten.
    always: bool,
    /// The lowest gain of each of the last blocks.
    seen: [f64; BLOCKS],
    /// The lowest of `seen`.
    kept: f64,
    now: f64,
    block: usize,
    step: usize,
}

impl Memory {
    const REST: Self = Self { always: false, seen: [1.; BLOCKS], kept: 1., now: 1., block: 0, step: 0 };
    const ALWAYS: Self = Self { always: true, ..Self::REST };

    fn step(&mut self, needed: f64) -> f64 {
        self.now = self.now.min(needed);
        let kept = self.kept.min(self.now);
        if self.always {
            self.kept = kept;
            return kept;
        }
        self.step += 1;
        if self.step == BLOCK {
            self.seen[self.block] = self.now;
            self.kept = self.seen.iter().copied().fold(1., f64::min);
            self.block = (self.block + 1) % BLOCKS;
            (self.now, self.step) = (1., 0);
        }
        kept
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
        Self {
            hop,
            audio: vec![0.; DELAY_HOPS * hop].into_boxed_slice(),
            cursor: 0, peak: 0., prior_peak: 0.,
            envelope: Envelope::REST,
            memory: match hold { Hold::Short => None, Hold::Long => Some(Memory::REST), Hold::Always => Some(Memory::ALWAYS) },
            knots: [1.; 4], span: Span::new([1.; 4]),
            meter: Meter::default(), over: false,
        }
    }

    pub fn meter(&self) -> Meter {
        self.meter
    }

    /// The gain of the next sample that comes out.
    pub fn gain(&self) -> f64 {
        self.span.at((self.cursor % self.hop) as f64 / self.hop as f64)
    }

    /// Where the gain goes if nothing louder follows, with `Hold::Always`: the lowest gain that any input so far needed.
    /// The other two let go again after their time.
    pub fn target(&self) -> f64 {
        let kept = self.memory.as_ref().map_or(1., |m| m.kept.min(m.now));
        kept.min(demand(self.prior_peak, self.peak)).min(demand(self.peak, 0.))
    }

    fn advance(&mut self) {
        let needed = demand(self.prior_peak, self.peak);
        self.prior_peak = self.peak;
        self.peak = 0.;
        let kept = self.memory.as_mut().map_or(1., |m| m.step(needed));
        self.knots.rotate_left(1);
        self.knots[3] = self.envelope.step(needed, kept);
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
        self.envelope = Envelope::REST;
        self.memory = self.memory.as_ref().map(|m| if m.always { Memory::ALWAYS } else { Memory::REST });
        self.knots = [1.;4];
        self.span = Span::new(self.knots);
        self.meter = Meter::default();
        self.over = false;
    }
}
