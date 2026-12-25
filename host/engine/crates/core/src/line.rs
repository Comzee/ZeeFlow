// SPDX-License-Identifier: MIT
//! One channel's way from one rate to another: exact in length, and exchangeable while the music runs.
//!
//! A filter gives its first true sample late and rings on after the last. [`Line`] drops the delay and cuts the tail, so N samples
//! become exactly `N x ratio`, rounded up, and the first one out is the first of the music.
//!
//! Where another filter takes over, both outputs are *added* on one line of output samples, on which the end of the one lies over
//! the beginning of the other: put end to end, both would be cut off. Between two tracks each filter gets its own music. Inside a
//! track the old filter gets the music times a weight that falls to nothing, and the new one the rest. For the beginning of the new
//! filter's ringing a few zeros go into it ahead of the music. The last moment made is held back, because the next filter may still
//! change it.
// SOURCE: common | convolution is linear: the parts of a signal may be filtered one by one and added up (overlap-add)
// SOURCE: own | the method and its figures: docs/dsp/chain-changes.md "Another filter, another rate"; after `Seam` of dsp-seam (MIT, this
// project), which takes whole ratios only: here the change waits for an input sample that lies on an output sample

use dsp_api::Resampler;

/// Output samples for each input sample, as a fraction in lowest terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ratio {
    up: u64,
    down: u64,
}

impl Ratio {
    pub fn of(from_hz: u32, to_hz: u32) -> Ratio {
        // SOURCE: common | Euclid's algorithm
        let (mut a, mut b) = (from_hz, to_hz);
        while b > 0 {
            (a, b) = (b, a % b);
        }
        Ratio { up: (to_hz / a) as u64, down: (from_hz / a) as u64 }
    }
    pub fn up(self) -> u64 {
        self.up
    }
    /// Input samples from one that lies on an output sample to the next.
    pub fn down(self) -> u64 {
        self.down
    }
    /// Samples made of the first `n`.
    pub fn out(self, n: u64) -> u64 {
        (n * self.up).div_ceil(self.down)
    }
    /// Samples needed for `n`.
    pub fn back(self, n: u64) -> u64 {
        (n * self.down).div_ceil(self.up)
    }
}

/// One filter at work. Positions count output samples from the last restart.
struct Voice {
    /// `None`: what goes in comes out.
    filter: Option<Box<dyn Resampler>>,
    ratio: Ratio,
    /// Where its first input sample lies, and up to where it has written.
    origin: u64,
    written: u64,
    /// Input samples so far, and output still to be dropped: its delay.
    taken: u64,
    skip: usize,
}

impl Voice {
    fn new(filter: Option<Box<dyn Resampler>>, ratio: Ratio, origin: u64) -> Voice {
        let mut v = Voice { filter, ratio, origin: 0, written: 0, taken: 0, skip: 0 };
        v.begin(origin);
        v
    }

    fn begin(&mut self, origin: u64) {
        self.skip = self.filter.as_mut().map_or(0, |f| {
            f.reset();
            f.delay().round() as usize
        });
        (self.origin, self.written, self.taken) = (origin, origin, 0);
    }

    /// Where its music so far ends.
    fn end(&self) -> u64 {
        self.origin + self.ratio.out(self.taken)
    }

    fn feed(&mut self, input: &[f64], fresh: &mut Vec<f64>, line: &mut Vec<f64>, base: u64) {
        self.taken += input.len() as u64;
        match &mut self.filter {
            Some(f) => {
                fresh.clear();
                f.process(input, fresh);
                self.write(fresh, line, base, u64::MAX);
            }
            None => self.write(input, line, base, u64::MAX),
        }
    }

    fn feed_zeros(&mut self, mut n: u64, fresh: &mut Vec<f64>, line: &mut Vec<f64>, base: u64) {
        while n > 0 {
            let piece = n.min(ZEROS.len() as u64);
            self.feed(&ZEROS[..piece as usize], fresh, line, base);
            n -= piece;
        }
    }

    /// Adds what the filter gave to the line, never beyond `limit`.
    fn write(&mut self, made: &[f64], line: &mut Vec<f64>, base: u64, limit: u64) {
        let drop = self.skip.min(made.len());
        self.skip -= drop;
        let n = (made.len() - drop).min(limit.saturating_sub(self.written) as usize);
        let made = &made[drop..drop + n];
        let at = (self.written - base) as usize;
        // A longer filter that is not that far yet adds to it later.
        line.resize(line.len().max(at), 0.0);
        let over = line.len().saturating_sub(at).min(n);
        line[at..at + over].iter_mut().zip(made).for_each(|(l, x)| *l += x);
        line.extend_from_slice(&made[over..]);
        self.written += n as u64;
    }

    /// Everything up to the place of its last input sample comes out.
    fn finish(&mut self, fresh: &mut Vec<f64>, line: &mut Vec<f64>, base: u64) {
        let end = self.end();
        if let Some(f) = &mut self.filter {
            fresh.clear();
            f.flush(fresh);
            self.write(fresh, line, base, end);
        }
        // A filter without enough of a tail is made up with zeros.
        let want = (end - base) as usize;
        if line.len() < want {
            line.resize(want, 0.0);
        }
        self.written = end;
    }
}

static ZEROS: [f64; 256] = [0.0; 256];

/// A filter that waits for its place, and the input samples over which it takes over.
struct Next {
    filter: Option<Box<dyn Resampler>>,
    fade: usize,
}

pub(crate) struct Line {
    now: Voice,
    /// The filter that hands over, and how far that is: samples done, samples in all.
    old: Option<(Voice, usize, usize)>,
    next: Option<Next>,
    /// Output samples held back.
    reserve: u64,
    /// Samples that stay here when they are used up, for [`Line::back`].
    keep: usize,
    /// Output from the position `base` on, of which the first `head` are used up.
    line: Vec<f64>,
    base: u64,
    head: usize,
    /// Nothing was fed since the last end: nothing is held back either.
    closed: bool,
    fresh: Vec<f64>,
    share: Vec<f64>,
}

impl Line {
    pub fn new(filter: Option<Box<dyn Resampler>>, ratio: Ratio, reserve: usize) -> Line {
        Line { now: Voice::new(filter, ratio, 0), old: None, next: None, reserve: reserve as u64, keep: 0, line: Vec::new(), base: 0, head: 0, closed: true, fresh: Vec::new(), share: Vec::new() }
    }

    /// The last `keep` samples can be had again.
    pub fn keep(&mut self, keep: usize) {
        self.keep = keep;
        self.line.reserve(keep * 3 / 2);
    }
    /// The last `n` samples that were used up are ready once more, or as many of them as there are.
    pub fn back(&mut self, n: usize) -> usize {
        let n = n.min(self.head);
        self.head -= n;
        n
    }
    /// How many can be had again.
    pub fn used(&self) -> usize {
        self.head
    }
    /// What comes next, up to `n` samples, held back or not.
    pub fn peek(&self, n: usize) -> &[f64] {
        &self.line[self.head..self.head + n.min(self.made())]
    }

    /// Forgets everything but the newest filter.
    pub fn restart(&mut self) {
        self.old = None;
        if let Some(next) = self.next.take() {
            self.now.filter = next.filter;
        }
        self.now.begin(0);
        self.line.clear();
        (self.base, self.head, self.closed) = (0, 0, true);
    }

    pub fn into_filter(self) -> Option<Box<dyn Resampler>> {
        self.now.filter
    }

    /// Other music follows, from another rate: the present filter rings out over the beginning of the new one.
    pub fn follow(&mut self, filter: Option<Box<dyn Resampler>>, ratio: Ratio) {
        self.retire();
        self.next = None;
        self.replace(filter, ratio);
        self.retire();
    }

    /// Another filter for the same rates takes over within `fade` input samples, from the next one on that lies on an output sample and
    /// after an exchange that is under way.
    pub fn exchange(&mut self, filter: Option<Box<dyn Resampler>>, fade: usize) {
        self.next = Some(Next { filter, fade: fade.max(1) });
    }

    /// Puts a new voice behind the music so far, and as many zeros into it as the samples held back leave room for.
    fn replace(&mut self, filter: Option<Box<dyn Resampler>>, ratio: Ratio) {
        let end = self.now.end();
        let room = self.reserve.min(end - self.base - self.head as u64);
        // Whole input samples that are whole output samples.
        let steps = room / ratio.up;
        let mut now = Voice::new(filter, ratio, end - steps * ratio.up);
        now.feed_zeros(steps * ratio.down, &mut self.fresh, &mut self.line, self.base);
        self.old = Some((std::mem::replace(&mut self.now, now), 0, 0));
    }

    /// The old filter rings out.
    fn retire(&mut self) {
        if let Some((mut old, _, _)) = self.old.take() {
            old.feed_zeros(old.ratio.back(self.reserve), &mut self.fresh, &mut self.line, self.base);
            old.finish(&mut self.fresh, &mut self.line, self.base);
        }
    }

    pub fn feed(&mut self, mut input: &[f64]) {
        // What is used up goes when it is the larger part: moving the rest costs less than it saves. Here and not in `take`, so that the line
        // never holds a block that is gone beside a new one.
        let gone = self.head.saturating_sub(self.keep);
        if if self.keep == 0 { gone * 2 > self.line.len() } else { gone > self.keep / 4 } {
            self.line.drain(..gone);
            self.base += gone as u64;
            self.head -= gone;
        }
        self.closed &= input.is_empty();
        while !input.is_empty() {
            let mut n = input.len();
            if let Some((old, done, all)) = &mut self.old {
                n = n.min(*all - *done);
                self.share.clear();
                self.share.extend(input[..n].iter().enumerate().map(|(i, x)| x * (1.0 - step((*done + i) as f64 / *all as f64))));
                old.feed(&self.share, &mut self.fresh, &mut self.line, self.base);
                // The rest and not `x * weight`, so that the two shares add up to the sample.
                self.share.iter_mut().zip(input).for_each(|(s, x)| *s = x - *s);
                self.now.feed(&self.share, &mut self.fresh, &mut self.line, self.base);
                *done += n;
                if done == all {
                    self.retire();
                }
            } else {
                if self.next.is_some() {
                    let down = self.now.ratio.down;
                    let to_go = (down - self.now.taken % down) % down;
                    if to_go == 0 {
                        if let Some(next) = self.next.take() {
                            self.replace(next.filter, self.now.ratio);
                            self.old.iter_mut().for_each(|o| o.2 = next.fade);
                        }
                        continue;
                    }
                    n = n.min(to_go as usize);
                }
                self.now.feed(&input[..n], &mut self.fresh, &mut self.line, self.base);
            }
            input = &input[n..];
        }
    }

    /// The music ends here: all of it is ready, to the sample. What is fed next begins afresh, with the newest filter.
    pub fn end(&mut self) {
        self.retire();
        self.now.finish(&mut self.fresh, &mut self.line, self.base);
        if let Some(next) = self.next.take() {
            self.now.filter = next.filter;
        }
        self.now.begin(self.now.end());
        self.closed = true;
    }

    /// Samples that no later filter changes.
    pub fn ready(&self) -> usize {
        if self.closed { self.made() } else { self.made().min((self.now.end().saturating_sub(self.reserve + self.base) as usize).saturating_sub(self.head)) }
    }
    /// Those and the ones held back: there is reason to use them when silence comes next.
    pub fn made(&self) -> usize {
        let written = self.old.iter().map(|o| o.0.written).fold(self.now.written, u64::min);
        (written - self.base) as usize - self.head
    }

    /// The first `n` samples, which are used up with that.
    pub fn take(&mut self, n: usize) -> &[f64] {
        self.head += n;
        &self.line[self.head - n..self.head]
    }

    /// Silence behind the end, which is ready at once.
    pub fn pad(&mut self, n: usize) {
        self.line.resize(self.line.len() + n, 0.0);
        self.now.begin(self.now.origin + n as u64);
    }
}

/// From 0 to 1 with two smooth derivatives; `step(t) + step(1 - t) = 1`.
// SOURCE: common | quintic smoothstep 6t^5 - 15t^4 + 10t^3
pub(crate) fn step(t: f64) -> f64 {
    t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plain windowed sinc at any ratio, `half` input samples to each side and late by whole output samples. Slow and sure.
    struct Sinc {
        ratio: Ratio,
        half: usize,
        cut: f64,
        x: Vec<f64>,
        at: u64,
    }
    impl Sinc {
        fn boxed(ratio: Ratio, half: usize, cut: f64) -> Option<Box<dyn Resampler>> {
            Some(Box::new(Sinc { ratio, half, cut, x: vec![0.0; 2 * half], at: 0 }))
        }
        fn value(&self, t: f64) -> f64 {
            let centre = t.floor() as i64;
            (centre - self.half as i64 + 1..=centre + self.half as i64)
                .map(|k| {
                    let d = t - k as f64;
                    let w = 0.5 + 0.5 * (std::f64::consts::PI * d / self.half as f64).cos();
                    let s = if d == 0.0 { 1.0 } else { (std::f64::consts::PI * d * self.cut).sin() / (std::f64::consts::PI * d * self.cut) };
                    // `x` begins 2 x half samples ahead of the music.
                    self.x.get((k + 2 * self.half as i64) as usize).copied().unwrap_or(0.0) * s * w * self.cut
                })
                .sum()
        }
    }
    impl Resampler for Sinc {
        fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
            self.x.extend_from_slice(input);
            while (self.at * self.ratio.down).div_ceil(self.ratio.up) < (self.x.len() - 2 * self.half) as u64 {
                output.push(self.value((self.at as f64 - self.delay()) * self.ratio.down as f64 / self.ratio.up as f64));
                self.at += 1;
            }
        }
        fn flush(&mut self, output: &mut Vec<f64>) {
            self.process(&vec![0.0; self.ratio.back(self.delay() as u64) as usize + 1], output);
        }
        fn reset(&mut self) {
            self.x = vec![0.0; 2 * self.half];
            self.at = 0;
        }
        fn max_output(&self, input_len: usize) -> usize {
            self.ratio.out(input_len as u64) as usize + 1
        }
        fn delay(&self) -> f64 {
            self.ratio.out(self.half as u64) as f64
        }
    }

    fn tone(n: usize, rate: f64) -> f64 {
        0.5 * (std::f64::consts::TAU * 1000.0 * n as f64 / rate).sin()
    }

    /// Feeds in pieces of `piece` and takes what is ready after each.
    fn run(line: &mut Line, x: &[f64], piece: usize, out: &mut Vec<f64>) {
        for block in x.chunks(piece) {
            line.feed(block);
            let n = line.ready();
            out.extend_from_slice(line.take(n));
        }
    }
    fn finish(line: &mut Line, out: &mut Vec<f64>) {
        line.end();
        let n = line.ready();
        out.extend_from_slice(line.take(n));
    }

    #[test]
    fn lengths_are_exact_at_every_ratio() {
        for (from, to) in [(44_100, 705_600), (48_000, 705_600), (44_100, 48_000), (192_000, 44_100), (96_000, 48_000), (48_000, 48_000)] {
            let ratio = Ratio::of(from, to);
            for n in [1usize, 2, 159, 160, 161, 1000, 4411] {
                let mut line = Line::new(Sinc::boxed(ratio, 8, 0.4), ratio, 100);
                let mut out = Vec::new();
                run(&mut line, &vec![0.1; n], 57, &mut out);
                finish(&mut line, &mut out);
                assert_eq!(out.len() as u64, (n as u64 * to as u64).div_ceil(from as u64), "{n} samples from {from} to {to}");
                // And again without a reset in between.
                run(&mut line, &vec![0.1; n], 1, &mut out);
                finish(&mut line, &mut out);
                assert_eq!(out.len() as u64, 2 * (n as u64 * to as u64).div_ceil(from as u64));
            }
        }
    }

    #[test]
    fn a_change_does_not_depend_on_the_blocks_and_leaves_no_step() {
        for (from, to) in [(44_100u32, 176_400u32), (48_000, 176_400), (96_000, 44_100)] {
            let ratio = Ratio::of(from, to);
            let x: Vec<f64> = (0..6000).map(|n| tone(n, from as f64)).collect();
            let made = |piece: usize| {
                let mut line = Line::new(Sinc::boxed(ratio, 64, 0.4), ratio, 3528);
                let mut out = Vec::new();
                run(&mut line, &x[..2503], piece, &mut out);
                line.exchange(Sinc::boxed(ratio, 32, 0.4), 882);
                run(&mut line, &x[2503..], piece, &mut out);
                finish(&mut line, &mut out);
                out
            };
            let out = made(1);
            assert_eq!(out.len() as u64, ratio.out(6000));
            assert!(out == made(441) && out == made(6000), "the blocks change the output from {from} to {to}");
            // Where both filters are flat, the tone goes on as if nothing had happened. (The plain window is good to 60 dB.)
            let edge = ratio.out(200) as usize;
            for (n, y) in out.iter().enumerate().take(out.len() - edge).skip(edge) {
                assert!((y - tone(n, to as f64)).abs() < 1e-3, "sample {n} of {from} to {to}: {y}");
            }
        }
    }

    #[test]
    fn a_track_of_another_rate_lies_over_the_end_of_the_one_before() {
        // 0.1 s at 44.1 kHz, then 0.1 s at 48 kHz, both to 176.4: 160 and 147 samples each end on a whole output sample.
        let (a, b) = (Ratio::of(44_100, 176_400), Ratio::of(48_000, 176_400));
        let x: Vec<f64> = (0..4410).map(|n| tone(n, 44_100.0)).collect();
        let y: Vec<f64> = (0..4800).map(|n| tone(n, 48_000.0)).collect();
        let mut line = Line::new(Sinc::boxed(a, 64, 0.4), a, 3528);
        let mut out = Vec::new();
        run(&mut line, &x, 441, &mut out);
        line.follow(Sinc::boxed(b, 64, 0.4 * 44.1 / 48.0), b);
        run(&mut line, &y, 480, &mut out);
        finish(&mut line, &mut out);
        assert_eq!(out.len(), 2 * 17_640);
        // Whatever filter is used, samples of two rates that meet are not quite the tone's: 4e-4 here. Put end to end, without the ringing
        // of either beyond the border, they would be off by 0.016.
        for n in 16_640..18_640 {
            assert!((out[n] - tone(n, 176_400.0)).abs() < 1e-3, "sample {n}: {} for {}", out[n], tone(n, 176_400.0));
        }
    }

    #[test]
    fn without_a_filter_every_sample_stays() {
        let mut line = Line::new(None, Ratio::of(1, 1), 50);
        let x: Vec<f64> = (0..500).map(|n| tone(n, 48_000.0)).collect();
        let mut out = Vec::new();
        run(&mut line, &x, 33, &mut out);
        assert_eq!((line.ready(), line.made()), (0, 50), "the last moment is held back");
        finish(&mut line, &mut out);
        assert_eq!(out, x);
        line.pad(7);
        assert_eq!(line.take(7), [0.0; 7]);
        run(&mut line, &x, 33, &mut out);
        finish(&mut line, &mut out);
        assert_eq!(out[500..], x);
    }

    /// What a line keeps can be taken once more, as often as one likes, and it is the same; also behind the end, and from another line of the same music.
    #[test]
    fn what_was_taken_can_be_taken_again() {
        let ratio = Ratio::of(44_100, 88_200);
        let line = || Line::new(Sinc::boxed(ratio, 8, 0.4), ratio, 100);
        let x: Vec<f64> = (0..20_000).map(|n| tone(n, 44_100.0) + (n % 7) as f64 * 0.01).collect();
        let mut plain = Vec::new();
        let mut l = line();
        run(&mut l, &x, 441, &mut plain);
        finish(&mut l, &mut plain);

        let mut l = line();
        l.keep(3000);
        let (mut got, mut at) = (Vec::new(), 0);
        for (i, block) in x.chunks(441).enumerate() {
            l.feed(block);
            let n = l.ready() * (i % 3) / 2;
            got.truncate(at);
            got.extend_from_slice(l.take(n.min(l.ready())));
            at = got.len();
            assert!(l.used() >= at.min(3000));
            let back = l.back((i * 577) % 3000);
            at -= back;
            assert_eq!(l.peek(50), &plain[at..at + l.peek(50).len()]);
        }
        got.truncate(at);
        finish(&mut l, &mut got);
        assert_eq!(l.back(2500), 2500);
        got.truncate(got.len() - 2500);
        let n = l.ready();
        got.extend_from_slice(l.take(n));
        assert!(got == plain);
    }
}
