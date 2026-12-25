// SPDX-License-Identifier: MIT
//! Two models of the music, and which of them to believe: each has to restore tops of this very music that were not cut.

use crate::curve::arch;
use crate::frame::{Knobs, Solver};

/// Frame of the fine model at the base rate; it sees single partials. The smooth one sees the shape of the spectrum only and takes the middle half.
pub const FRAME: usize = 4096;
/// Tops tried per frame, samples in one at most and together at most.
const TOPS: usize = 6;
const LONG: usize = 64;
const TRIED: usize = 80;

/// One cut sample of a frame: where, what the file says, first guess of its size.
#[derive(Clone, Copy, Default)]
pub struct Cut {
    pub at: usize,
    pub low: f64,
    pub guess: f64,
}

pub struct Choice {
    times: usize, // samples for each one at the base rate
    half: usize,
    fine: Solver,
    smooth: Solver,
    window: Vec<f64>,
    short: Vec<f64>,
    frame: Vec<f64>,
    /// Restored sizes and their weights, one per cut sample.
    pub value: Vec<f64>,
    pub weight: Vec<f64>,
    tried: Vec<(usize, usize)>,
    error: [f64; 2],
    /// Trust in the smooth model, 0 to 1.
    pub trust: f64,
    pub knobs: (f64, f64, f64),
}

fn sine(n: usize) -> Vec<f64> {
    (0..n).map(|i| (std::f64::consts::PI * (i as f64 + 0.5) / n as f64).sin()).collect()
}

impl Choice {
    /// `times`: 1 at 44.1 or 48 kHz, 2 at twice that.
    pub fn new(fine: Knobs, smooth: Knobs, times: usize) -> Self {
        let n = FRAME * times;
        Choice {
            times, half: n / 2,
            fine: Solver::new(Knobs { frame: n, ..fine }), smooth: Solver::new(Knobs { frame: n / 2, ..smooth }), window: sine(n), short: sine(n / 2), frame: vec![0.0; n],
            value: Vec::with_capacity(n), weight: Vec::with_capacity(n), tried: Vec::with_capacity(TOPS), error: [0.0; 2], trust: 0.0, knobs: (0.8, 2.0, 0.2),
        }
    }

    pub fn reset(&mut self) {
        self.error = [0.0; 2];
        self.trust = 0.0;
    }

    /// `y`: the samples of the frame, as the file has them. `cuts` in order of place.
    pub fn solve(&mut self, y: &[f64], cuts: &[Cut]) {
        self.value.clear();
        self.value.resize(cuts.len(), 0.0);
        self.weight.clear();
        self.weight.resize(cuts.len(), 0.0);
        if cuts.is_empty() { return }
        if self.knobs.1 > 0.0 { self.test(y, cuts) }
        for which in 0..2 {
            let share = if which == 1 { self.trust } else { 1.0 - self.trust };
            if share == 0.0 { continue }
            self.run(which, y, cuts, 0);
            let (from, w) = if which == 1 { (self.half / 2, &self.short) } else { (0, &self.window) };
            let s = if which == 1 { &self.smooth } else { &self.fine };
            let mut j = 0;
            for (i, c) in cuts.iter().enumerate() {
                if c.at < from || c.at - from >= w.len() { continue }
                let w = w[c.at - from];
                self.value[i] += share * w * s.value[j];
                self.weight[i] += share * w * w;
                j += 1;
            }
        }
        for (v, w) in self.value.iter_mut().zip(&self.weight) {
            if *w > 0.0 { *v /= *w }
        }
    }

    /// Runs one model: on the cut samples, or (`test`) on the tried tops with the cut samples at their guesses.
    fn run(&mut self, which: usize, y: &[f64], cuts: &[Cut], test: usize) {
        let half = self.half;
        let (s, w, from) = if which == 1 { (&mut self.smooth, &self.short, half / 2) } else { (&mut self.fine, &self.window, 0) };
        let n = w.len();
        for l in [&mut s.sign, &mut s.low, &mut s.value] { l.clear() }
        s.index.clear();
        self.frame[..n].iter_mut().zip(&y[from..]).zip(w).for_each(|((f, y), w)| *f = y * w);
        if test > 0 {
            for c in cuts {
                if c.at >= from && c.at < from + n { self.frame[c.at - from] = c.guess.max(c.low.abs()).copysign(c.low) * w[c.at - from] }
            }
            for &(a, b) in &self.tried {
                let sign = y[a].signum();
                let low = y[a].abs().min(y[b - 1].abs());
                for i in a..b {
                    let w = w[i - from];
                    s.index.push(i - from);
                    s.sign.push(sign);
                    s.low.push(low * w);
                    self.frame[i - from] = sign * low * w;
                }
                arch(y, a, b, |i, v| s.value.push((low + v.abs().min(0.5 * low)) * w[i - from]));
            }
        } else {
            for c in cuts {
                if c.at < from || c.at - from >= n { continue }
                let w = w[c.at - from];
                s.index.push(c.at - from);
                s.sign.push(c.low.signum());
                s.low.push(c.low.abs() * w);
                s.value.push(c.guess.max(c.low.abs()) * w);
            }
        }
        if !s.index.is_empty() { s.solve(&self.frame[..n]) }
    }

    /// Hides tops that were not cut, as long as the cut ones are, and compares how well each model restores them.
    fn test(&mut self, y: &[f64], cuts: &[Cut]) {
        // length of a typical cut, by samples: half of them lie in longer ones
        let (mut sum, mut i) = (0.0, 0);
        while i < cuts.len() {
            let a = i;
            while i + 1 < cuts.len() && cuts[i + 1].at == cuts[i].at + 1 && cuts[i + 1].low * cuts[a].low > 0.0 { i += 1 }
            i += 1;
            sum += ((i - a) as f64).powi(2);
        }
        let l = ((sum / cuts.len() as f64).round() as usize).clamp(1, LONG * self.times);
        self.tried.clear();
        // tops of the middle of the frame, the largest first
        let (lo, hi) = (self.half / 2 + 2 * l + 8, self.half / 2 + self.half - 2 * l - 8);
        if hi <= lo { return }
        let mut total = 0;
        let mut under = f64::INFINITY;
        while self.tried.len() < TOPS && total + l <= (TRIED * self.times).max(l) {
            let (mut top, mut at) = (0.0, 0);
            for i in lo..hi {
                let v = y[i].abs();
                if v > top && v < under && v >= y[i - 1].abs() && v >= y[i + 1].abs() { (top, at) = (v, i) }
            }
            if top <= 0.0 { break }
            under = top;
            // the `l` samples around it that are largest
            let (mut a, mut b) = (at, at + 1);
            while b - a < l {
                if y[a - 1] * y[at] >= y[b] * y[at] { a -= 1 } else { b += 1 }
            }
            let margin = l.max(4);
            let clear = !cuts.iter().any(|c| c.at + margin >= a && c.at < b + margin) && !self.tried.iter().any(|t| t.1 + margin > a && t.0 < b + margin);
            if clear && y[a] * y[at] > 0.0 && y[b - 1] * y[at] > 0.0 {
                self.tried.push((a, b));
                total += l;
            }
        }
        if self.tried.is_empty() { return }
        self.tried.sort_unstable();
        let mut e = [0.0; 2];
        let half = self.half;
        for which in 0..2 {
            self.run(which, y, cuts, 1);
            let (s, w, from) = if which == 1 { (&self.smooth, &self.short, half / 2) } else { (&self.fine, &self.window, 0) };
            for (j, &i) in s.index.iter().enumerate() {
                e[which] += (s.value[j] / w[i] - y[i + from].abs()).powi(2);
            }
        }
        for (a, b) in self.error.iter_mut().zip(e) {
            *a = self.knobs.0 * *a + b;
        }
        let t = 1.0 / (1.0 + (self.error[1] / self.error[0].max(1e-30)).powf(self.knobs.1));
        self.trust = if t < self.knobs.2 { 0.0 } else if t > 1.0 - self.knobs.2 { 1.0 } else { t };
    }
}
