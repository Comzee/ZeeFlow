// SPDX-License-Identifier: MIT
//! The filter table. A recipe is data: to change a filter, change its row; to add one, add a row or make your own.
//!
//! Frequencies are in kHz **at DSD64** (2.8224 MHz) and scale with the DSD rate: 50 kHz here is 100 kHz at DSD128 and
//! 800 kHz at DSD1024.

use crate::bits::BYTE_STAGE_TAPS;
use crate::design::{self, Window};
use dsp_api::{Fir, Phase};

/// DSD64 bit rate in kHz.
pub const DSD64_KHZ: f64 = 2822.4;

/// The form of a filter's response.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Flat to `pass`, `atten` dB down from `stop` on.
    Sinc { pass: f64, stop: f64, atten: f64, window: Window },
    /// A Kaiser-windowed sinc with this many taps counted at the bit rate, `atten` dB down from `stop` on.
    LongSinc { bit_taps: usize, stop: f64, atten: f64 },
    /// Butterworth magnitude, 3 dB down at `corner`, falling 6 dB per octave and `order`.
    Butterworth { order: i32, corner: f64 },
    /// Recursive low-pass: fourth-order Bessel with its corner at `corner`, then `averages` two-point averages.
    Recursive { corner: f64, averages: usize },
    /// Symmetric anti-aliasing for monotone steps, with a matching positive byte stage.
    Smooth,
    /// Sliding average of `bits` bits with weights cos^`power`.
    Weights { power: i32, bits: f64 },
}

/// One row of the table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recipe { pub name: &'static str, pub shape: Shape, pub phase: Phase }

use Phase::{Linear, Minimum};
use Shape::{Butterworth, LongSinc, Recursive, Sinc, Weights};
use Window::{Gauss, Kaiser};

const fn row(name: &'static str, shape: Shape, phase: Phase) -> Recipe { Recipe { name, shape, phase } }
const fn sinc(pass: f64, stop: f64, atten: f64) -> Shape { Sinc { pass, stop, atten, window: Kaiser } }
const fn gauss(pass: f64, stop: f64, atten: f64) -> Shape { Sinc { pass, stop, atten, window: Gauss } }

/// Half the output rate at DSD64 (176.4 kHz / 2). Every conversion but the first two has its full attenuation here, so nothing
/// folds; the first keeps what folds onto 0-20 kHz 114 dB down, the second 137.
const HALF: f64 = 88.2;

/// Conversions: the low-pass that lets 15 of every 16 samples be dropped. "No conversion" is `None`, not a row.
pub const CONVERSIONS: [Recipe; 17] = [
    row("recursive", Recursive { corner: 60.0, averages: 7 }, Minimum),
    // SOURCE: own | docs/dsp/from-dsd-notes.md "Positive conversion"
    row("smooth", Shape::Smooth, Linear),
    row("steep", sinc(75.0, HALF, 120.0), Linear),
    // SOURCE: own | docs/dsp/from-dsd-notes.md "What folds": 110 dB let folded noise through at every rate, 150 does not, and the edge moves by 1.5 kHz
    row("compact", sinc(62.0, HALF, 150.0), Linear),
    row("sinc-64k", LongSinc { bit_taps: 1 << 16, stop: HALF, atten: 200.0 }, Linear),
    row("sinc-1m", LongSinc { bit_taps: 1 << 20, stop: HALF, atten: 200.0 }, Linear),
    row("clean-lin", sinc(80.0, HALF, 160.0), Linear),
    row("clean-min", sinc(80.0, HALF, 160.0), Minimum),
    row("gentle-lin", sinc(44.1, HALF, 150.0), Linear),
    row("gentle-min", sinc(44.1, HALF, 150.0), Minimum),
    // Narrower than the "gentle" pair: 14 dB less noise when no noise filter follows.
    row("soft-lin", sinc(14.5, 85.5, 200.0), Linear),
    row("soft-min", sinc(14.5, 85.5, 170.0), Minimum),
    row("soft-gauss", gauss(25.2, 84.8, 200.0), Linear),
    row("deep", sinc(86.0, HALF, 210.0), Linear),
    row("deep-short", sinc(84.0, HALF, 210.0), Linear),
    row("wide", sinc(86.4, HALF, 180.0), Linear),
    row("gauss-edge", gauss(83.0, HALF, 200.0), Linear),
];

/// Noise filters: what is left of the band above the music, for the ultrasonic noise of the DSD modulator.
pub const NOISE_FILTERS: [Recipe; 17] = [
    row("sacd-50k", Butterworth { order: 5, corner: 50.0 }, Linear),
    row("flat-floor", Butterworth { order: 5, corner: 30.0 }, Linear),
    // SOURCE: public | the aim, a slope close to that of the noise so that the floor becomes roughly flat: J. Laako, 10 March 2023, https://community.roonlabs.com/t/244327/115
    // SOURCE: own | order and corner: docs/dsp/from-dsd-notes.md "The slopes"
    row("even-floor", Butterworth { order: 6, corner: 29.0 }, Linear),
    row("steep-floor", Butterworth { order: 8, corner: 30.0 }, Linear),
    row("deep-floor", Butterworth { order: 9, corner: 24.7 }, Linear),
    row("average", Weights { power: 0, bits: 32.0 }, Linear),
    row("hann-average", Weights { power: 2, bits: 48.0 }, Linear),
    row("sacd-average", Weights { power: 4, bits: 52.5 }, Linear),
    row("slow-lin", sinc(20.0, 120.0, 100.0), Linear),
    row("slow-min", sinc(20.0, 120.0, 100.0), Minimum),
    row("matched", gauss(12.0, 52.0, 100.0), Linear),
    // For use without a conversion: nothing else then stops the noise between 88 kHz and 1.4 MHz.
    row("matched-deep", gauss(12.0, 52.0, 160.0), Linear),
    row("fast-lin", sinc(24.0, 44.0, 140.0), Linear),
    row("fast-min", sinc(24.0, 44.0, 140.0), Minimum),
    row("narrow-lin", sinc(24.3, 31.3, 200.0), Linear),
    row("narrow-min", sinc(24.3, 31.3, 180.0), Minimum),
    row("wall", sinc(24.5, 25.5, 180.0), Linear),
];

pub fn conversion(name: &str) -> Option<Recipe> { CONVERSIONS.into_iter().find(|r| r.name == name) }
pub fn noise_filter(name: &str) -> Option<Recipe> { NOISE_FILTERS.into_iter().find(|r| r.name == name) }

impl Recipe {
    /// Taps for a filter running at `1/step` of the bit rate (step 1 or 8). They sum to 1.
    pub fn taps(&self, step: u32) -> Vec<f64> {
        let rate = DSD64_KHZ / step as f64;
        let taps = match self.shape {
            Sinc { pass, stop, atten, window } => design::windowed_sinc(pass / rate, stop / rate, atten, window),
            LongSinc { bit_taps, stop, atten } => {
                design::kaiser_sinc_of_length((bit_taps - BYTE_STAGE_TAPS) / step as usize + 1, stop / rate, atten)
            }
            // Made at the bit rate and sampled, so that the slope is the same at both rates: a bilinear transform at 1/8 would bend it by 5 dB at 80 kHz.
            // SOURCE: common | impulse invariance (Oppenheim and Schafer, Discrete-Time Signal Processing); what it folds is 50 dB under the response: docs/dsp/from-dsd-notes.md "The slopes"
            Butterworth { order, corner } => design::every(step as usize, &design::from_magnitude(design::butterworth(order, corner / DSD64_KHZ))),
            Recursive { corner, averages } => design::bessel_with_averages(corner / rate, averages), // minimum phase by nature
            // SOURCE: own | docs/dsp/from-dsd-notes.md "Positive conversion". Three pairs of zeros around 176.4 kHz.
            Shape::Smooth => {
                let stride = 8 / step as usize;
                let mut taps = vec![1.0];
                for j in 0..3 {
                    let offset = 20.0 * (std::f64::consts::PI * (j as f64 + 0.5) / 6.0).cos();
                    let c = (std::f64::consts::TAU * offset * 8.0 / DSD64_KHZ).cos();
                    let mut section = vec![0.0; 2 * stride + 1];
                    section[0] = 0.5 / (1.0 + c);
                    section[stride] = c / (1.0 + c);
                    section[2 * stride] = section[0];
                    taps = design::convolve(&taps, &section);
                }
                symmetrise(&mut taps);
                taps
            }
            Weights { power, bits } => design::weighted_average(power, bits / step as f64),
        };
        match (self.phase, self.shape) {
            (Minimum, Sinc { atten, .. }) => design::minimum_phase(&taps, 10f64.powf(-(atten + 10.0) / 20.0)),
            _ => taps,
        }
    }
}

// SOURCE: common | orthogonal projection onto symmetric FIRs, removing last-bit differences in summation order
fn symmetrise(taps: &mut [f64]) {
    for i in 0..taps.len() / 2 {
        let j = taps.len() - 1 - i;
        let mean = (taps[i] + taps[j]) * 0.5;
        (taps[i], taps[j]) = (mean, mean);
    }
}

/// A conversion and a noise filter as one finite filter, so the signal passes a single filter whatever is chosen. With a
/// conversion it takes 1/8 of the bit rate to 1/16; without, it stays at the bit rate. Its taps sum to 1.
pub fn fir(conversion: Option<Recipe>, noise: Option<Recipe>) -> Fir {
    let step = if conversion.is_some() { 8 } else { 1 };
    let parts: Vec<Recipe> = conversion.into_iter().chain(noise).collect();
    let mut taps = parts.iter().map(|r| r.taps(step)).reduce(|a, b| design::convolve(&a, &b)).unwrap_or_else(|| vec![1.0]);
    let phase = match parts[..] {
        [a] => a.phase,
        [a, b] if a.phase != b.phase => Phase::Intermediate,
        [a, _] => a.phase,
        _ => Linear,
    };
    let name = parts.first().map_or("none", |r| r.name);
    // SOURCE: common | exact group delay of symmetric FIRs, including half-integer centres
    let centre = if phase == Linear {
        symmetrise(&mut taps);
        (taps.len() - 1) as f64 / 2.0
    } else {
        design::centre_of_gravity(&taps)
    };
    Fir { name, up: 1, down: if step == 8 { 2 } else { 1 }, centre, taps, phase }
}
