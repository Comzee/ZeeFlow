// SPDX-License-Identifier: MIT
//! Very long exact interpolation, upward by any ratio.
//!
//! The long filter only doubles the rate. Every other output is then a source sample, which is copied; those in between are one
//! convolution at the source's own rate. Short filters do the rest of the way.

use crate::kernel::{sinc, window};
use dsp_api::{Fir, Phase, Resampler, registry::Convolver};
use dsp_fir_tools::exact::sum;
use dsp_fir_tools::stages::{bridge, resamplers};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    /// Taps for every source sample; the same time at every output rate.
    PerSourceSample(u64),
    /// Taps in all at the output rate; the time gets shorter as the output rate goes up.
    InAll(u64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SinhSinc {
    pub name: &'static str,
    pub length: Length,
    /// Window shape. The stop band is about e^-beta deep.
    pub beta: f64,
}

pub const SINH_SINCS: [SinhSinc; 4] = [
    // SOURCE: own | design/parameters.py: half of 16k still keeps the published edge; -148 dB, below 24 bits
    SinhSinc { name: "sinh-sinc-8k", length: Length::PerSourceSample(8192), beta: 17.0 },
    // SOURCE: public | "The 16k taps is input-relative", J. Laako, 2015-12-28, https://community.roonlabs.com/t/6210/34
    // SOURCE: own | beta: design/parameters.py: -195 dB, below 32 bits
    SinhSinc { name: "sinh-sinc-16k", length: Length::PerSourceSample(16_384), beta: 22.5 },
    // SOURCE: public | "one million taps", "16 million taps": Signalyst, HQPlayer Desktop User Manual 6.3.0 (2026), section 4.6
    SinhSinc { name: "sinh-sinc-1m", length: Length::InAll(1 << 20), beta: 22.5 },
    SinhSinc { name: "sinh-sinc-16m", length: Length::InAll(1 << 24), beta: 22.5 },
];

impl SinhSinc {
    /// Filter length in source samples, always even.
    pub fn span(&self, source_hz: u32, output_hz: u32) -> u64 {
        match self.length {
            Length::PerSourceSample(n) => n,
            Length::InAll(n) => (n * source_hz as u64).div_ceil(output_hz.max(1) as u64),
        }
        .next_multiple_of(2)
    }

    /// The filter that works out the value half-way after each source sample, at the source's own rate.
    pub fn half_way(&self, span: u64) -> Fir {
        let half = span / 2;
        // Tap k lies k + 1/2 samples from the centre, on both sides.
        let wing: Vec<f64> = (0..half)
            .map(|k| {
                let t = k as f64 + 0.5;
                sinc(t) * window(t / half as f64, self.beta)
            })
            .collect();
        // A constant input gives exactly that constant.
        let scale = 0.5 / sum(wing.iter().rev().copied());
        let taps = wing.iter().rev().chain(&wing).map(|h| h * scale).collect();
        Fir { name: self.name, up: 1, down: 1, taps, centre: half as f64, phase: Phase::Linear }
    }

    /// One resampler per channel. None unless the rate goes up.
    pub fn resamplers(&self, source_hz: u32, output_hz: u32, convolver: &Convolver, channels: usize) -> Option<Vec<Box<dyn Resampler>>> {
        if source_hz == 0 || output_hz <= source_hz {
            return None;
        }
        let doubled = source_hz.checked_mul(2)?;
        // Far away it goes by way of 16x, which keeps the tables small.
        let route = match source_hz.checked_mul(16) {
            _ if output_hz == doubled => vec![],
            Some(far) if far < output_hz => vec![doubled, far, output_hz],
            _ => vec![doubled, output_hz],
        };
        let rest = route.windows(2).map(|w| bridge(w[0], w[1], source_hz)).collect::<Option<Vec<Fir>>>()?;
        let after: Vec<Option<Box<dyn Resampler>>> = match rest.is_empty() {
            true => (0..channels).map(|_| None).collect(),
            false => resamplers(&rest, convolver, channels)?.into_iter().map(Some).collect(),
        };
        let span = self.span(source_hz, output_hz);
        let half_way = convolver(&self.half_way(span), channels)?;
        let channel = |(half_way, after): (Box<dyn Resampler>, Option<Box<dyn Resampler>>)| -> Box<dyn Resampler> {
            let room = half_way.max_output(PIECE);
            // A half-way value needs half the filter's length of music after it, and the convolver works in blocks.
            let most_waiting = span as usize / 2 + half_way.max_output(1);
            Box::new(Doubler {
                half_way,
                after,
                waiting: VecDeque::with_capacity(most_waiting + PIECE),
                piece: Vec::with_capacity(PIECE),
                between: Vec::with_capacity(room),
                both: Vec::with_capacity(2 * room),
            })
        };
        Some(half_way.into_iter().zip(after).map(channel).collect())
    }
}

/// Source samples worked on at a time.
const PIECE: usize = 1024;

/// NaN, infinity, absurd values, and numbers so small that the processor slows down on them, become silence.
fn clean(x: f64) -> f64 {
    if (1e-60..1e12).contains(&x.abs()) { x } else { 0.0 }
}

/// One channel: source samples and half-way values in turn, then the short filters.
struct Doubler {
    half_way: Box<dyn Resampler>,
    after: Option<Box<dyn Resampler>>,
    /// Source samples whose half-way value is not there yet.
    waiting: VecDeque<f64>,
    piece: Vec<f64>,
    between: Vec<f64>,
    both: Vec<f64>,
}

impl Doubler {
    fn hand_on(&mut self, output: &mut Vec<f64>) {
        self.both.clear();
        for (x, y) in self.waiting.drain(..self.between.len()).zip(&self.between) {
            self.both.extend([x, *y]);
        }
        match &mut self.after {
            Some(after) => after.process(&self.both, output),
            None => output.extend_from_slice(&self.both),
        }
    }
}

impl Resampler for Doubler {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        for piece in input.chunks(PIECE) {
            self.piece.clear();
            self.piece.extend(piece.iter().map(|&x| clean(x)));
            self.waiting.extend(&self.piece);
            self.between.clear();
            self.half_way.process(&self.piece, &mut self.between);
            self.hand_on(output);
        }
    }
    fn flush(&mut self, output: &mut Vec<f64>) {
        self.between.clear();
        self.half_way.flush(&mut self.between);
        self.hand_on(output);
        if let Some(after) = &mut self.after {
            after.flush(output);
        }
        self.waiting.clear();
    }
    fn reset(&mut self) {
        self.half_way.reset();
        self.waiting.clear();
        if let Some(after) = &mut self.after {
            after.reset();
        }
    }
    fn max_output(&self, input_len: usize) -> usize {
        let both = 2 * self.half_way.max_output(input_len);
        self.after.as_ref().map_or(both, |after| after.max_output(both))
    }
    fn delay(&self) -> f64 {
        self.after.as_ref().map_or(0.0, |after| after.delay())
    }
}
