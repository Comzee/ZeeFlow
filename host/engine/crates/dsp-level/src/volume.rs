// SPDX-License-Identifier: MIT
//! One multiplication by one gain, and the smooth way from one gain to the next.
//!
//! Volume, mute, polarity, loudness gain and DAC compensation are one number by the time they get here
//! (`settings::LevelSettings::gain`), so the signal is rounded once, whatever the user has switched on.

use dsp_api::Process;

/// Length of a gain change. Shorter clicks in quiet bass passages, longer feels sluggish.
pub const RAMP_SECONDS: f64 = 0.1;

/// Changes may overlap; a new one may start every `RAMP_SECONDS / OVERLAP`. A knob that sends more is followed at
/// that pace and always ends at its last value.
const OVERLAP: usize = 8;

/// Gains worked out at a time; no effect on the result.
const CHUNK: usize = 64;

/// What is still missing at `x` = 0..1 of the way through a change: 1 at the start, 0 at the end, four zero
/// derivatives at both ends. All terms are positive, so it is monotone and accurate to the last bits.
#[inline(always)]
pub fn remaining(x: f64) -> f64 {
    let y = 1.0 - x;
    let y2 = y * y;
    y2 * y2 * y * (1.0 + x * (5.0 + x * (15.0 + x * (35.0 + x * 70.0))))
}

#[derive(Clone, Copy, Default)]
struct Move { step: f64, age: u64 }

/// The gain stage of one channel. Give every channel the same commands between the same blocks and they stay in step.
///
/// The gain is `target - sum(step * remaining)` over the moves under way. So it is always between gains that were
/// asked for, however commands overlap, and it is the target itself, exactly, once the last move is over.
pub struct Volume {
    wanted: f64,
    target: f64,
    moves: [Move; OVERLAP],
    active: usize,
    length: u64,
    spacing: u64,
    since_move: u64,
}

impl Volume {
    /// Starts at rest at `gain`.
    pub fn new(rate_hz: u32, gain: f64) -> Self {
        let length = ((rate_hz as f64 * RAMP_SECONDS) as u64).max(OVERLAP as u64);
        let gain = usable_gain(gain).unwrap_or(0.0);
        Volume { wanted: gain, target: gain, moves: Default::default(), active: 0, length, spacing: length.div_ceil(OVERLAP as u64), since_move: u64::MAX }
    }

    /// Go to `gain` smoothly. 0 mutes, a negative gain inverts polarity. Anything not finite is ignored.
    pub fn set_gain(&mut self, gain: f64) { if let Some(gain) = usable_gain(gain) { self.wanted = gain; } }

    /// Come up from silence to the gain in force: at the start of play and after a seek.
    pub fn fade_in(&mut self) {
        self.reset();
        self.target = 0.0;
    }

    /// True when the gain has arrived; after `set_gain(0.0)`, when it is safe to stop.
    pub fn settled(&self) -> bool { self.active == 0 && self.wanted == self.target }

    fn start_move(&mut self) {
        self.moves[self.active] = Move { step: self.wanted - self.target, age: 0 };
        self.active += 1;
        self.target = self.wanted;
        self.since_move = 0;
    }
}

impl Process for Volume {
    fn process(&mut self, block: &mut [f64]) {
        let mut left = block;
        while !left.is_empty() {
            let waiting = self.wanted != self.target;
            if waiting && self.since_move >= self.spacing { self.start_move(); }

            let mut n = left.len();
            if !self.settled() {
                n = n.min(CHUNK);
                if self.active > 0 { n = n.min((self.length - self.moves[0].age) as usize); }
                if self.since_move < self.spacing { n = n.min((self.spacing - self.since_move) as usize); }
            }
            let (now, later) = left.split_at_mut(n);
            left = later;

            if self.active == 0 {
                let gain = self.target;
                for x in now.iter_mut() { *x = amplify(*x, gain); }
            } else {
                let mut gain = [self.target; CHUNK];
                let per_sample = 1.0 / self.length as f64;
                for m in &mut self.moves[..self.active] {
                    let age = m.age as f64;
                    for (i, g) in gain[..n].iter_mut().enumerate() {
                        *g -= m.step * remaining((age + (i as u32 + 1) as f64) * per_sample);
                    }
                    m.age += n as u64;
                }
                for (x, g) in now.iter_mut().zip(&gain) { *x = amplify(*x, *g); }
                if self.moves[0].age >= self.length {
                    self.moves.copy_within(1.., 0);
                    self.active -= 1;
                }
            }
            self.since_move = self.since_move.saturating_add(n as u64);
        }
    }

    /// Drops any change under way: at rest at the last gain asked for.
    fn reset(&mut self) {
        self.target = self.wanted;
        self.active = 0;
        self.since_move = u64::MAX;
    }
}

/// A gain that is a number, and small enough that the sums over several gains stay numbers too.
pub(crate) fn usable_gain(gain: f64) -> Option<f64> { gain.is_finite().then(|| gain.clamp(-1e100, 1e100)) }

/// A product too large for a number becomes the largest number of its sign.
#[inline(always)]
pub(crate) fn amplify(x: f64, gain: f64) -> f64 { (silence_if_broken(x) * gain).clamp(-f64::MAX, f64::MAX) }

/// NaN and infinity become silence here, before they can reach a filter's memory.
#[inline(always)]
pub(crate) fn silence_if_broken(x: f64) -> f64 { if x.abs() <= f64::MAX { x } else { 0.0 } }
