// SPDX-License-Identifier: MIT
//! Evidence-gated source repair. See docs/dsp/adaptive-declip.md for the assumptions,
//! including why a file alone cannot tell deliberate distortion from clipping.
// SOURCE: own | docs/dsp/adaptive-declip.md, design/adaptive_check.py

mod detect;
mod estimate;

use crate::dsp::family;
use detect::Model;
use dsp_api::Process;
use estimate::Estimator;

const N: usize = 2048;
const HOP: usize = N / 2;
const PASSAGE: usize = 16 * HOP;

/// One PCM channel. Full scale is 1. Invalid samples (including overs) become silence.
/// Use first in the source chain. A separate fixed trim is available for full-scale masters.
pub struct AdaptiveDeclip {
    /// The passage that comes in, the one that goes out, and the samples of each so far.
    input: Vec<f64>,
    output: Vec<f64>,
    fill: usize,
    frame: Vec<f64>,
    gain: f64,
    history: Vec<f64>,
    base: Vec<f64>,
    estimator: Estimator,
    model: Model,
    last: f32,
    stride: usize,
    overlap: Vec<f64>,
    rebuilt: u64,
}

impl AdaptiveDeclip {
    /// With no trim. Exact bypass on reliable samples. Requires room in the source.
    pub fn new(rate: u32) -> Self {
        let scan_step = family(rate).1.min(16) as usize;
        let size = PASSAGE * scan_step;
        let stride = prediction_stride(scan_step);
        Self {
            input: vec![0.0; size],
            output: vec![0.0; size],
            fill: 0,
            frame: vec![0.0; N],
            gain: 1.0,
            history: vec![0.0; 3 * size],
            base: vec![0.0; 3 * PASSAGE],
            estimator: Estimator::new(stride),
            model: Model::None,
            last: 0.0,
            stride,
            overlap: vec![0.0; HOP * stride],
            rebuilt: 0,
        }
    }

    /// Reserve 6.0206 dB before repair, including on bypass and on the other channel.
    pub fn with_headroom(rate: u32) -> Self {
        Self { gain: 0.5, ..Self::new(rate) }
    }

    /// Samples changed by reconstruction (excludes trim and sanitising).
    pub fn rebuilt(&self) -> u64 {
        self.rebuilt
    }

    /// A passage has come in whole: what was done to the one before it, which goes out next?
    fn inspect(&mut self) {
        let Self { input, gain, history, base, model, last, stride, .. } = self;
        let size = input.len();
        let scan_step = size / PASSAGE;
        history.copy_within(size.., 0);
        for (v, &x) in history[2 * size..].iter_mut().zip(input.iter()) {
            *v = if x.abs() <= 1.0 { x * *gain } else { 0.0 };
        }
        base.copy_within(PASSAGE.., 0);
        for (v, x) in base[2 * PASSAGE..].iter_mut().zip(history[2 * size..].iter().step_by(scan_step)) {
            *v = *x;
        }
        *model = detect::find(history, base, scan_step);
        // Change hop only when the preceding frame left zero overlap.
        if *last == 0.0 {
            *stride = if short_gaps(*model, history, scan_step) {
                scan_step / 4
            } else {
                prediction_stride(scan_step)
            };
        }
    }

    /// Makes the half frame of output from `start` on, just before it goes out: so the work of a passage is spread over the next one.
    /// One estimate per half-overlapping frame. Its second half is carried across the passage boundary, so even a change of evidence is crossfaded.
    fn repair(&mut self, start: usize) {
        let Self { output, frame, history, estimator, model, last, stride, overlap, rebuilt, .. } = self;
        let (step, model) = (*stride, *model);
        let h = HOP * step;
        let at = output.len() + start;
        let x = &history[at..at + 2 * h];
        let strength = if matches!(model, Model::Hard { .. } | Model::Ring { .. } | Model::Partial { .. }) {
            for (v, sample) in frame.iter_mut().zip(x.iter().step_by(step)) { *v = *sample; }
            estimator.estimate(frame, model)
        } else {
            model.confidence()
        };
        for i in 0..h {
            let (left, right) = if strength > 0.0 {
                estimator.corrections(x, i, step, model)
            } else {
                (0.0, 0.0)
            };
            let lift = left + std::mem::replace(&mut overlap[i], right);
            let kept = x[i];
            let mut y = kept;
            if lift > 0.0 && lift.is_finite() {
                let top = (kept.abs() * 2.0).min(1.0);
                y = (kept.abs() + lift).min(top).copysign(kept);
                *rebuilt += (y != kept) as u64;
            }
            output[start + i] = y;
        }
        *last = strength;
    }
}

// Keep the evidence window the same duration at all rates.
fn prediction_stride(scan_step: usize) -> usize {
    if scan_step % 2 == 0 { scan_step / 2 } else { scan_step }
}

// A short burst can lose half of its reliable neighbours at twice the
// base rate. Use four times when available, keeping longer frames for
// sustained signals and limiting work on crowded passages.
fn short_gaps(model: Model, x: &[f64], scan_step: usize) -> bool {
    if scan_step % 4 != 0 { return false; }
    let Model::Hard { min, .. } = model else { return false };
    let mut run = 0;
    let mut count = 0;
    for &v in x {
        if v.abs() >= min {
            run += 1;
            count += 1;
            if run > 32 * scan_step || count > x.len() / 16 { return false; }
        } else {
            run = 0;
        }
    }
    count > 0
}

impl Process for AdaptiveDeclip {
    fn process(&mut self, mut block: &mut [f64]) {
        while !block.is_empty() {
            let h = HOP * self.stride;
            if self.fill % h == 0 {
                self.repair(self.fill);
            }
            let n = block.len().min(h - self.fill % h);
            let (now, rest) = block.split_at_mut(n);
            self.input[self.fill..self.fill + n].copy_from_slice(now);
            now.copy_from_slice(&self.output[self.fill..self.fill + n]);
            self.fill += n;
            if self.fill == self.input.len() {
                self.inspect();
                self.fill = 0;
            }
            block = rest;
        }
    }

    fn reset(&mut self) {
        self.history.fill(0.0);
        self.base.fill(0.0);
        self.overlap.fill(0.0);
        self.model = Model::None;
        self.fill = 0;
        self.last = 0.0;
        self.stride = prediction_stride(self.input.len() / PASSAGE);
        self.rebuilt = 0;
    }

    fn delay(&self) -> usize {
        2 * self.input.len()
    }
}

/// Half the level and nothing else: what [`AdaptiveDeclip::with_headroom`] does to music it has nothing to look for in.
pub struct Half;

impl Process for Half {
    fn process(&mut self, block: &mut [f64]) {
        block.iter_mut().for_each(|x| *x *= 0.5);
    }
    fn reset(&mut self) {}
}
