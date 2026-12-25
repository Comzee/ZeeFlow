// SPDX-License-Identifier: MIT
//! The limiter: peaks go above hearing, and only what does not fit there turns the music down, for all channels alike.
//!
//! In steps of half a millisecond:
//! 1. a new step comes in, below 300 kHz with the points between its samples (`finer.rs`); the look-ahead is seven steps where there is room above hearing;
//! 2. each channel by itself: `find` the peaks over the limit, `settle` the pulses that take them down (`relief.rs`);
//! 3. too much ultrasound, or too much work: the limit of the whole look-ahead goes up a little, and 2 again (`Level`);
//! 4. the oldest step is final. What it needs is its limit, or its real peak if that is higher; from the needs of its neighbours comes a smooth gain
//!    that brings every sample to full scale or below (`Curve`).
//!
//! Step 4 measures, it does not trust: whatever 2 and 3 have done, nothing gets past. The last thing is a clamp, for what rounding leaves.
//!
//! What starts all this is a sample over full scale; for a second from then on the points between the samples count as well. Music whose samples fit
//! passes bit for bit.

use crate::finer::{self, Finer};
use crate::level::{Curve, Level, db_to_gain, gain_to_db};
use crate::pulse::{self, PULSE, Shape};
use crate::relief::{Channel, Pulse, Work, largest};
use dsp_api::LinkedProcess;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Largest output, as a sample value. Never passed.
    pub ceiling: f64,
    /// The most that the pulses may have over the look-ahead of 3.5 ms, in dB against a full-scale sine: more, and the level goes down.
    pub most_ultrasound_db: f64,
    /// Length of the smooth way down.
    pub lookahead_ms: f64,
    /// Once down, the level stays there for as long as it has been down lately, within these limits, and takes about as long to return.
    pub hold_ms: (f64, f64),
    /// The most work for a channel, in units of about a nanosecond per microsecond of music (so 20 is about 2 % of a core), saved up for at most 0.2 s. It is
    /// counted, not timed: the same input gives the same output on any computer. When it is gone, this is a plain limiter for a while.
    pub work: f64,
    pub shape: Shape,
}

impl Settings {
    pub const PCM: Self = Self { ceiling: 1.0, most_ultrasound_db: -17.0, lookahead_ms: 10.0, hold_ms: (1000.0, 8000.0), work: 20.0, shape: PULSE };

    /// Senseless numbers must not make it louder: a ceiling that is none lets nothing through; the others fall back to what they are in `PCM`.
    fn made_safe(self) -> Self {
        let or = |x: f64, lo: f64, hi: f64, other: f64| if x.is_finite() { x.clamp(lo, hi) } else { other };
        let p = Self::PCM;
        Self {
            ceiling: if self.ceiling.is_finite() && self.ceiling > 0.0 { self.ceiling } else { 0.0 },
            most_ultrasound_db: or(self.most_ultrasound_db, -200.0, 0.0, p.most_ultrasound_db),
            lookahead_ms: or(self.lookahead_ms, 0.0, 1000.0, p.lookahead_ms),
            hold_ms: (or(self.hold_ms.0, 0.0, 1e6, p.hold_ms.0), or(self.hold_ms.1, 0.0, 1e6, p.hold_ms.1)),
            work: or(self.work, 0.0, 1e6, p.work),
            shape: self.shape,
        }
    }
}

/// What is louder, 36 dB over full scale, is a fault and not music: silence takes its place, as for what is no number.
const MOST_INPUT: f64 = 64.0;
/// Steps in a second, and what the look-ahead has beyond the reach of a pulse.
// SOURCE: own | docs/dsp/overs-notes.md "Steps and look-ahead"
const STEPS_PER_SECOND: f64 = 2000.0;
const AHEAD_MS: f64 = 2.4;
/// Peaks that are not settled after so many rounds get this much room first: with it the pushes may aim below the limit (`AIM` in relief.rs).
const EASY_ROUNDS: usize = 6;
const FIRST_DB: f64 = 0.02;
/// From then on each round gives more room, the more the less there is left of the saved work: this much with nothing left, a quarter with half of it. Room
/// is what makes the rounds cheap, and few.
// SOURCE: own | docs/dsp/overs-notes.md "When the work runs short"
const ROOM_PER_ROUND_DB: f64 = 0.1;
/// A push may be so many times the limit; an isolated peak needs less than one. More, and the level goes down by `DOWN_FOR_PUSH_DB`.
const MOST_PUSH: (f64, f64) = (30.0, 5.0);
const DOWN_FOR_PUSH_DB: f64 = 0.1;
/// A peak further over than this is not left to the pulses alone.
const MOST_RELIEF_DB: f64 = 6.0;
/// Rounds of `find` and `settle` in one step.
const ROUNDS: usize = 24;
/// The level goes down by so much of what there is too much of ultrasound, both in dB.
const DOWN_PER_DB: f64 = 0.08;
/// When the work runs out, the level goes so much of the way down to where no pulses are needed: by the first step in a row that runs short, the second ..
// SOURCE: own | docs/dsp/overs-notes.md "When the work runs short"
const DOWN_FOR_WORK: [f64; 5] = [0.03, 0.08, 0.2, 0.5, 1.0];
/// A state may be over by so much and still be kept, 0.17 dB: the next step goes on from there.
const SOUND: f64 = 1.02;
/// When the level falls by more than this at a time, so many steps at the exit keep the limit they were settled at: their pulses would shrink with the
/// new one, and those that are on their way out already could not follow.
const JUMP_DB: f64 = 0.7;
const SETTLED_STEPS: usize = 3;
/// The work may be saved up for so many steps.
const SAVED_STEPS: f64 = 400.0;
/// With so much of the ultrasound that is allowed, in dB, the level still has a reason to be down.
const STILL_NEEDED_DB: f64 = -3.0;
/// Without pulses: a peak so close to the level renews the hold, so that a steady tone gets a steady gain.
const RENEW_DB: f64 = 0.1;

pub struct UltrasonicLimiter {
    settings: Settings,
    /// Points in a step, and how many of them there are for each sample.
    step: usize,
    times: usize,
    /// One for each channel, where there is more than one point for a sample.
    finer: Vec<Finer>,
    pulse: Option<Pulse>,
    /// Weights of the mean that no pulse can change (`pulse::mean`).
    mean: Vec<f64>,
    channels: Vec<Channel>,
    /// What came in and what goes out next, a step of each channel, and the grid in between.
    input: Vec<Vec<f64>>,
    output: Vec<Vec<f64>>,
    grid: Vec<f64>,
    at: usize,
    /// So many samples are still to come out before the first that came in: silence, not the tails of its pulses.
    ahead: usize,
    level: Level,
    /// Of each step ahead: how far the level is down, in dB, and its limit as a sample value.
    downs: Vec<f64>,
    limits: Vec<f64>,
    /// The loudest channel's peak in each step ahead, as it came in, with the points between the samples.
    peaks: Vec<f64>,
    curve: Curve,
    /// Finished steps that wait for their gain, a ring for each channel.
    waiting: Vec<Vec<f64>>,
    place: usize,
    saved: f64,
    /// Steps in a row that ran short of work.
    shorts: usize,
    /// Steps since the last peak over full scale.
    quiet: usize,
    counters: Counters,
}

/// What was done so far.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counters {
    /// Times the music went over full scale; peaks less than 50 ms apart are one.
    pub events: u64,
    /// The most ultrasound over the look-ahead, against a full-scale sine: a mean square.
    pub ultrasound: f64,
    /// Units of work (`Settings::work`) of the busiest channel in each step, added up.
    pub work: f64,
    /// Steps in which the work ran out.
    pub short: u64,
    /// The most by which a finished step was over what was planned, in dB: the level takes this too.
    pub late_db: f64,
}

const EVENT_STEPS: usize = 100;
/// For so long after a sample over full scale the points between the samples count too.
const RECENT_STEPS: usize = 2000;

impl UltrasonicLimiter {
    pub fn new(rate_hz: u32, channels: usize, settings: Settings) -> Self {
        let s = settings.made_safe();
        let rate = rate_hz as f64;
        let shape = s.shape.below_half(rate).filter(|_| s.ceiling > 0.0);
        let times = if shape.is_some() { finer::times(rate) } else { 1 };
        let samples = (rate / STEPS_PER_SECOND).round().max(1.0) as usize;
        let (step, fine) = (samples * times, rate * times as f64);
        let steps_per_ms = fine / step as f64 / 1000.0;
        let pulse = shape.map(|shape| Pulse::new(shape.half(fine)));
        let reach = pulse.as_ref().map_or(0, Pulse::reach);
        let ahead = if pulse.is_some() { ((reach as f64 / step as f64) + AHEAD_MS * steps_per_ms).ceil() as usize } else { 1 };
        let curve = Curve::new((s.lookahead_ms * steps_per_ms).ceil() as usize);
        let hold = (s.hold_ms.0 * steps_per_ms, s.hold_ms.1 * steps_per_ms);
        let buffers = |len: usize| vec![vec![0.0; len]; channels];
        UltrasonicLimiter {
            settings: s, step, times, finer: if times > 1 { (0..channels).map(|_| Finer::new(times, samples)).collect() } else { Vec::new() }, grid: vec![0.0; step], channels: (0..channels).map(|_| Channel::new(step, ahead, reach, s.ceiling)).collect(), pulse, mean: pulse::mean(fine.max(1.0)),
            input: buffers(samples), output: buffers(samples), at: 0, ahead: 0, level: Level::new(hold), downs: vec![0.0; ahead], limits: vec![s.ceiling; ahead], peaks: vec![0.0; ahead],
            waiting: buffers(step * curve.delay()), curve, place: 0, saved: 0.0, shorts: 0, quiet: RECENT_STEPS, counters: Counters::default(),
        }
        .rested()
    }

    fn rested(mut self) -> Self {
        self.saved = self.allowance() * SAVED_STEPS;
        self.ahead = self.delay();
        self
    }

    fn allowance(&self) -> f64 { self.settings.work * 1e6 / STEPS_PER_SECOND }

    /// One slice for each channel given to `new`, all of one length, in the same order every time. What does not fit that comes out silent.
    pub fn process(&mut self, channels: &mut [&mut [f64]]) {
        let len = channels.iter().map(|c| c.len()).min().unwrap_or(0);
        for (i, channel) in channels.iter_mut().enumerate() {
            channel[if i < self.input.len() { len } else { 0 }..].fill(0.0);
        }
        let (mut done, step) = (0, self.step / self.times);
        while done < len {
            let n = (step - self.at).min(len - done);
            for (channel, (input, output)) in channels.iter_mut().zip(self.input.iter_mut().zip(&self.output)) {
                let block = &mut channel[done..done + n];
                for (x, input) in block.iter().zip(&mut input[self.at..]) { *input = if x.abs() <= MOST_INPUT { *x } else { 0.0 }; }
                block.copy_from_slice(&output[self.at..self.at + n]);
                block[..self.ahead.min(n)].fill(0.0);
            }
            self.ahead = self.ahead.saturating_sub(n);
            for input in self.input.iter_mut().skip(channels.len()) { input[self.at..self.at + n].fill(0.0); }
            done += n;
            self.at += n;
            if self.at == step {
                self.at = 0;
                self.turn();
            }
        }
    }

    fn turn(&mut self) {
        let ceiling = self.settings.ceiling;
        let (mut peak, mut top) = (0.0f64, 0.0f64);
        for (i, (c, x)) in self.channels.iter_mut().zip(&self.input).enumerate() {
            if let Some(finer) = self.finer.get_mut(i) {
                finer.run(x, &mut self.grid);
                peak = peak.max(c.take(&self.grid));
                top = top.max(of_samples(&self.grid, self.times));
            } else {
                peak = peak.max(c.take(x));
                top = peak;
            }
        }
        self.count(top > ceiling);
        self.downs.rotate_left(1);
        self.limits.rotate_left(1);
        self.peaks.rotate_left(1);
        let last = self.downs.len() - 1;
        (self.downs[last], self.limits[last], self.peaks[last]) = (0.0, ceiling, peak);
        self.lower_to(self.level.db);
        let over_db = self.over_db(peak);
        let mut needed = false;
        if let Some(pulse) = self.pulse.take() {
            if self.quiet < RECENT_STEPS && over_db - MOST_RELIEF_DB > self.level.db {
                self.set_level(over_db - MOST_RELIEF_DB);
                needed = true;
            }
            needed |= self.relieve(&pulse);
            self.pulse = Some(pulse);
        } else {
            if over_db > self.level.db { self.set_level(over_db); }
            needed = over_db > 0.0 && over_db >= self.level.db - RENEW_DB;
        }
        self.level.step(needed);

        // Final: the oldest step. What is there counts, not what was planned.
        let top = self.channels.iter().fold(0.0f64, |top, c| top.max(of_samples(c.oldest(), self.times)));
        let there = self.over_db(top);
        self.counters.late_db = self.counters.late_db.max(there - self.downs[0]);
        self.curve.step(self.downs[0].max(there));
        let (n, unity) = (self.step, self.curve.is_unity() && ceiling >= 1e-300);
        for ((channel, waiting), output) in self.channels.iter().zip(&mut self.waiting).zip(&mut self.output) {
            let slot = &mut waiting[self.place..self.place + n];
            if !unity || largest(slot) > ceiling { self.curve.apply(slot, ceiling); }
            output.iter_mut().zip(slot.iter().step_by(self.times)).for_each(|(y, x)| *y = *x);
            // No sum above can become infinite. Should one all the same, it ends here: no comparison with a limit would stop what is no number.
            slot.iter_mut().zip(channel.oldest()).for_each(|(slot, x)| *slot = if x.is_finite() { *x } else { 0.0 });
        }
        self.place += n;
        if self.place == n * self.curve.delay() { self.place = 0; }
    }

    /// So many dB over full scale; the largest numbers there are divide to infinity.
    fn over_db(&self, peak: f64) -> f64 {
        let ceiling = self.settings.ceiling;
        if peak > ceiling && ceiling > 0.0 { gain_to_db((peak / ceiling).min(f64::MAX)) } else { 0.0 }
    }

    /// The look-ahead may stand so high that a gain of `-db` brings it to the ceiling.
    fn lower_to(&mut self, db: f64) {
        if db <= 0.0 { return }
        let from = if db > self.downs[0] + JUMP_DB { SETTLED_STEPS.min(self.downs.len() - 1) } else { 0 };
        let limit = self.settings.ceiling / db_to_gain(-db);
        for (down, l) in self.downs.iter_mut().zip(&mut self.limits).skip(from) {
            if *down < db { (*down, *l) = (db, limit); }
        }
    }

    /// Moves the peaks above hearing, and lowers the level as far as that is too much. `true`: the level has a reason to be down.
    fn relieve(&mut self, pulse: &Pulse) -> bool {
        self.saved = (self.saved + self.allowance()).min(self.allowance() * SAVED_STEPS);
        let last = self.limits[self.limits.len() - 1];
        if (largest(&self.peaks) <= last || self.quiet >= RECENT_STEPS) && self.channels.iter().all(Channel::is_idle) { return false }
        let before = self.level.db;
        // What no pulse can do is done first, exactly.
        let mean = self.channels.iter().fold(0.0f64, |m, c| m.max(c.mean_peak(&self.mean, last)));
        if mean > last { self.set_level(self.over_db(mean)); }
        // Further down than the music's own peak there is nothing left to do. So this limiter never takes more than a plain one.
        let lowest = self.level.db.max(self.over_db(largest(&self.peaks)) + FIRST_DB);
        let (mut most, mut loud, mut spent) = (self.ultrasound_over_db(pulse), false, 0.0);
        // Even with nothing saved there is half of what a step is given: so a debt is paid back all the same.
        let has = self.saved.max(0.5 * self.allowance());
        let mut ran_short = false;
        for round in 0..ROUNDS {
            if round == EASY_ROUNDS && self.level.db < FIRST_DB { self.set_level(FIRST_DB); }
            if round >= EASY_ROUNDS {
                let used = 1.0 - ((has - spent) / (self.allowance() * SAVED_STEPS)).clamp(0.0, 1.0);
                self.set_level((self.level.db + ROOM_PER_ROUND_DB * used * used).min(lowest));
            }
            let done = self.round(pulse, has, loud, &mut spent);
            // After many rounds: is it sound? Strong pushes can lift samples that nobody has looked at yet. A little over is left for the next step.
            let sound = done.is_some() && round < ROUNDS - 1 || round < EASY_ROUNDS || self.is_sound(&mut spent);
            if done.is_none() && sound { break }
            let mut short = done.unwrap_or(true);
            most = self.ultrasound_over_db(pulse);
            let most_push = if has - spent > 0.5 * self.allowance() * SAVED_STEPS { MOST_PUSH.0 } else { MOST_PUSH.1 };
            let pushed = self.channels.iter().fold(0.0f64, |p, c| p.max(c.push())) > most_push * self.limits[0].max(self.settings.ceiling);
            loud = most > 0.0 || pushed;
            if loud { self.set_level((self.level.db + (most * DOWN_PER_DB).clamp(if pushed { DOWN_FOR_PUSH_DB } else { 0.02 }, 1.0)).min(lowest)); }
            if round == ROUNDS - 1 && sound && !short { break }
            short |= !sound;
            if !short && (!loud || self.level.db < lowest) { continue }
            // Out of work or of rounds: back to where this step began, and part of the way down. A little goes far, and the peaks that are left have as
            // many more tries as there are steps before they go out, each from a lower level.
            if short {
                self.level.db += (lowest - self.level.db) * DOWN_FOR_WORK[self.shorts.min(DOWN_FOR_WORK.len() - 1)];
                self.lower_to(self.level.db);
                self.counters.short += 1;
                ran_short = true;
            }
            let afresh = self.level.db >= lowest;
            let mut dearest = 0.0f64;
            for c in &mut self.channels {
                let mut work = Work { spent: 0.0, has: 0.0 };
                if afresh { c.clear(pulse, &mut work) } else { c.undo(pulse, &mut work) }
                dearest = dearest.max(work.spent);
            }
            spent += dearest;
            // All the way down nothing of the music itself is over. What is left to do is little: to balance the pulses that are on their way out.
            if afresh {
                let has = spent + 0.5 * self.allowance();
                for _ in 0..EASY_ROUNDS {
                    if self.round(pulse, has, false, &mut spent).is_none_or(|short| short) { break }
                }
            }
            most = self.ultrasound_over_db(pulse);
            break
        }
        self.shorts = if ran_short { self.shorts + 1 } else { 0 };
        self.channels.iter_mut().for_each(Channel::keep);
        self.saved -= spent;
        self.counters.work += spent;
        self.counters.ultrasound = self.counters.ultrasound.max(db_to_gain(2.0 * (most + self.settings.most_ultrasound_db)));
        self.level.db > before || most > STILL_NEEDED_DB
    }

    /// One round: look for peaks, and settle all pulses. `None`: there was nothing left to do; else whether the work ran out. Every channel does its round
    /// at the same limits, so that none depends on the order. The busiest one counts.
    fn round(&mut self, pulse: &Pulse, has: f64, again: bool, spent: &mut f64) -> Option<bool> {
        let (mut some, mut crowded, mut dearest) = (false, false, [0.0f64; 2]);
        for c in &mut self.channels {
            let mut work = Work { spent: 0.0, has: has - *spent };
            some |= c.find(&self.limits, self.mean.len() / 2, &mut work);
            crowded |= c.crowded;
            dearest[0] = dearest[0].max(work.spent);
        }
        if (some || again) && !crowded {
            for c in &mut self.channels {
                let mut work = Work { spent: dearest[0], has: has - *spent };
                c.settle(&self.limits, pulse, &mut work);
                dearest[1] = dearest[1].max(work.spent);
            }
        }
        *spent += dearest[0].max(dearest[1]);
        (some || again).then_some(crowded || *spent > has)
    }

    fn is_sound(&self, spent: &mut f64) -> bool {
        self.channels.iter().enumerate().all(|(i, c)| {
            let mut work = Work { spent: 0.0, has: 0.0 };
            let sound = c.over(&self.limits, &self.peaks, &mut work) <= SOUND;
            if i == 0 { *spent += work.spent; }
            sound
        })
    }

    fn set_level(&mut self, db: f64) {
        self.level.db = db;
        self.lower_to(db);
    }

    /// How far the pulses are above what is allowed, in dB. The gain that is to come turns them down too.
    fn ultrasound_over_db(&self, pulse: &Pulse) -> f64 {
        let limit = self.limits[0].max(self.settings.ceiling);
        10.0 * (2.0 * self.channels.iter().fold(0.0f64, |e, c| e.max(c.ultrasound(pulse, limit)))).max(1e-300).log10() - self.settings.most_ultrasound_db
    }

    fn count(&mut self, over: bool) {
        if over && self.quiet >= EVENT_STEPS { self.counters.events = self.counters.events.saturating_add(1); }
        self.quiet = if over { 0 } else { self.quiet.saturating_add(1) };
    }

    /// Forgets the signal; the counters stay.
    pub fn reset(&mut self) {
        self.channels.iter_mut().for_each(Channel::reset);
        for b in self.input.iter_mut().chain(&mut self.output).chain(&mut self.waiting) { b.fill(0.0); }
        self.level.reset();
        self.curve.reset();
        self.downs.fill(0.0);
        self.shorts = 0;
        self.peaks.fill(0.0);
        self.finer.iter_mut().for_each(Finer::reset);
        self.limits.fill(self.settings.ceiling);
        (self.at, self.place, self.ahead, self.saved, self.quiet) = (0, 0, self.delay(), self.allowance() * SAVED_STEPS, RECENT_STEPS);
    }

    pub fn delay(&self) -> usize { (self.downs.len() + self.curve.delay()) * self.step / self.times + if self.times > 1 { Finer::delay() } else { 0 } }

    /// Times the signal went over full scale.
    pub fn events(&self) -> u64 { self.counters.events }

    /// The most the level was turned down so far, in dB. Lower the volume by this much and the level stands still.
    pub fn deepest_db(&self) -> f64 { self.curve.deepest_db }

    pub fn counters(&self) -> Counters { self.counters }

    pub fn clear_counters(&mut self) { (self.counters, self.curve.deepest_db) = (Counters::default(), 0.0); }
}

/// The largest of the samples; the points between them do not go out.
fn of_samples(grid: &[f64], times: usize) -> f64 {
    if times == 1 { largest(grid) } else { grid.iter().step_by(times).fold(0.0, |m, x| m.max(x.abs())) }
}

impl LinkedProcess for UltrasonicLimiter {
    fn process(&mut self, channels: &mut [&mut [f64]]) { self.process(channels) }
    fn reset(&mut self) { self.reset() }
    fn delay(&self) -> usize { self.delay() }
}
