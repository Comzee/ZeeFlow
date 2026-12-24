// SPDX-License-Identifier: MIT
//! From 64-bit numbers to the DAC's whole numbers.
//!
//! Rounding makes an error of up to half a step. By itself that error follows the music, which is distortion, tiny but not
//! noise. *Dither* adds a little random noise first: the sum of two evenly spread random numbers ("triangular", TPDF) makes
//! the average error zero and its size independent of the music (Lipshitz, Wannamaker, Vanderkooy, 1992).
//!
//! The *shaped* variant also subtracts the last three errors, weighted, from the next sample. That does not make the noise
//! smaller; it moves it. The weights here are of our own simple making: the noise is multiplied by
//! `(1 - z^-1)(1 - 2 cos(w) z^-1 + z^-2)`, which is zero at 0 Hz and at 16 kHz, small up to 20 kHz and 8 times larger near
//! half the sample rate. That needs room above the audible range, so it is offered from 176.4 kHz up.

use std::f64::consts::PI;
use dsp_api::Quantiser;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dither {
    None,
    Tpdf,
    Shaped,
}

/// Where the shaped noise has its second zero.
const NOTCH_HZ: f64 = 16_000.0;
pub const SHAPED_FROM_HZ: u32 = 176_400;

/// One channel.
pub struct Reducer {
    dither: Dither,
    bits: u32,
    scale: f64,
    seed: u64,
    random: u64,
    /// The weight of the last error and of the one before it (with the other sign); the third has weight 1.
    weight: f64,
    errors: [f64; 3],
}

impl Reducer {
    /// `None` for a word length outside 16 to 32, and for the shaped one at a rate too low for it. Each `channel` gets noise
    /// of its own: the same noise in both would sit in the middle of the image.
    pub fn new(dither: Dither, rate_hz: u32, bits: u32, channel: u64) -> Option<Reducer> {
        if !(16..=32).contains(&bits) || dither == Dither::Shaped && rate_hz < SHAPED_FROM_HZ {
            return None;
        }
        let seed = (channel + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let weight = 1.0 + 2.0 * (2.0 * PI * NOTCH_HZ / rate_hz as f64).cos();
        Some(Reducer { dither, bits, scale: (1u64 << (bits - 1)) as f64, seed, random: seed, weight, errors: [0.0; 3] })
    }

    /// Triangular noise between -1 and 1 step (xorshift64*, S. Vigna, 2016: two halves of one number).
    fn noise(&mut self) -> f64 {
        self.random ^= self.random >> 12;
        self.random ^= self.random << 25;
        self.random ^= self.random >> 27;
        let r = self.random.wrapping_mul(0x2545_F491_4F6C_DD1D);
        ((r >> 32) as f64 - (r & 0xFFFF_FFFF) as f64) / 4_294_967_296.0
    }
}

impl Quantiser for Reducer {
    fn process(&mut self, input: &[f64], output: &mut [i32]) {
        let (low, high) = (-self.scale, self.scale - 1.0);
        let shift = 32 - self.bits;
        for (x, y) in input.iter().zip(output) {
            let mut wanted = x * self.scale;
            if self.dither == Dither::Shaped {
                let [a, b, c] = self.errors;
                wanted += self.weight * (b - a) - c;
            }
            let noise = if self.dither == Dither::None { 0.0 } else { self.noise() };
            let rounded = (wanted + noise).round_ties_even();
            let word = rounded.clamp(low, high);
            if self.dither == Dither::Shaped {
                // The error before clipping: a clipped peak must not be paid back by the samples after it.
                self.errors = [rounded - wanted, self.errors[0], self.errors[1]];
            }
            *y = (word as i32) << shift;
        }
    }
    fn reset(&mut self) {
        self.random = self.seed;
        self.errors = [0.0; 3];
    }
    fn bits(&self) -> u32 {
        self.bits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::RealFft;

    fn quantised(dither: Dither, rate: u32, bits: u32, x: &[f64]) -> Vec<i32> {
        let mut y = vec![0; x.len()];
        Reducer::new(dither, rate, bits, 0).unwrap().process(x, &mut y);
        y
    }

    #[test]
    fn whole_numbers_pass_unchanged_without_dither() {
        for bits in [16u32, 24, 32] {
            let words: Vec<i32> = [i32::MIN, i32::MAX, 0, 1 << 16, -(1 << 16), 0x1234_5678, -77].iter().map(|w| w >> (32 - bits) << (32 - bits)).collect();
            let x: Vec<f64> = words.iter().map(|w| *w as f64 / 2f64.powi(31)).collect();
            assert_eq!(quantised(Dither::None, 44_100, bits, &x), words);
        }
    }

    #[test]
    fn too_loud_is_clipped_not_wrapped() {
        for d in [Dither::None, Dither::Tpdf, Dither::Shaped] {
            let y = quantised(d, 705_600, 24, &[1.5, -1.5, 1.5, -1.5]);
            assert_eq!(y, [0x7FFF_FF00, i32::MIN, 0x7FFF_FF00, i32::MIN], "{d:?}");
        }
    }

    #[test]
    fn tpdf_error_is_noise_of_the_known_size() {
        // A level that lies between two steps: rounding alone would lose it.
        let lsb = 2f64.powi(-15);
        let x = vec![0.3 * lsb; 1 << 20];
        let y = quantised(Dither::Tpdf, 44_100, 16, &x);
        let errors: Vec<f64> = y.iter().map(|w| (*w >> 16) as f64 - 0.3).collect();
        let mean = errors.iter().sum::<f64>() / errors.len() as f64;
        let power = errors.iter().map(|e| e * e).sum::<f64>() / errors.len() as f64;
        assert!(mean.abs() < 0.003, "mean {mean}");
        assert!((power - 0.25).abs() < 0.003, "power {power} steps squared, theory says 1/4");
        assert!(quantised(Dither::None, 44_100, 16, &x).iter().all(|w| *w == 0));
    }

    /// The noise below 20 kHz, in dB against one step.
    fn audible_noise(dither: Dither, rate: u32) -> f64 {
        let n = 1 << 18;
        let x: Vec<f64> = (0..n).map(|i| 0.25 * (2.0 * PI * 1000.0 * i as f64 / rate as f64).sin()).collect();
        let y = quantised(dither, rate, 16, &x);
        let error: Vec<f64> = x.iter().zip(&y).map(|(x, y)| (*y >> 16) as f64 - x * 32768.0).collect();
        let f = RealFft::new(n);
        let (mut re, mut im) = (vec![0.0; f.bins()], vec![0.0; f.bins()]);
        f.forward(&error, &mut re, &mut im);
        let top = (20_000.0 * n as f64 / rate as f64) as usize;
        let power: f64 = (0..top).map(|k| 2.0 * (re[k] * re[k] + im[k] * im[k])).sum::<f64>() / (n as f64 * n as f64);
        10.0 * power.log10()
    }

    #[test]
    fn shaping_moves_the_noise_out_of_the_audible_range() {
        for (rate, at_least) in [(176_400, 20.0), (705_600, 44.0)] {
            let (plain, shaped) = (audible_noise(Dither::Tpdf, rate), audible_noise(Dither::Shaped, rate));
            assert!(plain - shaped > at_least, "{rate}: {plain:.1} dB plain, {shaped:.1} dB shaped");
        }
        assert!(Reducer::new(Dither::Shaped, 96_000, 24, 0).is_none());
        assert!(Reducer::new(Dither::Tpdf, 96_000, 8, 0).is_none());
    }
}
