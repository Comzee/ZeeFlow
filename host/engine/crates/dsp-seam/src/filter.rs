// SPDX-License-Identifier: MIT
//! A filter that can be exchanged while the music runs.
//!
//! Every filter starts before its first sample and ends after its last: it rings. So where one filter takes over from another, the exact
//! result is not the two outputs put end to end but their *sum* on a common line of output samples, on which the end of the one lies over
//! the beginning of the other. That holds for two tracks of different rates as well as for two filters in one track. In the second case
//! the input is shared out for a moment: the old filter gets it with a weight that falls to nothing, the new one with the rest.
//!
//! A filter whose delay has been taken off gives nothing before its first sample. To get its beginning, a few zeros are fed
//! ahead of the music, and after it zeros until it has rung out. This works with any [`Resampler`].
// SOURCE: common | convolution is linear: the parts of a signal may be filtered one by one and added up (overlap-add)
// SOURCE: own | zeros ahead and behind, the reserve, fading the input, waiting for a long filter: docs/dsp/chain-changes.md "Another filter, another rate"

use dsp_api::Resampler;
use std::collections::VecDeque;

/// Ringing below this share of the filter's gain is not waited for.
// SOURCE: own | -140 dB, below one step of 24 bits
const FAINT: f64 = 1e-7;

/// Most input samples handled at once; bounds every buffer.
const PIECE: usize = 1024;
static ZEROS: [f64; PIECE] = [0.0; PIECE];

/// NaN, infinity, absurd values and numbers next to nothing become silence, as in the engine's convolvers.
// SOURCE: own | docs/dsp/chain-changes.md "How it fits any filter"
fn clean(x: f64) -> f64 {
    if (1e-100..=1e12).contains(&x.abs()) { x } else { 0.0 }
}

/// No filter.
struct Through;
impl Resampler for Through {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        output.extend(input.iter().copied().map(clean));
    }
    fn flush(&mut self, _: &mut Vec<f64>) {}
    fn reset(&mut self) {}
    fn max_output(&self, input_len: usize) -> usize {
        input_len
    }
    fn delay(&self) -> f64 {
        0.0
    }
}

/// What takes over from the present filter: one channel's filter with all the memory that the change needs.
pub struct Next {
    voice: Voice,
    line: VecDeque<f64>,
    reserve: usize,
    /// Input samples over which the old filter hands over. 0: all at once, which is right at the border of two tracks and wrong in the middle
    /// of one. 20 ms are enough there. A filter with another ratio always begins a new track, whatever stands here.
    pub fade: usize,
}

impl Next {
    /// `up / down`: output samples per input sample. `filter`: `None` lets the samples through as they are. `reserve`: that of the [`Seam`].
    ///
    /// Asks for memory, and runs the filter until its ringing has shown its length: make it on another thread.
    pub fn new(filter: Option<Box<dyn Resampler>>, up: usize, down: usize, fade: usize, reserve: usize) -> Next {
        let common = (1..=up.min(down)).rev().find(|d| up % d == 0 && down % d == 0).unwrap_or(1);
        let (up, down) = ((up / common).max(1) as i64, (down / common).max(1) as i64);
        let filter = filter.unwrap_or_else(|| Box::new(Through));
        let room = filter.max_output(PIECE);
        let mut voice = Voice { fresh: Vec::with_capacity(room), filter, up, down, origin: 0, taken: 0, written: 0, skip: 0, lag: 0, before: 0, after: 0 };
        voice.measure(reserve);
        // What waits: the reserve, and what one filter is ahead of the other.
        let line = VecDeque::with_capacity(reserve + voice.lag as usize + 4 * room);
        Next { voice, line, reserve, fade }
    }
}

/// One filter at work. All positions count output samples from the start of the stream.
struct Voice {
    filter: Box<dyn Resampler>,
    /// In lowest terms.
    up: i64,
    down: i64,
    /// Where its first input sample lies, and up to where it has written.
    origin: i64,
    written: i64,
    /// Input samples so far, and output still to be dropped: its delay.
    taken: i64,
    skip: usize,
    /// In output samples: how far it is behind its input at most, and how long it rings before and after.
    lag: i64,
    before: i64,
    after: i64,
    fresh: Vec<f64>,
}

impl Voice {
    fn begin(&mut self, origin: i64) {
        self.filter.reset();
        self.skip = self.filter.delay().round() as usize;
        (self.origin, self.written, self.taken) = (origin, origin, 0);
    }

    /// Up to where the output belongs to the input so far.
    fn end(&self) -> i64 {
        self.origin + (self.taken * self.up + self.down - 1).div_euclid(self.down)
    }

    /// Input samples that make at least `outputs`.
    fn inputs(&self, outputs: i64) -> i64 {
        (outputs * self.down + self.up - 1).div_euclid(self.up)
    }

    /// Runs `input` and hands what comes out to `take`, with the position of its first sample.
    fn run(&mut self, input: &[f64], mut take: impl FnMut(i64, &[f64])) {
        self.taken += input.len() as i64;
        self.fresh.clear();
        self.filter.process(input, &mut self.fresh);
        let drop = self.skip.min(self.fresh.len());
        self.skip -= drop;
        let new = &self.fresh[drop..];
        take(self.written, new);
        self.written += new.len() as i64;
    }

    /// Finds `lag`, `before` and `after`: silence until the filter runs evenly, a single 1, and silence until it has rung out.
    fn measure(&mut self, reserve: usize) {
        self.begin(0);
        // A filter that never gives anything ends this too.
        let most = 1 << 27;
        while self.taken < most && (self.written == 0 || self.written < self.lag) {
            self.run(&ZEROS, |_, _| ());
            self.lag = self.lag.max(self.end() - self.written);
        }
        let place = self.end();
        let faint = FAINT * (self.up as f64 / self.down as f64).min(1.0);
        let (mut first, mut last) = (place, place);
        let mut input = [0.0; PIECE];
        input[0] = 1.0;
        while self.taken < 2 * most && self.written - last <= (last - place) + reserve as i64 {
            self.run(&input, |at, new| {
                for (i, _) in new.iter().enumerate().filter(|(_, y)| y.abs() > faint) {
                    (first, last) = (first.min(at + i as i64), last.max(at + i as i64));
                }
            });
            input[0] = 0.0;
        }
        (self.before, self.after) = (place - first, last - place);
    }
}

/// The samples not given out yet, from the position `base` on. The voices add to it.
struct Line {
    samples: VecDeque<f64>,
    base: i64,
}

impl Line {
    /// Adds from position `at` on; what lies before `base` has been given out and is lost.
    fn add(&mut self, at: i64, new: &[f64]) {
        let late = ((self.base - at).max(0) as usize).min(new.len());
        let (new, from) = (&new[late..], (at + late as i64 - self.base) as usize);
        if self.samples.len() < from + new.len() && !new.is_empty() {
            self.samples.resize(from + new.len(), 0.0);
        }
        self.samples.range_mut(from.min(self.samples.len())..).zip(new).for_each(|(l, x)| *l += x);
    }

    fn give(&mut self, to: i64, output: &mut Vec<f64>) {
        let n = (to - self.base).max(0) as usize;
        if self.samples.len() < n {
            self.samples.resize(n, 0.0);
        }
        output.extend(self.samples.drain(..n));
        self.base += n as i64;
    }
}

/// The filter that hands over.
struct Old {
    voice: Voice,
    spare: VecDeque<f64>,
    /// Input samples shared out so far, below 0 while the new filter waits, and in how many it is done.
    done: i64,
    fade: i64,
    /// Where it has rung out, once `done` has reached `fade`.
    last: i64,
}

/// One channel. For `n` input samples of a track it gives `n * up / down` output samples, rounded up, the filter's delay taken off.
pub struct Seam {
    now: Voice,
    old: Option<Old>,
    line: Line,
    /// Output samples held back, because the next filter may still change them.
    reserve: usize,
    share: Vec<f64>,
    retired: Option<Next>,
}

impl Seam {
    /// The reserve of `first` is how much of the ringing before a change is kept for sure, in output samples; it is also the extra delay.
    pub fn new(first: Next) -> Seam {
        let mut now = first.voice;
        now.begin(0);
        Seam { now, old: None, line: Line { samples: first.line, base: 0 }, reserve: first.reserve, share: Vec::with_capacity(PIECE), retired: None }
    }

    /// The next sample goes through another filter; if that one rings long before each sound, the fade begins as much later as
    /// it needs. Refused, and given back, during a change, before the last filter has been taken by [`Seam::take_retired`],
    /// and for one made with a smaller reserve.
    pub fn change(&mut self, next: Next) -> Result<(), Next> {
        if self.old.is_some() || self.retired.is_some() || next.reserve < self.reserve {
            return Err(next);
        }
        let Next { voice: mut new, line, fade, .. } = next;
        let same = (new.up, new.down) == (self.now.up, self.now.down);
        // Zeros ahead, as far as it rings or as the output is still open.
        let end = self.now.end();
        let open = (end - self.line.base).max(self.reserve as i64);
        let ahead = new.before.max(self.reserve as i64).min(open);
        // Its output samples must fall on the line: a whole number of `down` inputs away from the old filter's first one, or from
        // the end of its track.
        let ahead = if same {
            let zeros = new.inputs(ahead);
            let zeros = zeros + (self.now.taken - zeros).rem_euclid(new.down);
            new.begin(self.now.origin + (self.now.taken - zeros) / new.down * new.up);
            zeros
        } else {
            let zeros = (new.inputs(ahead) + new.down - 1) / new.down * new.down;
            new.begin(end - zeros / new.down * new.up);
            zeros
        };
        let fade = if same { fade as i64 } else { 0 };
        let wait = if fade > 0 { new.inputs(new.before - open).max(0) } else { 0 };
        // The larger of the two lines has room for both.
        let mut spare = line;
        if spare.capacity() > self.line.samples.capacity() {
            spare.clear();
            spare.extend(self.line.samples.drain(..));
            std::mem::swap(&mut spare, &mut self.line.samples);
        }
        let mut old = Old { voice: std::mem::replace(&mut self.now, new), spare, done: -wait, fade, last: 0 };
        old.last = old.voice.end() + old.voice.after;
        self.old = Some(old);
        zeros(&mut self.now, ahead, &mut self.line);
        Ok(())
    }

    /// Whether a change is under way; it is over when the old filter has rung out.
    pub fn is_changing(&self) -> bool {
        self.old.is_some()
    }

    /// The filter that was replaced last: for the next change back, or to be thrown away where that may take time.
    pub fn take_retired(&mut self) -> Option<Next> {
        self.retired.take()
    }

    fn retire(&mut self) {
        if let Some(Old { voice, spare, fade, .. }) = self.old.take() {
            self.retired = Some(Next { voice, line: spare, reserve: self.reserve, fade: fade as usize });
        }
    }

    pub fn feed(&mut self, input: &[f64], output: &mut Vec<f64>) {
        let mut rest = input;
        while !rest.is_empty() {
            let mut n = rest.len().min(PIECE);
            match &mut self.old {
                Some(old) if old.done < old.fade => {
                    n = n.min((old.fade - old.done) as usize);
                    let weight = |i: usize| step((old.done + i as i64) as f64 / old.fade as f64);
                    self.share.clear();
                    self.share.extend(rest[..n].iter().enumerate().map(|(i, x)| x * (1.0 - weight(i))));
                    old.voice.run(&self.share, |at, new| self.line.add(at, new));
                    // The rest and not `x * weight`, so that the two shares add up to the sample.
                    self.share.iter_mut().zip(rest).for_each(|(s, x)| *s = x - *s);
                    self.now.run(&self.share, |at, new| self.line.add(at, new));
                    old.done += n as i64;
                    old.last = old.voice.end() + old.voice.after;
                }
                _ => self.now.run(&rest[..n], |at, new| self.line.add(at, new)),
            }
            rest = &rest[n..];
            self.ring_out(self.now.end());
        }
        let ready = self.old.iter().map(|o| o.voice.written).fold(self.now.written, i64::min).min(self.now.end() - self.reserve as i64);
        self.line.give(ready, output);
    }

    /// Feeds the old filter silence up to the position `to`, once its music is over.
    fn ring_out(&mut self, to: i64) {
        let Some(old) = &mut self.old else { return };
        if old.done >= old.fade {
            let missing = old.voice.inputs(to - old.voice.end()).max(0);
            zeros(&mut old.voice, missing, &mut self.line);
            if old.voice.written >= old.last {
                self.retire();
            }
        }
    }

    /// The music ends here: everything up to its last sample comes out. What is fed next begins afresh, with the newest filter.
    pub fn end(&mut self, output: &mut Vec<f64>) {
        let end = self.now.end();
        for voice in self.old.iter_mut().map(|o| &mut o.voice).chain([&mut self.now]) {
            // One that gives less than its lag promises is made up with zeros.
            let most = voice.end().max(end) + voice.lag + 4 * PIECE as i64 * voice.up / voice.down + voice.up;
            while voice.written < end && voice.end() < most {
                zeros(voice, PIECE as i64, &mut self.line);
            }
        }
        self.line.give(end, output);
        self.restart();
    }

    /// Forgets everything but the newest filter.
    pub fn restart(&mut self) {
        self.retire();
        self.now.begin(0);
        self.line.samples.clear();
        self.line.base = 0;
    }
}

fn zeros(voice: &mut Voice, mut n: i64, line: &mut Line) {
    while n > 0 {
        let piece = (n as usize).min(PIECE);
        voice.run(&ZEROS[..piece], |at, new| line.add(at, new));
        n -= piece as i64;
    }
}

/// From 0 to 1 with two smooth derivatives; `step(t) + step(1 - t) = 1`. 0 before.
// SOURCE: common | quintic smoothstep 6t^5 - 15t^4 + 10t^3
fn step(t: f64) -> f64 {
    let t = t.max(0.0);
    t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}
