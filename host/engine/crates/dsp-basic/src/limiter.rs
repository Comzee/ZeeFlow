// SPDX-License-Identifier: MIT
//! A plain peak limiter that looks ahead.
//!
//! Music mastered to full scale can go above it once it is upsampled, because the peaks between the samples become samples.
//! Without a limiter they are cut off, which is distortion. This one sees a peak 1.5 ms before it leaves and is already
//! turned down when it does.
//!
//! For each sample the gain that would bring it to full scale is known at once. The lowest of these over the window, and
//! then their average over the same length, is a gain that is low enough for every sample and moves without corners. Below
//! full scale nothing is changed, not even the last bit.
//!
//! Each channel limits by itself, so during a peak the image may shift a little for some milliseconds.

use dsp_api::Process;

const LOOK_AHEAD_S: f64 = 0.0015;
/// After a peak the gain comes back by 63 % in this time.
const RELEASE_S: f64 = 0.05;

pub struct Limiter {
    window: usize,
    /// The last `window` samples, and what is taken off (1 - gain) at each of them.
    samples: Vec<f64>,
    cuts: Vec<f64>,
    at: usize,
    sum: f64,
    /// Entries of `cuts` that are not 0: when there are none the sum is exactly 0 again.
    active: usize,
    cut: f64,
    keep: f64,
    /// The highest cut wanted in the window: positions and values, falling, in a ring of `window` places.
    peaks: Vec<(u64, f64)>,
    first: usize,
    count: usize,
    time: u64,
}

impl Limiter {
    pub fn new(rate_hz: u32) -> Limiter {
        let window = ((rate_hz as f64 * LOOK_AHEAD_S) as usize).max(1);
        Limiter {
            window,
            samples: vec![0.0; window],
            cuts: vec![0.0; window],
            at: 0,
            sum: 0.0,
            active: 0,
            cut: 0.0,
            keep: (-1.0 / (RELEASE_S * rate_hz as f64)).exp(),
            peaks: vec![(0, 0.0); window],
            first: 0,
            count: 0,
            time: 0,
        }
    }

    /// The highest cut wanted by this sample and the `window - 1` before it.
    fn highest(&mut self, cut: f64) -> f64 {
        let w = self.window;
        if self.count > 0 && self.peaks[self.first].0 + w as u64 <= self.time {
            self.first = (self.first + 1) % w;
            self.count -= 1;
        }
        while self.count > 0 && self.peaks[(self.first + self.count - 1) % w].1 <= cut {
            self.count -= 1;
        }
        if cut > 0.0 {
            self.peaks[(self.first + self.count) % w] = (self.time, cut);
            self.count += 1;
        }
        self.time += 1;
        if self.count > 0 { self.peaks[self.first].1 } else { 0.0 }
    }
}

impl Process for Limiter {
    fn process(&mut self, block: &mut [f64]) {
        for x in block {
            let size = x.abs();
            let wanted = self.highest(if size > 1.0 { 1.0 - 1.0 / size } else { 0.0 });
            self.cut = wanted.max(self.cut * self.keep);
            if self.cut < 1e-9 {
                self.cut = 0.0;
            }
            let old = std::mem::replace(&mut self.cuts[self.at], self.cut);
            self.active = self.active + (self.cut != 0.0) as usize - (old != 0.0) as usize;
            self.sum = if self.active == 0 { 0.0 } else { self.sum + self.cut - old };
            // The sample that entered `window - 1` steps ago leaves now.
            self.samples[self.at] = *x;
            self.at = (self.at + 1) % self.window;
            let leaving = self.samples[self.at];
            *x = if self.sum == 0.0 { leaving } else { leaving * (1.0 - self.sum / self.window as f64) };
        }
    }
    fn reset(&mut self) {
        self.samples.fill(0.0);
        self.cuts.fill(0.0);
        (self.at, self.sum, self.active, self.cut, self.first, self.count, self.time) = (0, 0.0, 0, 0.0, 0, 0, 0);
    }
    fn delay(&self) -> usize {
        self.window - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn below_full_scale_only_the_delay_is_seen() {
        let mut l = Limiter::new(48_000);
        let x: Vec<f64> = (0..5000).map(|i| (i as f64 * 0.7).sin()).collect();
        let mut y = x.clone();
        y.chunks_mut(97).for_each(|c| l.process(c));
        assert_eq!(l.delay(), 71);
        assert_eq!(x[..5000 - 71], y[71..]);
    }

    #[test]
    fn peaks_stay_at_full_scale_and_it_lets_go_completely() {
        let mut l = Limiter::new(48_000);
        // Loud for a while, with single high peaks; then quiet for two seconds.
        let x: Vec<f64> = (0..148_000)
            .map(|i| if i < 48_000 { (i as f64 * 0.37).sin() * if i % 1013 == 0 { 3.0 } else { 1.3 } } else { 0.5 * (i as f64 * 0.37).sin() })
            .collect();
        let mut y = x.clone();
        y.chunks_mut(1000).for_each(|c| l.process(c));
        assert!(y.iter().all(|v| v.abs() <= 1.0 + 1e-12));
        assert!(y[10_000..48_000].iter().any(|v| v.abs() > 0.3), "it turned down far too much");
        assert_eq!(x[140_000..147_900], y[140_071..147_971]);
        l.reset();
        let mut z = x.clone();
        l.process(&mut z);
        assert_eq!(y, z);
    }
}
