// SPDX-License-Identifier: MIT
//! The quick volume: a change is over in about 10 ms. `volume::Volume` takes 100 ms and is the one without a trace.
//!
//! Commands are averaged over steps of 2.5 ms, weighted by how long each was in force, and a cubic B-spline runs through
//! the averages. So the gain follows any storm of commands smoothly and never leaves the range of what was asked for.

use crate::{spline::Span, volume::{amplify, silence_if_broken as clean, usable_gain}};
use dsp_api::Process;

/// One channel, without delay. `reset` goes to the last target at once.
pub struct Fader {
    hop: usize,
    pos: usize,
    knots: [f64; 4],
    span: Span,
    target: f64,
    changed_at: usize,
    area: f64,
}

impl Fader {
    pub fn new(hz: u32, initial: f64) -> Self {
        let initial = usable_gain(initial).unwrap_or(0.);
        let knots = [initial; 4];
        Self {
            hop: ((hz / 400) as usize).max(1),
            pos: 0, knots, span: Span::new(knots), target: initial,
            changed_at: 0, area: 0.,
        }
    }

    /// Go to `gain`, from the next sample on, also in the middle of a change. Anything not finite is ignored.
    pub fn set(&mut self, gain: f64) {
        let Some(gain) = usable_gain(gain) else { return };
        if gain != self.target {
            self.area += (self.pos - self.changed_at) as f64 * self.target;
            self.changed_at = self.pos;
            self.target = gain;
        }
    }

    /// After this many samples at most the gain is exactly the one asked for.
    pub fn settle_samples(&self) -> usize {
        5 * self.hop
    }

    /// Come up from silence to the gain in force: at the start and after a seek.
    pub fn fade_in(&mut self) {
        self.restart(0.);
    }

    fn restart(&mut self, initial: f64) {
        self.pos = 0;
        self.changed_at = 0;
        self.area = 0.;
        self.knots = [initial; 4];
        self.span = Span::new(self.knots);
    }

    fn advance(&mut self) {
        let mean = if self.changed_at == 0 {
            self.target
        } else {
            (self.area + (self.hop - self.changed_at) as f64 * self.target) / self.hop as f64
        };
        self.knots.rotate_left(1);
        self.knots[3] = mean;
        self.span = Span::new(self.knots);
        self.pos = 0;
        self.changed_at = 0;
        self.area = 0.;
    }
}

impl Process for Fader {
    fn process(&mut self, mut block: &mut [f64]) {
        while !block.is_empty() {
            let n = block.len().min(self.hop - self.pos);
            let (part, rest) = block.split_at_mut(n);
            match self.span.constant() {
                Some(0.) => part.fill(0.),
                Some(1.) => part.iter_mut().for_each(|x| *x = clean(*x)),
                Some(g) => part.iter_mut().for_each(|x| *x = amplify(*x, g)),
                None => {
                    let step = 1. / self.hop as f64;
                    for (i, x) in part.iter_mut().enumerate() {
                        *x = amplify(*x, self.span.at((self.pos + i) as f64 * step));
                    }
                }
            }
            self.pos += n;
            if self.pos == self.hop { self.advance(); }
            block = rest;
        }
    }

    fn reset(&mut self) {
        self.restart(self.target);
    }
}
