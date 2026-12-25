// SPDX-License-Identifier: MIT
//! `limiter-crest`: short corrections above 20 kHz take the tips off, and one slow gain for all channels, which sees 160 ms ahead, does the rest.
//! What it is good for, what it costs and how it works: `docs/dsp/level.md`.

use crate::lanes::{dot, largest};
use crate::spline::Span;
use crate::units::{db_to_gain, gain_to_db};
use dsp_api::LinkedProcess;
use std::f64::consts::PI;

// SOURCE: own | docs/dsp/level.md "The crest limiter"
/// The most a correction may have in a frame: root mean square, and at any sample.
const RMS: f64 = 0.022;
const PEAK: f64 = 0.42;
/// Rounds over a frame at most.
const SWEEPS: usize = 12;
/// Frames of about 10 ms from in to out.
const DEPTH: usize = 16;
/// The way back up, dB a second.
const RELEASE: f64 = 0.70;

struct Design {
    hop: usize,
    pad: usize,
    step_db: f64,
    pulse: Vec<f64>,
}

impl Design {
    fn new(rate: u32) -> Self {
        // Memory has a limit at any rate. Below 88.2 kHz, and above the rates of PCM, there is only the gain.
        let hop = ((rate.saturating_add(50) / 100) as usize).clamp(1, 24000);
        let pulse = if (88200..=1536000).contains(&rate) {
            high_pass(rate as f64)
        } else {
            vec![]
        };
        let pad = if pulse.is_empty() { 0 } else { hop / 5 };
        Self { hop, pad, step_db: RELEASE * hop as f64 / rate.max(1) as f64, pulse }
    }

    /// Where the frame ends: in a quiet place, so that no peak is split. It may lie up to 2 ms early; the delay stays the same.
    fn cut(&self, lanes: &[Lane]) -> usize {
        let width = self.pulse.len();
        let end = self.hop + self.pad;
        if width == 0 { return end; }
        let mut best = (f64::INFINITY, end);
        for i in (self.hop..=end-width).step_by(width/4) {
            let peak = lanes.iter().map(|l| largest(&l.x[i..i+width])).fold(0., f64::max);
            if peak < best.0 { best = (peak, i + width/2); }
            if peak < 0.94 { break; }
        }
        best.1
    }
}

/// The pulse: what a low-pass at 25 kHz leaves of a click, 1 in the middle. [1, 2, 1] takes out what is at half the rate, so that it adds little between
/// the samples.
// SOURCE: common | spectral inversion of a Kaiser-windowed sinc
fn high_pass(rate: f64) -> Vec<f64> {
    use crate::analysis::bessel_i0;
    let radius = (rate * 0.00032).ceil() as i32;
    let f = 2. * 25000. / rate;
    let beta = 9.6;
    let normal = bessel_i0(beta);
    let pulse = |n: i32| {
        if n == 0 { return 1. - f; }
        if n.abs() > radius { return 0.; }
        let a = PI * n as f64;
        let t = n as f64 / radius as f64;
        let w = bessel_i0(beta * (1. - t*t).sqrt()) / normal;
        -w * (f*a).sin() / a
    };
    let smoothed = |n| 2. * pulse(n) + (pulse(n-1) + pulse(n+1));
    let centre = smoothed(0);
    (-radius-1..=radius+1).map(|n| smoothed(n) / centre).collect()
}

/// What is no number, or more than 36 dB over full scale, is a fault and not music.
#[inline]
fn clean(x: f64) -> f64 {
    if x.abs() <= 64. { x } else { 0. }
}

/// Takes the tips off `x` with pulses, into `z`, and returns the peak that is left: measured, because the rounds need not arrive.
// SOURCE: own | docs/dsp/level.md "The crest limiter"
fn reduce(x: &[f64], z: &mut [f64], pulse: &[f64], top: f64) -> f64 {
    if top <= 1. || pulse.is_empty() { return top; }
    let r = pulse.len()/2;
    let n = x.len();
    let minimum = (top / (1. + PEAK)).max(1.);
    let budget = PEAK * minimum;
    let mut target = minimum;
    // The work goes to the highest peaks, one sample in 140 at most: a long overload is for the gain.
    let max_points = n.div_ceil(140);
    let mut bins = [0usize; 32];
    for &v in x {
        if v.abs() > target {
            let b = ((v.abs() - target) * (32./budget)) as usize;
            bins[b.min(31)] += 1;
        }
    }
    let mut count = 0;
    for (i,b) in bins.into_iter().enumerate().rev() {
        count += b;
        if count > max_points {
            target += (i+1) as f64 * (budget/32.);
            break;
        }
    }
    if target >= top { return top; }

    z.copy_from_slice(x);
    let mut left = 40*n / pulse.len();
    for _ in 0..SWEEPS {
        let mut changed = false;
        for i in r..n-r {
            let v = z[i];
            // Both limits at once, or a neighbour's correction could use up what the whole frame may have.
            let error = v - x[i];
            let excess = if v.abs() > target {
                (v.abs() - target).copysign(v)
            } else if error.abs() > budget {
                (error.abs() - budget).copysign(error)
            } else {
                continue;
            };
            if excess.abs() <= 1e-10 { continue; }
            if left == 0 { break; }
            left -= 1;
            // No pulse crosses silence: a mute, a broken sample, a channel that is left out. The gain takes such a peak.
            if x[i-r..=i+r].contains(&0.) { continue; }
            let a = 1.25 * excess;
            for (s, h) in z[i-r..=i+r].iter_mut().zip(pulse) { *s -= a * h; }
            changed = true;
        }
        if !changed || left == 0 { break; }
    }

    for (s, v) in z.iter_mut().zip(x) { *s -= v; }
    let allowed = (RMS * minimum * (n as f64).sqrt()).min(0.06 * dot(x,x).sqrt());
    let limit = (allowed / dot(z,z).sqrt()).min(budget / largest(z)).min(1.);
    for (s, v) in z.iter_mut().zip(x) { *s = v + limit * *s; }
    largest(z).min(top)
}

struct Lane {
    x: Vec<f64>,
    z: Vec<f64>,
    before: f64,
    after: f64,
}

struct Frame {
    lanes: Vec<Lane>,
    first: usize,
    end: usize,
    db: f64,
}

impl Frame {
    fn new(d: &Design, channels: usize) -> Self {
        let buffer = || vec![0.; d.hop+d.pad];
        let lanes = (0..channels).map(|_| Lane { x: buffer(), z: buffer(), before: 0., after: 0. }).collect();
        Self { lanes, first: d.pad, end: 0, db: 0. }
    }

    fn analyse(&mut self, d: &Design) {
        self.end = d.cut(&self.lanes);
        let mut peak = 1_f64;
        for l in &mut self.lanes {
            let x = &l.x[self.first..self.end];
            l.before = largest(x);
            l.after = reduce(x, &mut l.z[self.first..self.end], &d.pulse, l.before);
            peak = peak.max(l.after);
        }
        self.db = gain_to_db(peak);
    }

    fn carry_to(&self, d: &Design, next: &mut Frame) {
        next.first = self.end - d.hop;
        for (l, new) in self.lanes.iter().zip(&mut next.lanes) {
            new.x[next.first..d.pad].copy_from_slice(&l.x[self.end..]);
        }
    }

    fn render(&self, out: &mut [Vec<f64>], knots: [f64; 4]) {
        let span = Span::new(knots);
        let cap = knots.into_iter().fold(0., f64::max).recip();
        let length = (self.end - self.first) as f64;
        for (l, block) in self.lanes.iter().zip(out) {
            let range = self.first..self.end;
            let x = &l.x[range.clone()];
            let z = &l.z[range.clone()];
            let y = &mut block[range];
            // Only as much of the correction as the gain leaves to do.
            let mix = if l.before > cap && l.after < l.before {
                ((l.before - cap) / (l.before - l.after)).min(1.)
            } else { 0. };
            if l.before <= 1. && span.constant() == Some(1.) {
                y.copy_from_slice(x);
                continue;
            }
            for (i, (s, &v)) in y.iter_mut().zip(x).enumerate() {
                let corrected = if mix == 0. { v } else { v + mix*(z[i]-v) };
                *s = (corrected * span.at(i as f64 / length)).clamp(-1.,1.);
            }
        }
    }
}

/// The limiter. It stands behind the volume, as the last process.
pub struct CrestLimiter {
    design: Design,
    frames: Vec<Frame>,
    out: Vec<Vec<f64>>,
    at: usize,
    filled: usize,
    /// Nothing has come out yet.
    fresh: bool,
    /// The last four gains, the points of the curve.
    knots: [f64;4],
    /// How far down the newest gain is, dB.
    down: f64,
}

impl CrestLimiter {
    pub fn new(rate_hz: u32, channels: usize) -> Self {
        let design = Design::new(rate_hz);
        let frames = (0..DEPTH).map(|_| Frame::new(&design, channels)).collect();
        let out = vec![vec![0.; design.hop+design.pad]; channels];
        Self { design, frames, out, at: 0, filled: 0, fresh: true, knots: [1.;4], down: 0. }
    }

    fn advance(&mut self) {
        let d = &self.design;
        self.frames[DEPTH-1].analyse(d);
        self.filled = (self.filled+1).min(DEPTH);
        if self.filled == DEPTH {
            // Four gains make the curve of a frame, so each gain does all that its own frame and the next three need. A peak further off
            // weighs less, so that the way down is smooth.
            let mut db = 0_f64;
            for (i, f) in self.frames.iter().enumerate() {
                let t = i.saturating_sub(3) as f64 / (DEPTH-4) as f64;
                db = db.max(f.db * (1. - t*t*(3.-2.*t)));
            }
            // In silence nobody hears it return at once.
            if self.frames[0].lanes.iter().all(|l| l.before == 0.) { self.down = 0.; }
            self.down = db.max(self.down - d.step_db);
            let g = db_to_gain(-self.down);
            if self.fresh { self.knots.fill(g); }
            self.knots.rotate_left(1);
            self.knots[3] = g;
            for block in &mut self.out { block.copy_within(d.hop..,0); }
            self.frames[0].render(&mut self.out,self.knots);
            self.fresh = false;
        }
        self.frames.rotate_left(1);
        let (prev, next) = self.frames.split_at_mut(DEPTH-1);
        prev[DEPTH-2].carry_to(d, &mut next[0]);
        self.at = 0;
    }
}

impl LinkedProcess for CrestLimiter {
    fn delay(&self) -> usize { DEPTH*self.design.hop+self.design.pad }

    fn reset(&mut self) {
        self.at = 0;
        self.filled = 0;
        self.fresh = true;
        self.knots = [1.;4];
        self.down = 0.;
        for block in &mut self.out { block.fill(0.); }
        self.frames[DEPTH-1].first = self.design.pad;
    }

    fn process(&mut self, channels: &mut [&mut [f64]]) {
        let len = channels.iter().map(|c| c.len()).min().unwrap_or(0);
        for (i, c) in channels.iter_mut().enumerate() {
            c[if i < self.out.len() { len } else { 0 }..].fill(0.);
        }
        let mut done = 0;
        while done < len {
            let n = (len-done).min(self.design.hop-self.at);
            let begin = self.design.pad + self.at;
            for (i,l) in self.frames[DEPTH-1].lanes.iter_mut().enumerate() {
                let dest = &mut l.x[begin..begin+n];
                if let Some(c) = channels.get_mut(i) {
                    let part = &mut c[done..done+n];
                    for (x, &v) in dest.iter_mut().zip(part.iter()) { *x = clean(v); }
                    part.copy_from_slice(&self.out[i][self.at..self.at+n]);
                } else { dest.fill(0.); }
            }
            self.at += n;
            done += n;
            if self.at == self.design.hop { self.advance(); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_correction_stays_within_its_limits_even_when_the_rounds_give_up() {
        for rate in [88200, 123001, 352800, 705600, 1536000] {
            let d = Design::new(rate);
            let mut z = vec![0.; d.hop];
            for width in [1, 2, 7, 23, 120] {
                for peak in [1.01, 1.17, 1.7, 4., 64.] {
                    let mut x = vec![0.2; d.hop];
                    x[d.hop/3..d.hop/3+width].fill(peak);
                    let after = reduce(&x, &mut z, &d.pulse, peak);
                    if after >= peak { continue; }
                    let error: Vec<_> = z.iter().zip(&x).map(|(a, b)| a-b).collect();
                    let most = after.max(1.) + 1e-12;
                    assert!(largest(&error) <= PEAK * most);
                    assert!((dot(&error, &error)/x.len() as f64).sqrt() <= RMS * most);
                    assert_eq!(largest(&z), after);
                }
            }
        }
    }
}
