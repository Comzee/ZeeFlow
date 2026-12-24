// SPDX-License-Identifier: MIT
//! A filter that can be exchanged while the music runs.
//!
//! Every filter starts before its first sample and ends after its last: it rings. So where one filter takes over from another, the exact
//! result is not the two outputs put end to end but their *sum* on a common line of output samples, on which the end of the one lies over
//! the beginning of the other. That holds for two tracks of different rates as well as for two filters in one track. In the second case
//! the input is shared out for a moment: the old filter gets it with a weight that falls to nothing, the new one with the rest.
//!
//! A filter whose delay has been taken off gives nothing before its first sample. To get its beginning, a few zeros are fed
//! ahead of the music, and a few behind it to get the end. This works with any [`Resampler`].
// SOURCE: common | convolution is linear: the parts of a signal may be filtered one by one and added up (overlap-add)
// SOURCE: own | zeros ahead and behind, the reserve, fading the input: docs/dsp/chain-changes.md "Another filter, another rate"

use dsp_api::Resampler;

/// What takes over from the present filter.
pub struct Next {
    /// One channel's filter, made beforehand: designing may take seconds. `None`: samples go through as they are.
    pub filter: Option<Box<dyn Resampler>>,
    /// Output samples per input sample.
    pub ratio: usize,
    /// Input samples over which the old filter hands over. 0: all at once, which is right at the border of two tracks and wrong in the middle
    /// of one. 20 ms are enough there.
    pub fade: usize,
}

/// No filter.
pub struct Through;
impl Resampler for Through {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        output.extend_from_slice(input);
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

/// One filter at work. All positions count output samples from the start of the stream.
struct Voice {
    filter: Box<dyn Resampler>,
    ratio: usize,
    /// Where its first input sample lies, and up to where it has written.
    origin: i64,
    written: i64,
    /// Input samples so far, and output still to be dropped: its delay.
    taken: usize,
    skip: usize,
}

impl Voice {
    fn new(next: Next, origin: i64) -> Voice {
        let mut filter = next.filter.unwrap_or_else(|| Box::new(Through));
        filter.reset();
        let skip = filter.delay().round() as usize;
        Voice { filter, ratio: next.ratio.max(1), origin, written: origin, taken: 0, skip }
    }

    fn end(&self) -> i64 {
        self.origin + (self.taken * self.ratio) as i64
    }

    /// Adds what the filter gives out to the line, never beyond `limit`.
    fn write(&mut self, fresh: &mut Vec<f64>, line: &mut Vec<f64>, base: i64, limit: i64) {
        let drop = self.skip.min(fresh.len());
        self.skip -= drop;
        let n = (fresh.len() - drop).min((limit - self.written).max(0) as usize);
        let at = (self.written - base) as usize;
        if line.len() < at + n {
            line.resize(at + n, 0.0);
        }
        line[at..at + n].iter_mut().zip(&fresh[drop..]).for_each(|(l, x)| *l += x);
        self.written += n as i64;
        fresh.clear();
    }

    fn feed(&mut self, input: &[f64], fresh: &mut Vec<f64>, line: &mut Vec<f64>, base: i64) {
        self.taken += input.len();
        self.filter.process(input, fresh);
        self.write(fresh, line, base, i64::MAX);
    }

    fn feed_zeros(&mut self, mut n: usize, fresh: &mut Vec<f64>, line: &mut Vec<f64>, base: i64) {
        while n > 0 {
            let piece = n.min(ZEROS.len());
            self.feed(&ZEROS[..piece], fresh, line, base);
            n -= piece;
        }
    }

    /// Everything up to its last input sample's own place comes out. The filter is then as new.
    fn finish(&mut self, fresh: &mut Vec<f64>, line: &mut Vec<f64>, base: i64) {
        let end = self.end();
        self.filter.flush(fresh);
        self.write(fresh, line, base, end);
        // A filter without enough of a tail is made up with zeros.
        let want = (end - base).max(0) as usize;
        if line.len() < want {
            line.resize(want, 0.0);
        }
        self.written = end;
    }
}

static ZEROS: [f64; 256] = [0.0; 256];

/// One channel. For every input sample it gives `ratio` output samples, the filter's delay taken off.
pub struct Seam {
    now: Voice,
    /// The filter that hands over, and how far that is: samples done, samples in all.
    old: Option<(Voice, usize, usize)>,
    /// Where the music fed so far ends.
    music: i64,
    /// Output samples held back, because the next filter may still change them.
    reserve: usize,
    /// Output not given out yet, from the position `base` on.
    line: Vec<f64>,
    base: i64,
    fresh: Vec<f64>,
    share: Vec<f64>,
    retired: Option<Box<dyn Resampler>>,
}

impl Seam {
    /// `reserve`: how much of the ringing to each side of a change is kept, in output samples; 20 ms hold all of a filter of 40 ms. It is also
    /// the extra delay. What rings longer is cut there.
    pub fn new(filter: Option<Box<dyn Resampler>>, ratio: usize, reserve: usize) -> Seam {
        Seam {
            now: Voice::new(Next { filter, ratio, fade: 0 }, 0),
            old: None,
            music: 0,
            reserve,
            line: Vec::new(),
            base: 0,
            fresh: Vec::new(),
            share: Vec::new(),
            retired: None,
        }
    }

    /// The next sample goes through another filter. During a change it is refused and comes back.
    pub fn change(&mut self, next: Next) -> Result<(), Next> {
        if self.old.is_some() {
            return Err(next);
        }
        // Whole input samples of the new filter, and not before what is already given out.
        let ratio = next.ratio.max(1);
        let lead = self.reserve.min((self.music - self.base).max(0) as usize) / ratio;
        let fade = next.fade;
        let mut now = Voice::new(next, self.music - (lead * ratio) as i64);
        now.feed_zeros(lead, &mut self.fresh, &mut self.line, self.base);
        let old = std::mem::replace(&mut self.now, now);
        self.old = Some((old, 0, fade));
        if fade == 0 {
            self.retire();
        }
        Ok(())
    }

    /// Whether a change is under way.
    pub fn is_changing(&self) -> bool {
        self.old.is_some()
    }

    /// The filter that was replaced last, to be thrown away where that may take time.
    pub fn take_retired(&mut self) -> Option<Box<dyn Resampler>> {
        self.retired.take()
    }

    /// The old filter rings out.
    fn retire(&mut self) {
        if let Some((mut old, _, _)) = self.old.take() {
            old.feed_zeros(self.reserve.div_ceil(old.ratio), &mut self.fresh, &mut self.line, self.base);
            old.finish(&mut self.fresh, &mut self.line, self.base);
            self.retired = Some(old.filter);
        }
    }

    pub fn feed(&mut self, mut input: &[f64], output: &mut Vec<f64>) {
        while !input.is_empty() {
            let mut n = input.len();
            if let Some((old, done, all)) = &mut self.old {
                n = n.min(*all - *done);
                let weight = |i: usize| step((*done + i) as f64 / *all as f64);
                self.share.clear();
                self.share.extend(input[..n].iter().enumerate().map(|(i, x)| x * (1.0 - weight(i))));
                old.feed(&self.share, &mut self.fresh, &mut self.line, self.base);
                // The rest and not `x * weight`, so that the two shares add up to the sample.
                self.share.iter_mut().zip(input).for_each(|(s, x)| *s = x - *s);
                self.now.feed(&self.share, &mut self.fresh, &mut self.line, self.base);
                *done += n;
                if done == all {
                    self.retire();
                }
            } else {
                self.now.feed(input, &mut self.fresh, &mut self.line, self.base);
            }
            self.music += (n * self.now.ratio) as i64;
            input = &input[n..];
        }
        let ready = self.old.iter().map(|o| o.0.written).fold(self.now.written, i64::min).min(self.music - self.reserve as i64);
        self.give(ready, output);
    }

    fn give(&mut self, to: i64, output: &mut Vec<f64>) {
        let n = (to - self.base).max(0) as usize;
        if n > 0 {
            output.extend(self.line.drain(..n));
            self.base += n as i64;
        }
    }

    /// The music ends here: everything up to its last sample comes out. What is fed next begins afresh, with the newest filter.
    pub fn end(&mut self, output: &mut Vec<f64>) {
        self.retire();
        self.now.finish(&mut self.fresh, &mut self.line, self.base);
        self.give(self.music, output);
        self.restart();
    }

    /// Forgets everything but the newest filter.
    pub fn restart(&mut self) {
        if let Some((old, _, _)) = self.old.take() {
            self.retired = Some(old.filter);
        }
        self.now.filter.reset();
        self.now.skip = self.now.filter.delay().round() as usize;
        (self.now.origin, self.now.written, self.now.taken) = (0, 0, 0);
        (self.music, self.base) = (0, 0);
        self.line.clear();
    }

    pub fn ratio(&self) -> usize {
        self.now.ratio
    }
}

/// From 0 to 1 with two smooth derivatives; `step(t) + step(1 - t) = 1`.
// SOURCE: common | quintic smoothstep 6t^5 - 15t^4 + 10t^3
fn step(t: f64) -> f64 {
    t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}
