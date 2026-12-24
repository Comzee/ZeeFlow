// SPDX-License-Identifier: MIT
//! Recursive (IIR) filters: a steep feedback stage that doubles or halves the rate at its low end, and for the rest of the way
//! either short FIRs or the same stage again.

use crate::prototype::{Prototype, elliptic, inverse_chebyshev};
use dsp_api::{Resampler, registry::Convolver};
use dsp_fir_tools::stages::{bridge, resamplers};
use std::f64::consts::PI;

/// Frequencies are shares of the lower rate's Nyquist frequency.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Elliptic: the steepest edge for its order, with a pass band ripple in dB.
    Rippled { pass: f64, stop: f64, ripple: f64 },
    /// Inverse Chebyshev: no pass band ripple; -3 dB at `half_power`.
    Smooth { half_power: f64, stop: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recursive {
    pub name: &'static str,
    pub shape: Shape,
    /// Stop band depth in dB; the order is the lowest even one that reaches it.
    pub depth: f64,
    /// The feedback stage does every doubling up to 16x, not only the first: nothing at all comes before a sound.
    pub throughout: bool,
}

pub const RECURSIVE: [Recursive; 4] = [
    // Order 18. SOURCE: own | docs/dsp/cascade-notes.md "Recursive filters": the edges and ringing follow the Sautium HQPlayer atlas v1 (2026), https://sautium.net/hqplayer/atlas/ , CC BY 4.0; ripple and depth go beyond it
    Recursive { name: "recursive-steep", shape: Shape::Rippled { pass: 0.9029, stop: 0.9966, ripple: 0.00005 }, depth: 130.0, throughout: false },
    // Order 30. SOURCE: own | the same place; design/fit_public_curves.py
    Recursive { name: "recursive-smooth", shape: Shape::Smooth { half_power: 0.9283, stop: 1.0 }, depth: 120.0, throughout: false },
    // Order 16. SOURCE: own | docs/dsp/cascade-notes.md "Feedback at every doubling": fitted to every published figure of the same atlas
    Recursive { name: "recursive-steep-throughout", shape: Shape::Rippled { pass: 20000.0 / 22050.0, stop: 0.99384, ripple: 0.001 }, depth: 120.0, throughout: true },
    Recursive { name: "recursive-smooth-throughout", shape: Shape::Smooth { half_power: 0.92843476, stop: 1.0 }, depth: 120.0, throughout: true },
];

impl Recursive {
    /// The analogue prototype for a change of rate by 2, in the frequency scale of the bilinear transform.
    pub fn prototype(&self) -> Prototype {
        // SOURCE: common | bilinear transform with prewarping
        let warp = |share: f64| (PI * share / 4.0).tan();
        let of_order = |order| match self.shape {
            Shape::Rippled { pass, stop, ripple } => elliptic(order, warp(pass), warp(stop), ripple),
            Shape::Smooth { half_power, stop } => inverse_chebyshev(order, warp(half_power), warp(stop)),
        };
        (2..).step_by(2).map(of_order).find(|p| p.attenuation >= self.depth).expect("the depth grows with the order")
    }

    /// One resampler per channel, for any two rates that differ. None if they lie a few hundred Hz apart.
    pub fn resamplers(&self, source_hz: u32, output_hz: u32, convolver: &Convolver, channels: usize) -> Option<Vec<Box<dyn Resampler>>> {
        let (low, high) = (source_hz.min(output_hz), source_hz.max(output_hz));
        if low == 0 || low == high {
            return None;
        }
        let rising = output_hz > source_hz;
        let feedback = Feedback::new(&self.prototype(), rising);
        let mut doublings = 1;
        while self.throughout && doublings < MOST_DOUBLINGS && u64::from(low) << doublings < u64::from(high) {
            doublings += 1;
        }
        let middle = low.checked_mul(1 << doublings)?;
        // The feedback stage has removed everything from the lower Nyquist frequency on, so what follows can be short and
        // linear: all it meets lies in its flat pass band. SOURCE: own | docs/dsp/cascade-notes.md "One feedback stage"
        // Far away it goes by way of 16x: one table from 2x to the highest DSD rates would have millions of taps.
        let far = low.checked_mul(16).filter(|&far| middle < far && far < high);
        let route = match (middle == high, far) {
            (true, _) => vec![],
            (false, None) => vec![middle, high],
            (false, Some(far)) => vec![middle, far, high],
        };
        let mut rest = Vec::new();
        for step in route.windows(2) {
            rest.push(if rising { bridge(step[0], step[1], low)? } else { bridge(step[1], step[0], low)? });
        }
        if !rising {
            rest.reverse();
        }
        // Every part with its output rate / input rate and the input samples it remembers, in the order they run.
        let again = |n| (0..n).map(|_| Part { run: Box::new(feedback.clone()), growth: if rising { 2.0 } else { 0.5 }, tail: feedback.tail });
        let start = |fir: Option<Box<dyn Resampler>>| {
            let short = fir.map(|run| Part {
                run,
                growth: if rising { output_hz as f64 / middle as f64 } else { middle as f64 / source_hz as f64 },
                tail: rest.iter().map(|fir| fir.taps.len().div_ceil(fir.up as usize)).sum(),
            });
            let parts: Vec<Part> = if rising { again(doublings).chain(short).collect() } else { short.into_iter().chain(again(doublings)).collect() };
            parts.into_iter().reduce(Part::then).expect("there is always a feedback stage").run
        };
        if rest.is_empty() {
            return Some((0..channels).map(|_| start(None)).collect());
        }
        Some(resamplers(&rest, convolver, channels)?.into_iter().map(|fir| start(Some(fir))).collect())
    }
}

/// Doublings by feedback, at the most; one short filter does the rest.
// SOURCE: own | as in dsp_fir_tools::stages
const MOST_DOUBLINGS: u32 = 4;

/// A resampler, its output rate / input rate, and how many input samples it goes on for at the end.
struct Part {
    run: Box<dyn Resampler>,
    growth: f64,
    tail: usize,
}

impl Part {
    fn then(self, next: Part) -> Part {
        let between = Vec::with_capacity(self.run.max_output(PIECE).max(self.run.max_output(self.tail)));
        let tail = self.tail + (next.tail as f64 / self.growth).ceil() as usize;
        Part { run: Box::new(Pair { first: self.run, second: next.run, growth: next.growth, between }), growth: self.growth * next.growth, tail }
    }
}

/// Input samples handled at a time, which bounds the buffer between the two parts.
const PIECE: usize = 1024;

/// One channel through the feedback stage and the FIR, or the other way round.
struct Pair {
    first: Box<dyn Resampler>,
    second: Box<dyn Resampler>,
    /// Output rate / input rate of `second`.
    growth: f64,
    between: Vec<f64>,
}

impl Resampler for Pair {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        for piece in input.chunks(PIECE) {
            self.between.clear();
            self.first.process(piece, &mut self.between);
            self.second.process(&self.between, output);
        }
    }
    fn flush(&mut self, output: &mut Vec<f64>) {
        self.between.clear();
        self.first.flush(&mut self.between);
        self.second.process(&self.between, output);
        self.second.flush(output);
    }
    fn reset(&mut self) {
        self.first.reset();
        self.second.reset();
    }
    fn max_output(&self, input_len: usize) -> usize {
        let piece = |n: usize| self.second.max_output(self.first.max_output(n));
        // SOURCE: own | avoid descending twice into every exact block of a repeated cascade
        let whole = if input_len < PIECE { 0 } else { input_len / PIECE * piece(PIECE) };
        if input_len.is_multiple_of(PIECE) { whole } else { whole + piece(input_len % PIECE) }
    }
    fn delay(&self) -> f64 {
        self.first.delay() * self.growth + self.second.delay()
    }
}

/// Two poles and two zeros: y = gain * (1 + b1/z + 1/z^2) / (1 + a1/z + a2/z^2) * x.
#[derive(Clone, Copy, Debug)]
struct Section {
    gain: f64,
    b1: f64,
    a1: f64,
    a2: f64,
    memory: [f64; 2],
}

/// -600 dB. A state below it is set to zero, so that it never becomes denormal, which is slow.
// SOURCE: own | 420 dB below the last bit of a 32-bit word
const TINY: f64 = 1e-30;
/// Ignore samples outside the audio range, as the convolver does.
// SOURCE: own | docs/dsp/cascade-notes.md "Broken samples", same thresholds as dsp-convolver
const AUDIO: std::ops::RangeInclusive<f64> = 1e-100..=1e12;

impl Section {
    /// Bilinear transform s = (1 - 1/z) / (1 + 1/z) of a pole pair and a zero pair, with a gain of 1 at DC.
    // SOURCE: common | bilinear transform of a second-order section
    fn new(pole: (f64, f64), zero: f64) -> Section {
        let (re, size) = (pole.0, pole.0 * pole.0 + pole.1 * pole.1);
        let (below, w) = (1.0 - 2.0 * re + size, zero * zero);
        Section {
            gain: size / below * (1.0 + w) / w,
            b1: -2.0 * (1.0 - w) / (1.0 + w),
            a1: -2.0 * (1.0 - size) / below,
            a2: (1.0 + 2.0 * re + size) / below,
            memory: [0.0; 2],
        }
    }

    // SOURCE: common | transposed direct form II
    #[inline]
    fn pass(&mut self, x: f64) -> f64 {
        let u = x * self.gain;
        let y = u + self.memory[0];
        let next = [u * self.b1 - y * self.a1 + self.memory[1], u - y * self.a2];
        // Both at once: zeroing them one by one can feed an oscillation of its own.
        // SOURCE: own | found by the test for bad input
        self.memory = if next[0].abs() + next[1].abs() > TINY { next } else { [0.0; 2] };
        y
    }
}

/// The feedback stage, a chain of sections at the higher rate. It doubles the rate (a zero between any two input samples) or
/// halves it (every other output sample is dropped).
#[derive(Clone, Debug)]
pub struct Feedback {
    rising: bool,
    /// Sharpest resonance first, each with its nearest zeros: least rounding noise.
    // SOURCE: own | docs/dsp/cascade-notes.md "Order of the sections"
    sections: Vec<Section>,
    /// Going down: the next sample is dropped.
    skip: bool,
    started: bool,
    /// Input samples until the response has died away.
    tail: usize,
    delay: f64,
}

impl Feedback {
    pub fn new(prototype: &Prototype, rising: bool) -> Feedback {
        let Prototype { zeros, poles, .. } = prototype;
        let mut sections: Vec<_> = poles.iter().zip(zeros).map(|(p, z)| Section::new((p.re, p.im), z.im)).collect();
        // SOURCE: common | group delay at DC of poles under the bilinear transform; zeros on the unit circle cancel the rest
        let high_rate_delay = -poles.iter().map(|p| p.inv().re).sum::<f64>();
        // The filter listens to its own impulse response until that has been below -240 dBFS for 400 samples, 200 times the
        // spacing of its zero crossings. SOURCE: own | 50 dB below the last bit of a 32-bit word
        let (mut last, mut n) = (0usize, 0);
        while n <= last + 400 {
            let y = sections.iter_mut().fold(if n == 0 { 2.0 } else { 0.0 }, |x, s| s.pass(x));
            if y.abs() > 1e-12 {
                last = n;
            }
            n += 1;
        }
        sections.iter_mut().for_each(|s| s.memory = [0.0; 2]);
        let (tail, delay) = if rising { (last.div_ceil(2), high_rate_delay) } else { (last, high_rate_delay / 2.0) };
        Feedback { rising, sections, skip: false, started: false, tail, delay }
    }

    /// Distance of every pole pair from the origin, in the order of the sections. Stable means below 1.
    pub fn radii(&self) -> Vec<f64> {
        self.sections.iter().map(|s| s.a2.sqrt()).collect()
    }

    fn step(&mut self, x: f64) -> f64 {
        self.sections.iter_mut().fold(x, |x, s| s.pass(x))
    }

    fn take(&mut self, x: f64, output: &mut Vec<f64>) {
        if self.rising {
            let first = self.step(2.0 * x);
            let second = self.step(0.0);
            output.extend([first, second]);
        } else {
            let y = self.step(x);
            if !self.skip {
                output.push(y);
            }
            self.skip = !self.skip;
        }
    }
}

impl Resampler for Feedback {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        self.started |= !input.is_empty();
        // SOURCE: own | docs/dsp/cascade-notes.md "Broken samples"
        input.iter().for_each(|&x| self.take(if AUDIO.contains(&x.abs()) { x } else { 0.0 }, output));
    }
    fn flush(&mut self, output: &mut Vec<f64>) {
        // SOURCE: own | an empty stream has no tail, including after a second flush
        if self.started {
            (0..self.tail).for_each(|_| self.take(0.0, output));
        }
        self.reset();
    }
    fn reset(&mut self) {
        self.sections.iter_mut().for_each(|s| s.memory = [0.0; 2]);
        self.skip = false;
        self.started = false;
    }
    fn max_output(&self, input_len: usize) -> usize {
        if self.rising { 2 * input_len } else { input_len.div_ceil(2) }
    }
    fn delay(&self) -> f64 {
        self.delay
    }
}
