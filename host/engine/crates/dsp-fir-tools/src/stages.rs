// SPDX-License-Identifier: MIT
//! Large and odd conversion ratios in two stages.
//!
//! The steep filter runs between the lower rate and a power-of-two multiple of it, at most 16x. A short second filter
//! does the rest. It only has to keep the band below the lower Nyquist frequency, and everything it must remove lies far
//! above, so at 16x about twenty taps per output sample are enough for 240 dB. From 44.1 to 768 kHz one table with 16,383
//! taps per source sample would need 42 million taps; two stages need 262 thousand and 3 thousand.

use crate::exact::{bessel_i0, ratio, sinc, sum};
use dsp_api::{Fir, FirDesign, Phase, Resampler, registry::Convolver};

/// The steep stage raises the rate (or takes it down from) at most this much.
// SOURCE: public | two stages with an intermediate rate of at least 16x: Signalyst, HQPlayer Desktop User Manual 6.3.0 (2026), p. 37
const STEEP_STAGE_MAX: u32 = 16;

/// Length of the second filter, as taps * (transition band / table rate), and the beta of its Kaiser window, for 240 dB.
/// Kaiser's own formulas ask for 16.16 and 25.49 and reach only 223 dB.
// SOURCE: own | measured by design/second_stage.py
const LENGTH: f64 = 16.75;
const BETA: f64 = 26.3;

/// A second filter longer than this (32 MB) means two rates only a few hundred Hz apart; it is refused.
// SOURCE: own | 44.1 to 48 kHz needs 30 thousand taps
const MAX_TAPS: f64 = 4e6;

/// The one or two filters, in the order they run, that make `source_hz` into `output_hz`. `steep` must offer every
/// power-of-two ratio up to 16, up for a higher output rate and down for a lower one. None if it does not, or if the two
/// rates lie too close together to be told apart.
pub fn stages(steep: &dyn FirDesign, source_hz: u32, output_hz: u32) -> Option<Vec<Fir>> {
    let low = source_hz.min(output_hz);
    let middle = middle(source_hz, output_hz)?;
    if middle == source_hz.max(output_hz) {
        return Some(vec![steep.design(source_hz, output_hz)?]);
    }
    // SOURCE: common | the steep filter belongs at the lowest rate (Crochiere and Rabiner, Multirate Digital Signal Processing)
    if output_hz > source_hz {
        Some(vec![steep.design(source_hz, middle)?, bridge(middle, output_hz, low)?])
    } else {
        Some(vec![bridge(source_hz, middle, low)?, steep.design(middle, output_hz)?])
    }
}

/// Whether [`stages`] has an answer, without designing anything.
pub fn offers(source_hz: u32, output_hz: u32) -> bool {
    let (low, high) = (source_hz.min(output_hz), source_hz.max(output_hz));
    middle(source_hz, output_hz).is_some_and(|m| m == high || bridge_length(m, high, low).is_some())
}

/// The rate between the two stages; equal to the higher rate when one stage is enough.
fn middle(source_hz: u32, output_hz: u32) -> Option<u32> {
    let (low, high) = (source_hz.min(output_hz), source_hz.max(output_hz));
    if low == 0 {
        return None;
    }
    let mut factor = 1;
    while factor < STEEP_STAGE_MAX && u64::from(factor) * u64::from(low) < u64::from(high) {
        factor *= 2;
    }
    low.checked_mul(factor)
}

/// Taps of the second filter, before rounding. The same up and down. None if they would be too many.
fn bridge_length(source_hz: u32, output_hz: u32, low_hz: u32) -> Option<f64> {
    let table_rate = source_hz as f64 * ratio(source_hz, output_hz)?.0 as f64;
    // from low/2 to min(rates) - low/2
    let transition = source_hz.min(output_hz) as f64 - low_hz as f64;
    let length = LENGTH * table_rate / transition;
    (transition > 0.0 && length < MAX_TAPS).then_some(length)
}

/// A Kaiser-windowed sinc that keeps 0 to `low_hz`/2 and removes whatever would fold or be imaged onto that band.
pub fn bridge(source_hz: u32, output_hz: u32, low_hz: u32) -> Option<Fir> {
    let (up, down) = ratio(source_hz, output_hz)?;
    let steps = up.max(down) as u64;
    let centre = (bridge_length(source_hz, output_hz, low_hz)? / 2.0).ceil() as usize;
    let mut taps = vec![0.0; 2 * centre + 1];
    for n in 0..=centre {
        let u = n as f64 / centre as f64;
        // SOURCE: common | Kaiser window, I0(beta sqrt(1 - u^2)); the constant 1 / I0(beta) goes into the gain
        let tap = sinc(n as u64, steps) * bessel_i0(BETA * (1.0 - u * u).sqrt());
        taps[centre + n] = tap;
        taps[centre - n] = tap;
    }
    let gain = up as f64 / sum(taps.iter().copied());
    taps.iter_mut().for_each(|t| *t *= gain);
    Some(Fir { name: "bridge", up, down, taps, centre: centre as f64, phase: Phase::Linear })
}

/// Runs the stages with the engine's convolver, one resampler per channel.
pub fn resamplers(stages: &[Fir], convolver: &Convolver, channels: usize) -> Option<Vec<Box<dyn Resampler>>> {
    let (first, rest) = stages.split_first()?;
    then(convolver(first, channels)?, first, rest, convolver, channels)
}

/// Puts more stages behind resamplers, one per channel, that remember as much of the input as `first` does.
pub fn then(mut chain: Vec<Box<dyn Resampler>>, first: &Fir, rest: &[Fir], convolver: &Convolver, channels: usize) -> Option<Vec<Box<dyn Resampler>>> {
    let mut reach = first.taps.len().div_ceil(first.up as usize);
    for fir in rest {
        let next = convolver(fir, channels)?;
        let growth = fir.up as f64 / fir.down as f64;
        chain = chain.into_iter().zip(next).map(|(a, b)| Box::new(Cascade::new(a, b, growth, reach)) as Box<dyn Resampler>).collect();
        reach += fir.taps.len().div_ceil(fir.up as usize);
    }
    Some(chain)
}

/// Input samples handled at a time, which bounds the buffer between the stages.
const PIECE: usize = 4096;

/// One channel through two resamplers.
struct Cascade {
    first: Box<dyn Resampler>,
    second: Box<dyn Resampler>,
    growth: f64,
    between: Vec<f64>,
}

impl Cascade {
    /// `growth` = output rate / input rate of `second`; `reach` = input samples `first` remembers, the length of its tail.
    fn new(first: Box<dyn Resampler>, second: Box<dyn Resampler>, growth: f64, reach: usize) -> Cascade {
        let between = Vec::with_capacity(first.max_output(PIECE + reach));
        Cascade { first, second, growth, between }
    }
}

impl Resampler for Cascade {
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
        input_len / PIECE * piece(PIECE) + if input_len.is_multiple_of(PIECE) { 0 } else { piece(input_len % PIECE) }
    }
    fn delay(&self) -> f64 {
        self.first.delay() * self.growth + self.second.delay()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measure::gain;
    use std::sync::Arc;

    #[test]
    fn the_second_filter_is_240_db_down() {
        for (source, output, low) in [
            (705_600u32, 5_644_800u32, 44_100u32),
            (705_600, 768_000, 44_100),
            (88_200, 48_000, 44_100),
            (96_000, 176_400, 44_100),
            (2_822_400, 705_600, 44_100),
        ] {
            let fir = bridge(source, output, low).unwrap();
            let table_hz = source as f64 * fir.up as f64;
            let stop = (source.min(output) - low / 2) as f64;
            // crowded towards the edge, where the lobes are highest
            let worst = (0..=1500).map(|i| stop + (table_hz / 2.0 - stop) * (i as f64 / 1500.0).powi(4)).map(|f| gain(&fir, f, table_hz)).fold(0.0, f64::max);
            let ripple = (0..=100).map(|i| (gain(&fir, low as f64 / 200.0 * i as f64, table_hz) - 1.0).abs()).fold(0.0, f64::max);
            println!("{source} -> {output}: {} taps, {:.1} dB, ripple {ripple:.1e}", fir.taps.len(), 20.0 * worst.log10());
            assert!(worst < 1e-12 && ripple < 1.2e-11); // 240 dB; 1e-10 dB
        }
    }

    /// Sums the definition; the smallest thing that can stand for a convolver.
    struct Sum {
        fir: Arc<Fir>,
        input: Vec<f64>,
        given: usize,
    }
    impl Sum {
        fn until(&mut self, ticks: usize, output: &mut Vec<f64>) {
            let (up, down, taps) = (self.fir.up as usize, self.fir.down as usize, &self.fir.taps);
            while self.given * down < ticks {
                let t = self.given * down;
                let from = (t + 1).saturating_sub(taps.len()).div_ceil(up);
                output.push((from..=(t / up).min(self.input.len() - 1)).map(|i| self.input[i] * taps[t - i * up]).sum());
                self.given += 1;
            }
        }
    }
    impl Resampler for Sum {
        fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
            self.input.extend(input);
            self.until(self.input.len() * self.fir.up as usize, output);
        }
        fn flush(&mut self, output: &mut Vec<f64>) {
            if !self.input.is_empty() {
                self.until((self.input.len() - 1) * self.fir.up as usize + self.fir.taps.len(), output);
            }
            self.reset();
        }
        fn reset(&mut self) {
            self.input.clear();
            self.given = 0;
        }
        fn max_output(&self, n: usize) -> usize {
            (n * self.fir.up as usize).div_ceil(self.fir.down as usize) + 1
        }
        fn delay(&self) -> f64 {
            self.fir.centre / self.fir.down as f64
        }
    }

    #[test]
    fn a_cascade_keeps_level_time_and_room_whatever_the_blocks() {
        let convolver: Convolver = Arc::new(|fir: &Fir, channels| {
            let fir = Arc::new(fir.clone());
            Some((0..channels).map(|_| Box::new(Sum { fir: fir.clone(), input: vec![], given: 0 }) as Box<dyn Resampler>).collect())
        });
        let pair = [bridge(96_000, 176_400, 44_100).unwrap(), bridge(176_400, 88_200, 40_000).unwrap()];
        let mut two = resamplers(&pair, &convolver, 2).unwrap();
        // a slow bump: what comes out must be the same bump, `delay` later
        let bump = |t: f64| (-(t / 200.0).powi(2)).exp();
        let input: Vec<f64> = (0..9000).map(|i| bump(i as f64 - 4500.0)).collect();
        let run = |r: &mut Box<dyn Resampler>, block: usize| {
            let mut y = Vec::new();
            for x in input.chunks(block) {
                let (before, room) = (y.len(), r.max_output(x.len()));
                r.process(x, &mut y);
                assert!(y.len() - before <= room);
            }
            r.flush(&mut y);
            y
        };
        let whole = run(&mut two[0], 9000);
        let step = 96_000.0 / 88_200.0;
        for (m, y) in whole.iter().enumerate() {
            let t = (m as f64 - two[0].delay()) * step;
            if (0.0..9000.0).contains(&t) {
                assert!((y - bump(t - 4500.0)).abs() < 1e-11, "{m}: {y}");
            }
        }
        assert_eq!(run(&mut two[1], 77), whole);
        assert_eq!(run(&mut two[0], 5000), whole); // and after a flush it starts afresh
    }
}
