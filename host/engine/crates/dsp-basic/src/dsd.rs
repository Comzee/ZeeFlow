// SPDX-License-Identifier: MIT
//! From PCM to DSD, the short way: a last upsampling step and a second-order modulator, both from the textbooks.
//!
//! DSD has one bit per sample, +1 or -1, millions of times a second. A *modulator* chooses the bits so that their average
//! follows the music; the error it makes is pushed far above hearing. This one feeds the last two errors back so that the noise is
//! multiplied by `(1 - z^-1)^2`: it doubles its slope with every octave upwards (J. C. Candy, "A Use of Double Integration in
//! Sigma Delta Modulation", IEEE Trans. Communications, 1985). At DSD64 that is not much; from DSD256 up it is quiet.

use crate::convolve;
use crate::kaiser::Kaiser;
use dsp_api::{FirDesign, Kept, Modulator, Resampler};

/// One channel of the modulator.
#[derive(Clone)]
pub struct SecondOrder {
    seed: u64,
    random: u64,
    errors: [f64; 2],
    overloads: u64,
}

/// A larger error than this is cut: the input was too loud for too long. Loud music within the limits stays well below.
const MOST_ERROR: f64 = 10.0;
/// Music at full scale becomes a modulation of 50 %, the level DSD is made for.
const FULL_SCALE: f64 = 0.5;
/// The random part of each decision, against tones in silence. 1.0 is a whole step up or down.
const DITHER: f64 = 0.5;

impl SecondOrder {
    pub fn new(channel: u64) -> SecondOrder {
        let seed = (channel + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        SecondOrder { seed, random: seed, errors: [0.0; 2], overloads: 0 }
    }
}

impl Modulator for SecondOrder {
    fn process(&mut self, input: &[f64], output: &mut [u8]) {
        let (mut random, [mut e1, mut e2]) = (self.random, self.errors);
        for (samples, byte) in input.chunks_exact(8).zip(output) {
            let mut bits = 0u8;
            for x in samples {
                // xorshift64 (G. Marsaglia, 2003)
                random ^= random << 13;
                random ^= random >> 7;
                random ^= random << 17;
                let wanted = x * FULL_SCALE - 2.0 * e1 + e2;
                let one = wanted + DITHER * (random as i64 as f64 / 9_223_372_036_854_775_808.0) >= 0.0;
                bits = bits << 1 | one as u8;
                let error = if one { 1.0 } else { -1.0 } - wanted;
                self.overloads += (error.abs() > MOST_ERROR) as u64;
                (e2, e1) = (e1, error.clamp(-MOST_ERROR, MOST_ERROR));
            }
            *byte = bits;
        }
        (self.random, self.errors) = (random, [e1, e2]);
    }

    fn reset(&mut self) {
        (self.random, self.errors) = (self.seed, [0.0; 2]);
    }

    fn overloads(&self) -> u64 {
        self.overloads
    }

    fn save(&self, place: &mut Kept) -> bool {
        place.put(self, |kept, now| *kept = now.clone())
    }
    fn restore(&mut self, kept: &Kept) -> bool {
        kept.get::<SecondOrder>().map(|kept| *self = kept.clone()).is_some()
    }
}

/// The step from the chosen filter's rate `from_hz` to the DSD rate, for music of `source_hz`. The filter before it left nothing
/// between the music and the copies around `from_hz`, so a short, wide one is enough.
pub fn step(source_hz: u32, from_hz: u32, dsd_hz: u32, channels: usize) -> Option<Vec<Box<dyn Resampler>>> {
    let pass = source_hz as f64 / 2.0 / from_hz as f64;
    if !(pass > 0.0 && pass <= 0.25) {
        return None;
    }
    let design = Kaiser { name: "dsd-step", pass, stop: 1.0 - pass, attenuation_db: 140.0 };
    convolve::resamplers(&design.design(from_hz, dsd_hz)?, channels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn bits(bytes: &[u8]) -> Vec<f64> {
        bytes.iter().flat_map(|b| (0..8).rev().map(move |i| if b >> i & 1 == 1 { 1.0 } else { -1.0 })).collect()
    }

    /// The part of `x` at `hz`: its size.
    fn at(x: &[f64], hz: f64, rate: f64) -> f64 {
        let n = x.len() as f64;
        // A Hann window keeps the strong noise far above out of the result.
        let w = |i: usize| 1.0 - (TAU * i as f64 / n).cos();
        let (re, im) = x.iter().enumerate().fold((0.0, 0.0), |(re, im), (i, x)| {
            let a = TAU * hz * i as f64 / rate;
            (re + x * w(i) * a.cos(), im + x * w(i) * a.sin())
        });
        2.0 * re.hypot(im) / n
    }

    #[test]
    fn a_tone_keeps_its_level_and_the_audible_noise_is_low() {
        let rate = 11_289_600.0;
        let n = 1 << 20;
        for level in [1.0, 0.01] {
            let input: Vec<f64> = (0..n).map(|i| level * (TAU * 1000.0 * i as f64 / rate).sin()).collect();
            let mut out = vec![0; n / 8];
            let mut m = SecondOrder::new(0);
            m.process(&input, &mut out);
            let x = bits(&out);
            assert!((at(&x, 1000.0, rate) / (level / 2.0) - 1.0).abs() < 0.001, "{level}");
            for hz in [300.0, 3000.0, 7000.0, 19_000.0] {
                assert!(at(&x, hz, rate) < 1e-5, "{level}: {} at {hz} Hz", at(&x, hz, rate));
            }
            assert_eq!(m.overloads(), 0);
        }
    }

    #[test]
    fn it_survives_too_much_and_begins_again() {
        let mut m = SecondOrder::new(1);
        let mut first = vec![0; 1000];
        m.process(&[0.0; 8000], &mut first);
        let mut out = vec![0; 1000];
        m.process(&[6.0; 8000], &mut out);
        assert!(m.overloads() > 0);
        m.reset();
        m.process(&[0.0; 8000], &mut out);
        assert_eq!(out, first);
        let mean: f64 = bits(&out).iter().sum::<f64>() / 8000.0;
        assert!(mean.abs() < 0.001, "silence has a level of {mean}");
    }

    #[test]
    fn the_step_reaches_every_dsd_rate_of_its_family() {
        for (source, from) in [(44_100, 705_600), (192_000, 768_000)] {
            for dsd in [64, 128, 256, 512, 1024].map(|n| n * if from == 705_600 { 44_100 } else { 48_000 }) {
                assert!(step(source, from, dsd, 2).is_some_and(|s| s.len() == 2), "{from} to {dsd}");
            }
        }
        assert!(step(44_100, 44_100, 2_822_400, 2).is_none(), "no room between the music and its copies");
        assert!(step(44_100, 705_600, 12_288_000, 2).is_none(), "the other family");
    }
}
