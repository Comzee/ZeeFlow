// SPDX-License-Identifier: MIT
//! The look-ahead limiter: for PCM output, and with other settings for the input of a DSD modulator.
//!
//! It turns the level down smoothly *before* a peak arrives, instead of bending the peak. While nothing passes the
//! threshold the output is the input, bit for bit, `delay()` samples later.
//!
//! How it works. The signal is cut into short steps (about 48000 a second at any rate). For each step:
//! 1. `over`: how many dB the largest sample is above the threshold, 0 when it is not;
//! 2. `held`: the largest `over` of the last `reach` steps;
//! 3. `turn_down`: follows `held` at once when it rises, waits when it falls, then lets go slowly;
//! 4. a weighted mean of the last `reach - 3` values of `turn_down` makes a smooth curve;
//! 5. a cubic B-spline through the gains of four neighbouring steps gives the gain of every sample.
//!
//! Why nothing gets past. Every value that enters the gain of a sample, through 5 and 4, is a `turn_down` whose
//! window (2) contains that sample's own step. A mean of numbers that are all large enough is large enough. That holds for
//! 4 because the weights are positive with sum 1, and for 5 because a B-spline is a mean of its control points.

use dsp_api::{LinkedProcess, Process};
use crate::lanes::{dot, largest};
use crate::units::{db_to_gain, gain_to_db};
use crate::volume::silence_if_broken;

/// `Limiter::new` takes one of the presets, or your own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LimiterSettings {
    /// Largest output, as a sample value. Never passed.
    pub ceiling: f64,
    /// Level above which the limiter acts, at most `ceiling`. A lasting level is brought down to this;
    /// between the two only short peaks pass.
    pub threshold: f64,
    /// How long a peak may stay between threshold and ceiling (time constant). No effect when the two are equal.
    pub grace_ms: f64,
    /// Length of the smooth way down before a peak; also the delay, but for three steps.
    pub lookahead_ms: f64,
    /// The level stays down for as long as the limiter has been busy lately, within these limits, and then takes about
    /// as long to come back. One stray peak is over at once; a track that is over all the time gets a steady level.
    pub hold_ms: (f64, f64),
}

impl LimiterSettings {
    /// PCM output: nothing passes 0 dBFS.
    pub const PCM: Self = Self { ceiling: 1.0, threshold: 1.0, grace_ms: 0.0, lookahead_ms: 5.0, hold_ms: (50.0, 5000.0) };

    /// Input of a DSD modulator that takes 1.0 as 50 % modulation: never more than that.
    pub const MODULATOR: Self = Self::PCM;

    /// The same, but short peaks may reach the most the SACD format allows, 20/28 of full modulation (+3.10 dB).
    /// Only for a modulator that is stable up to there.
    pub const MODULATOR_WITH_PEAKS: Self = Self { ceiling: 20.0 / 14.0, grace_ms: 20.0, ..Self::PCM };

    /// The same limiter for a signal in other units, for instance `scaled(0.5)` where 0.5 stands for 50 % modulation,
    /// or a little under 1 to leave room for the noise a shaper adds.
    pub fn scaled(self, factor: f64) -> Self { Self { ceiling: self.ceiling * factor, threshold: self.threshold * factor, ..self } }

    /// Senseless numbers must not make it louder: a ceiling that is none lets nothing through, a threshold that is none, or
    /// above the ceiling, is the ceiling. The times have their limits in `GainRider::new`.
    fn made_safe(self) -> Self {
        let usable = |x: f64| x.is_finite() && x > 0.0;
        let ceiling = if usable(self.ceiling) { self.ceiling } else { 0.0 };
        let highest = if ceiling > 0.0 { ceiling } else { 1.0 };
        let threshold = if usable(self.threshold) { self.threshold.min(highest) } else { highest };
        Self { ceiling, threshold, lookahead_ms: self.lookahead_ms.min(MOST_LOOKAHEAD_MS), ..self }
    }
}

/// Longer than this is a mistake, and would only take memory.
const MOST_LOOKAHEAD_MS: f64 = 1000.0;

/// The gain is worked out at least this often. A step is the largest power of two of samples that allows it.
const STEPS_PER_SECOND: u32 = 44_100;

/// A peak this close to the present reduction renews the hold, so that a steady tone gets a constant gain.
const RENEW_DB: f64 = 0.1;

/// How fast a busy spell is forgotten once the level is back up, against how fast it grew. Peaks that keep coming,
/// one on every beat say, so add up to one long spell and a steady level.
const FORGET: f64 = 0.1;

/// The way back aims this far past 0 dB, so that it arrives.
const RELEASE_PAST_DB: f64 = 0.05;

/// The last `len` values in order, oldest first, always as one slice.
struct Recent { data: Vec<f64>, len: usize, at: usize }

impl Recent {
    fn new(len: usize) -> Self { Recent { data: vec![0.0; 2 * len], len, at: 0 } }
    fn push(&mut self, value: f64) {
        self.data[self.at] = value;
        self.data[self.at + self.len] = value;
        self.at = (self.at + 1) % self.len;
    }
    fn all(&self) -> &[f64] { &self.data[self.at..self.at + self.len] }
    fn clear(&mut self) { self.data.fill(0.0); self.at = 0; }
}

/// The part that decides the gain, once per step. Works in dB of reduction, 0 = none.
struct GainRider {
    margin_db: f64,      // ceiling above threshold
    grace: f64,          // share of the way to the threshold taken per step
    hold: (f64, f64),    // steps
    weights: Vec<f64>,
    over: Recent,
    held: f64,
    turn_down: Recent,
    constant: usize,
    smoothed: f64,
    now_db: f64,
    busy: f64,           // steps the level has been down lately
    patience: f64,       // steps the level stays down, and time constant of its return
    wait: f64,           // steps until the level may rise
    points: [f64; 4],    // gains, oldest first
    deepest_db: f64,
}

impl GainRider {
    fn new(s: &LimiterSettings, step_rate: f64) -> Self {
        let steps = |ms: f64| ms * 1e-3 * step_rate;
        let smooth = steps(s.lookahead_ms).ceil().max(1.0) as usize;
        GainRider {
            margin_db: gain_to_db(s.ceiling / s.threshold).max(0.0),
            grace: if s.grace_ms > 0.0 { 1.0 - (-1.0 / steps(s.grace_ms)).exp() } else { 1.0 },
            hold: (steps(s.hold_ms.0).max(1.0), steps(s.hold_ms.1).max(1.0)),
            weights: slope_weights(smooth),
            over: Recent::new(smooth + 3),
            held: 0.0, turn_down: Recent::new(smooth), constant: smooth, smoothed: 0.0,
            now_db: 0.0, busy: 0.0, patience: 1.0, wait: 0.0, points: [1.0; 4], deepest_db: 0.0,
        }
    }

    fn step(&mut self, over_db: f64) {
        // SOURCE: common | sliding maximum with rescan only on eviction of a possible maximum
        let oldest = self.over.all()[0];
        self.over.push(over_db);
        self.held = if oldest == self.held && over_db < oldest {
            largest(self.over.all())
        } else {
            self.held.max(over_db)
        };
        let held = self.held;
        let previous = self.now_db;

        let down = self.now_db > 0.0 || held > 0.0;
        self.busy = (self.busy + if down { 1.0 } else { -FORGET }).clamp(0.0, self.hold.1);
        if held > 0.0 && held >= self.now_db - RENEW_DB {
            self.patience = self.busy.max(self.hold.0);
            self.wait = self.patience;
        }

        if held > self.now_db {
            self.now_db += (held - self.now_db) * self.grace;
        } else if self.wait > 0.0 {
            self.wait -= 1.0;
        } else if self.now_db > 0.0 {
            self.now_db = ((self.now_db + RELEASE_PAST_DB) * (-1.0 / self.patience).exp() - RELEASE_PAST_DB).max(held).max(0.0);
        }
        self.now_db = self.now_db.max(held - self.margin_db);

        self.turn_down.push(self.now_db);
        // SOURCE: own | docs/dsp/level-notes.md "Constant windows". Reuse only identical input windows.
        let gain = if self.now_db == previous && self.constant == self.weights.len() {
            self.points[3]
        } else {
            self.constant = if self.now_db == previous { self.constant + 1 } else { 1 };
            self.smoothed = dot(&self.weights, self.turn_down.all());
            db_to_gain(-self.smoothed)
        };
        self.deepest_db = self.deepest_db.max(self.smoothed);
        self.points = [self.points[1], self.points[2], self.points[3], gain];
    }

    /// The gain over one step as a cubic in 0..1.
    fn cubic(&self) -> [f64; 4] {
        let [a, b, c, d] = self.points;
        [b + (a - 2.0 * b + c) / 6.0, (c - a) / 2.0, (a - 2.0 * b + c) / 2.0, (d - a + 3.0 * (b - c)) / 6.0]
    }

    fn reset(&mut self) {
        self.over.clear();
        self.turn_down.clear();
        (self.held, self.constant, self.smoothed, self.patience) = (0.0, self.weights.len(), 0.0, 1.0);
        (self.now_db, self.busy, self.wait, self.points) = (0.0, 0.0, 0.0, [1.0; 4]);
    }
}

/// Weights of the running mean: the slope of a smooth step, positive, sum 1.
fn slope_weights(len: usize) -> Vec<f64> {
    let slope = |i: usize| { let x = (i as f64 + 0.5) / len as f64; (x * (1.0 - x)).powi(2) };
    let sum: f64 = (0..len).map(slope).sum();
    (0..len).map(|i| slope(i) / sum).collect()
}

/// Several channels under one gain, so that the stereo image stands still.
pub struct LinkedLimiter {
    settings: LimiterSettings,
    rider: GainRider,
    gain: [f64; 4],
    delayed: Vec<Vec<f64>>,
    step: usize,
    at: usize,           // place in `delayed`
    peak: f64,           // of the step under way
    quiet: usize,        // steps since the last over
    apart: usize,        // steps between overs that count as two events
    events: u64,
}

impl LinkedLimiter {
    pub fn new(rate_hz: u32, channels: usize, settings: LimiterSettings) -> Self {
        let settings = settings.made_safe();
        let ratio = (rate_hz / STEPS_PER_SECOND).max(1);
        let step = 1usize << ratio.ilog2();
        let rider = GainRider::new(&settings, rate_hz as f64 / step as f64);
        let delay = rider.over.len * step;
        let apart = rider.hold.0 as usize;
        let mut new = LinkedLimiter { settings, gain: [0.0; 4], delayed: vec![vec![0.0; delay]; channels], step, at: 0, peak: 0.0, quiet: apart, apart, events: 0, rider };
        new.gain = new.rider.cubic();
        new
    }

    /// One slice for each channel given to `new`, all of one length, in the same order every time. What does not fit that
    /// (a channel too many, the rest of a longer one) comes out silent, because nothing limits it.
    pub fn process(&mut self, channels: &mut [&mut [f64]]) {
        let len = channels.iter().map(|c| c.len()).min().unwrap_or(0);
        let known = self.delayed.len();
        for (i, channel) in channels.iter_mut().enumerate() {
            channel[if i < known { len } else { 0 }..].fill(0.0);
        }
        let mut done = 0;
        while done < len {
            let phase = self.at % self.step;
            let n = (self.step - phase).min(len - done);
            // SOURCE: own | docs/dsp/level-notes.md "Missing lanes". Every delay line advances with the shared clock.
            for line in self.delayed.iter_mut().skip(channels.len()) {
                line[self.at..self.at + n].fill(0.0);
            }
            let already_over = self.peak > self.settings.threshold;
            for (channel, delayed) in channels.iter_mut().zip(&mut self.delayed) {
                let block = &mut channel[done..done + n];
                let delayed = &mut delayed[self.at..self.at + n];
                self.peak = self.peak.max(swap_in(block, delayed));
                apply(block, &self.gain, phase, self.step, self.settings.ceiling);
            }
            // SOURCE: own | docs/dsp/level-notes.md "Missing lanes". Report even the last partial step immediately.
            if !already_over && self.peak > self.settings.threshold && self.quiet >= self.apart {
                self.events = self.events.saturating_add(1);
            }
            done += n;
            self.at += n;
            if phase + n == self.step { self.end_of_step(); }
        }
    }

    fn end_of_step(&mut self) {
        let is_over = self.peak > self.settings.threshold;
        let over_db = if is_over { gain_to_db((self.peak / self.settings.threshold).min(f64::MAX)) } else { 0.0 };
        if is_over {
            self.quiet = 0;
        } else {
            self.quiet = self.quiet.saturating_add(1);
        }
        self.peak = 0.0;
        self.rider.step(over_db);
        self.gain = self.rider.cubic();
        if self.at == self.rider.over.len * self.step { self.at = 0; }
    }

    /// Forgets the signal; the counters stay.
    pub fn reset(&mut self) {
        self.rider.reset();
        self.gain = self.rider.cubic();
        for d in &mut self.delayed { d.fill(0.0); }
        (self.at, self.peak, self.quiet) = (0, 0.0, self.apart);
    }

    pub fn delay(&self) -> usize { self.rider.over.len * self.step }

    /// Times the signal went over the threshold. Overs closer together than the shortest hold are one event.
    pub fn events(&self) -> u64 { self.events }

    /// The most the level was turned down so far, in dB. Lower the volume by this much and the same music passes untouched.
    pub fn deepest_db(&self) -> f64 { self.rider.deepest_db }

    /// Is the level down at the moment?
    pub fn active(&self) -> bool { self.rider.points.iter().any(|&g| g != 1.0) }

    pub fn clear_counters(&mut self) { (self.events, self.rider.deepest_db) = (0, 0.0); }
}

/// Puts `block` into the delay line, takes the old content out, and returns the largest magnitude put in.
#[inline]
fn swap_in(block: &mut [f64], delayed: &mut [f64]) -> f64 {
    for x in block.iter_mut() { *x = silence_if_broken(*x); }
    let peak = largest(block);
    block.swap_with_slice(delayed);
    peak
}

#[inline]
fn apply(block: &mut [f64], g: &[f64; 4], phase: usize, step: usize, ceiling: f64) {
    let per_sample = 1.0 / step as f64;
    for (i, x) in block.iter_mut().enumerate() {
        let u = (phase + i) as u32 as f64 * per_sample;
        let y = *x * (g[0] + u * (g[1] + u * (g[2] + u * g[3])));
        // Touches the last bit, where the arithmetic above was rounded up; more only for peaks thousands of dB over.
        let y = if y > ceiling { ceiling } else { y };
        *x = if y < -ceiling { -ceiling } else { y };
    }
}

impl LinkedProcess for LinkedLimiter {
    fn process(&mut self, channels: &mut [&mut [f64]]) { self.process(channels) }
    fn reset(&mut self) { self.reset() }
    fn delay(&self) -> usize { self.delay() }
}

/// One channel by itself.
pub struct Limiter(LinkedLimiter);

impl Limiter {
    pub fn new(rate_hz: u32, settings: LimiterSettings) -> Self { Limiter(LinkedLimiter::new(rate_hz, 1, settings)) }
    pub fn events(&self) -> u64 { self.0.events() }
    pub fn deepest_db(&self) -> f64 { self.0.deepest_db() }
    pub fn active(&self) -> bool { self.0.active() }
    pub fn clear_counters(&mut self) { self.0.clear_counters() }
}

impl Process for Limiter {
    fn process(&mut self, block: &mut [f64]) { self.0.process(&mut [block]) }
    fn reset(&mut self) { self.0.reset() }
    fn delay(&self) -> usize { self.0.delay() }
}
