// SPDX-License-Identifier: MIT
//! The filter of the side for two loudspeakers 30 degrees to each side, nearest in time, and the early returns.
//!
//! In [`crate::stage`] the filter is the best compromise of level, time and tone; here it is S = (1 - r) / (1 + r), which gives the ears the
//! ratio r of two loudspeakers. Where near and far nearly cancel, S is held back by more level between the ears, never by less time.

use crate::delay::SPEED_OF_SOUND;
use crate::fft::inverse;
use crate::ir::Ir;
use crate::{clean, ease};
use num_complex::Complex64 as C;
use std::f64::consts::TAU;

/// The most that near and far ear add up to for a tone on one side: 6 dB.
// SOURCE: own | docs/dsp/stage-notes.md "Time first": with 5 dB the level between the ears is off by 0.7 dB more, with 7 dB the sides get 0.6 dB more colour
const MOST: f64 = 2.0;

/// Far ear over near ear for a distant loudspeaker 30 degrees to one side of a rigid sphere with ears at 90 degrees.
// SOURCE: public | the series of a plane wave on a rigid sphere (Lord Rayleigh 1904; NIST DLMF 10.51 and 10.60). At the surface the Wronskian leaves
// 1 / h'(ka) of each term; the Legendre polynomials at cos 60 and cos 120 degrees differ in the sign of the odd terms.
fn sphere(hz: f64) -> C {
    let x = TAU * hz * 0.0875 / SPEED_OF_SOUND;
    // Hankel functions, all divided by the first; upwards the recurrence is stable for them.
    let (mut h, mut next) = (C::new(1.0, 0.0), C::new(1.0 / x, 1.0));
    let (mut before, mut legendre, mut turn) = (0.0, 1.0, C::new(1.0, 0.0));
    let (mut near, mut far) = (C::default(), C::default());
    for n in 0..x.ceil() as usize + 22 {
        let m = n as f64;
        let term = (2.0 * m + 1.0) * legendre * turn / (m / x * h - next);
        near += term;
        far += if n % 2 == 0 { term } else { -term };
        (before, legendre) = (legendre, ((m + 0.5) * legendre - m * before) / (m + 1.0));
        (h, next) = (next, (2.0 * m + 3.0) / x * next - h);
        turn = C::new(-turn.im, turn.re);
    }
    far / near
}

/// The filter of the side; `top` is where the ears are alike no more and the channels stay apart.
fn side(hz: f64, top: f64) -> C {
    if hz == 0.0 {
        return C::default();
    }
    if hz >= top {
        return C::new(1.0, 0.0);
    }
    let r = sphere(hz);
    // With |r| = exp(-u) and phase p: (|near| + |far|)^2 = (cosh u + 1) / (cosh u + cos p). Solved for the least u within MOST.
    let least = (1.0 - MOST * MOST * r.re / r.norm()) / (MOST * MOST - 1.0);
    let size = if least > 1.0 { r.norm().min((-least.acosh()).exp()) } else { r.norm() };
    // At half the rate the ratio has to be real, so it goes to nothing before.
    let start = 20_000f64.min(0.92 * top);
    let r = r / r.norm() * size * ease(((top - hz) / (top - start)).clamp(0.0, 1.0));
    (1.0 - r) / (1.0 + r)
}

/// 6 ms to each side: a phase like this needs a filter that also looks ahead.
pub(super) fn filter(rate: u32) -> Ir {
    let n = (rate as usize / 30).next_power_of_two();
    let top = (0.5 * rate as f64).min(24_000.0);
    let h = inverse((0..=n / 2).map(|i| side(rate as f64 * i as f64 / n as f64, top)).collect(), n);
    let lead = (0.006 * rate as f64).round() as usize;
    let window = |i: usize| ease((1.5 - 1.5 * i.abs_diff(lead) as f64 / lead as f64).min(1.0));
    let mut taps: Vec<f64> = (0..=2 * lead).map(|i| h[(n + i - lead) % n] * window(i)).collect();
    taps[lead] -= taps.iter().sum::<f64>();
    Ir { rate, taps, lead }
}

/// Three early returns of the side alone, not alike for the ears. The middle has none.
pub(super) struct Room {
    past: Vec<f64>,
    at: usize,
    taps: [([usize; 2], [f64; 2]); 3],
    dull: f64,
    pole: f64,
}

impl Room {
    pub(super) fn new(rate: u32) -> Room {
        // SOURCE: own | times in ms and factors chosen by hand; the level so that what the ears get apart is 30 dB below the direct sound
        let taps = [([5.3, 5.78], [0.06, 0.0324]), ([10.34, 9.91], [-0.024, -0.0444]), ([16.7, 16.94], [0.0294, 0.0204])];
        let late = |ms: f64| (rate as f64 * ms * 1e-3).round() as usize;
        Room { past: vec![0.0; late(19.0)], at: 0, taps: taps.map(|(ms, g)| (ms.map(late), g)), dull: 0.0, pole: (-TAU * 5200.0 / rate as f64).exp() }
    }
    pub(super) fn next(&mut self, side: f64) -> [f64; 2] {
        self.dull = clean(side + self.pole * (self.dull - side));
        self.past[self.at] = self.dull;
        let n = self.past.len();
        let read = |late: usize| self.past[if self.at >= late { self.at - late } else { self.at + n - late }];
        let y = self.taps.iter().fold([0.0; 2], |y, (late, g)| [y[0] + g[0] * read(late[0]), y[1] + g[1] * read(late[1])]);
        self.at = if self.at + 1 == n { 0 } else { self.at + 1 };
        y
    }
    pub(super) fn reset(&mut self) {
        self.past.fill(0.0);
        (self.at, self.dull) = (0, 0.0);
    }
}
