// SPDX-License-Identifier: MIT
//! The switch of a blind listening test: from one version of the same music to another, both of them finished words for the DAC.
//!
//! A cross-fade of [`SWITCH_S`]. Where both versions have the same word it is that word, so between two versions that are the same nothing
//! happens at all, and nobody can hear, count or record that a switch was made.
//!
//! Two versions that differ in phase do not mix well: half way, what is heard is like neither of them, and that would tell a listener that the
//! switch went somewhere. For those there is the dip: down to silence and up again in twice the time, **each time a button is pressed**, also when it goes
//! to the version that plays already.
// SOURCE: common | a comparator must switch without a sound of its own (Clark 1982, "High-resolution subjective testing using a double-blind
// comparator"); a gap below about 0.1 s does not hurt the comparison
// SOURCE: own | the word-equal cross-fade, the dip for every press, and the hearing model that chooses: docs/dsp/listening-test.md

/// How long a cross-fade takes, and each half of a dip.
const SWITCH_S: f64 = 0.02;

pub struct Between {
    version: usize,
    to: Option<usize>,
    /// Pressed while a switch was under way.
    then: Option<usize>,
    done: usize,
    len: usize,
    dips: bool,
    /// One step of the DAC's word length.
    step: f64,
    gain: f64,
    gain_from: f64,
    gain_to: f64,
    gain_done: usize,
    dice: u64,
}

/// Up from 0 to 1; at both ends neither slope nor bend. Half a cosine, which has the bend, left -79 dBFS above 2 kHz in the test of a loud low tone.
fn rise(x: f64) -> f64 {
    let turn = std::f64::consts::TAU * x;
    x - turn.sin() / std::f64::consts::TAU
}

impl Between {
    /// It begins with version 0. `bits`: the DAC's word length, 16 to 32.
    pub fn new(rate_hz: u32, bits: u32, dips: bool) -> Between {
        let len = (rate_hz as f64 * SWITCH_S) as usize;
        let step = 2f64.powi(32 - bits.clamp(1, 32) as i32);
        Between { version: 0, to: None, then: None, done: 0, len: len.max(1), dips, step, gain: 1.0, gain_from: 1.0, gain_to: 1.0, gain_done: len.max(1), dice: 0x9E37_79B9_7F4A_7C15 }
    }

    /// Frames a switch takes, always.
    pub fn frames(&self) -> usize {
        if self.dips { 2 * self.len } else { self.len }
    }
    /// The version that plays, or that the switch under way leaves.
    pub fn version(&self) -> usize {
        self.version
    }
    pub fn is_moving(&self) -> bool {
        self.to.is_some()
    }
    /// The gain has got to where it was sent.
    pub fn is_steady(&self) -> bool {
        self.gain_done >= self.len
    }
    /// The gain of the next frame.
    pub fn gain(&self) -> f64 {
        self.gain
    }

    /// On to this version, now or after the switch that is under way. In silence it is there at once, and nothing of the one before is heard.
    pub fn go(&mut self, version: usize) {
        if self.gain == 0.0 && self.is_steady() {
            (self.version, self.to, self.then) = (version, None, None);
        } else if self.to.is_some() {
            self.then = Some(version);
        } else {
            (self.to, self.done) = (Some(version), 0);
        }
    }

    /// For all versions alike, reached in [`SWITCH_S`]: a volume that was turned down since they were made, or a pause. More than 1 is 1, and what
    /// is no number is silence.
    pub fn set_gain(&mut self, gain: f64) {
        let gain = if gain > 0.0 { gain.min(1.0) } else { 0.0 };
        if gain != self.gain_to {
            (self.gain_from, self.gain_to, self.gain_done) = (self.gain, gain, 0);
        }
    }

    fn throw(&mut self) -> f64 {
        // SOURCE: public | xorshift64*, Vigna 2016
        self.dice ^= self.dice >> 12;
        self.dice ^= self.dice << 25;
        self.dice ^= self.dice >> 27;
        (self.dice.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// The next frames, interleaved stereo. `versions` gives the same stretch of each version, as long as `out`.
    pub fn process<'a>(&mut self, versions: impl Fn(usize) -> &'a [i32], out: &mut [i32]) {
        let mut from = 0;
        while from < out.len() {
            if self.to.is_none() && self.is_steady() && self.gain == 1.0 {
                out[from..].copy_from_slice(&versions(self.version)[from..]);
                return;
            }
            let to = self.to.unwrap_or(self.version);
            let (a, b) = (versions(self.version), versions(to));
            while from < out.len() {
                if !self.is_steady() {
                    self.gain_done += 1;
                    self.gain = if self.is_steady() { self.gain_to } else { self.gain_from + (self.gain_to - self.gain_from) * rise(self.gain_done as f64 / self.len as f64) };
                }
                // Shares of the two versions.
                let (wa, wb) = match (self.to, self.dips) {
                    (None, _) => (1.0, 0.0),
                    (_, false) => {
                        let w = rise((self.done as f64 + 0.5) / self.len as f64);
                        (1.0 - w, w)
                    }
                    (_, true) if self.done < self.len => (rise(1.0 - (self.done as f64 + 0.5) / self.len as f64), 0.0),
                    (_, true) => (0.0, rise((self.done as f64 + 0.5 - self.len as f64) / self.len as f64)),
                };
                for c in from..(from + 2).min(out.len()) {
                    // Thrown for every word, so that what comes later does not depend on what the versions hold.
                    let dither = self.throw() - self.throw();
                    let same = a[c] == b[c] && !(self.dips && self.to.is_some());
                    out[c] = if same && self.gain == 1.0 {
                        a[c]
                    } else {
                        let x = if same { a[c] as f64 } else { a[c] as f64 * wa + b[c] as f64 * wb };
                        // Nothing of nothing is nothing: a pause is silence without noise.
                        if self.gain == 0.0 { 0 } else { self.word(x * self.gain, dither) }
                    };
                }
                from += 2;
                if self.to.is_some() {
                    self.done += 1;
                    if self.done >= self.frames() {
                        self.version = to;
                        (self.to, self.done) = (self.then.take(), 0);
                        break;
                    }
                } else if self.is_steady() && self.gain == 1.0 {
                    break;
                }
            }
        }
    }

    fn word(&self, x: f64, dither: f64) -> i32 {
        ((x / self.step + dither).round() * self.step).clamp(i32::MIN as f64, i32::MAX as f64 + 1.0 - self.step) as i32
    }
}
