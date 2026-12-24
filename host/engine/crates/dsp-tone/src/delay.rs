// SPDX-License-Identifier: MIT
//! Delays: whole samples, parts of a sample, and whole bits of a DSD stream.

use dsp_api::Process;
use crate::ir::Ir;
use std::f64::consts::PI;

/// Speed of sound at sea level and 21 degrees C, m/s.
// SOURCE: public | HQPlayer Desktop manual 6.3.0, section 7.2 (default of the `delay` plugin's v);
// it equals 331.45 * sqrt(294.15 / 273.15)
pub const SPEED_OF_SOUND: f64 = 343.956;

/// Delay by whole samples.
#[derive(Clone, Debug)]
pub struct Delay {
    ring: Vec<f64>,
    at: usize,
}

impl Delay {
    pub fn new(samples: usize) -> Delay {
        Delay { ring: vec![0.0; samples], at: 0 }
    }
}

impl Process for Delay {
    fn process(&mut self, block: &mut [f64]) {
        if self.ring.is_empty() {
            return;
        }
        for x in block {
            std::mem::swap(x, &mut self.ring[self.at]);
            self.at += 1;
            if self.at == self.ring.len() {
                self.at = 0;
            }
        }
    }
    fn reset(&mut self) {
        self.ring.fill(0.0);
        self.at = 0;
    }
    fn delay(&self) -> usize {
        self.ring.len()
    }
}

/// A delay in samples as whole samples and, if rounding would shift the sound by more than a microsecond and a half
/// (0.5 mm of air), a short filter for the rest.
// SOURCE: own | the limit makes every rate from 352.8 kHz up a pure copy; docs/dsp/tone-notes.md "Delays"
pub fn split(samples: f64, rate: u32) -> (usize, Option<Ir>) {
    let whole = samples.max(0.0).round();
    let rest = samples.max(0.0) - whole;
    if rest.abs() / rate as f64 <= 1.5e-6 {
        (whole as usize, None)
    } else {
        (whole as usize, Some(fraction(rest, rate)))
    }
}

/// Delay by part of a sample (may be negative): windowed sinc, flat to 0.003 dB up to 20 kHz at 44.1 kHz.
// SOURCE: common | band-limited interpolation with a Kaiser window, beta = 0.1102 (A - 8.7) for A = 120 dB
// SOURCE: own | the length, tests/impulse.rs `fractional_delay_is_flat_and_exact`
fn fraction(d: f64, rate: u32) -> Ir {
    const HALF: usize = 48;
    let beta = 0.1102 * (120.0 - 8.7);
    let taps: Vec<f64> = (0..=2 * HALF)
        .map(|i| {
            let x = i as f64 - HALF as f64 - d;
            let r = x / (HALF as f64 + 1.0);
            let sinc = if x.abs() < 1e-12 { 1.0 } else { (PI * x).sin() / (PI * x) };
            sinc * bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / bessel_i0(beta)
        })
        .collect();
    let sum: f64 = taps.iter().sum();
    Ir { rate, taps: taps.into_iter().map(|t| t / sum).collect(), lead: HALF }
}

// SOURCE: common | power series of the modified Bessel function I0
fn bessel_i0(x: f64) -> f64 {
    let (mut term, mut sum) = (1.0, 1.0);
    for k in 1..200 {
        term *= (0.5 * x / k as f64).powi(2);
        sum += term;
        if term < 1e-17 * sum {
            break;
        }
    }
    sum
}

/// Bit-exact delay of a packed DSD channel by any number of bits: speaker distances without touching the stream.
#[derive(Clone, Debug)]
pub struct DsdDelay {
    ring: Vec<u8>,
    at: usize,
    shift: u32,
    last: u8,
}

/// The pattern played before the music arrives: equal numbers of ones and zeros, no tone in the audio band.
// SOURCE: common | the usual DSD idle pattern 0x69
pub const DSD_SILENCE: u8 = 0x69;

impl DsdDelay {
    pub fn new(bits: usize) -> DsdDelay {
        DsdDelay { ring: vec![DSD_SILENCE; bits / 8], at: 0, shift: (bits % 8) as u32, last: DSD_SILENCE }
    }
    pub fn process(&mut self, block: &mut [u8]) {
        for b in block {
            if !self.ring.is_empty() {
                std::mem::swap(b, &mut self.ring[self.at]);
                self.at = (self.at + 1) % self.ring.len();
            }
            let pair = u16::from_be_bytes([self.last, *b]);
            self.last = *b;
            *b = (pair >> self.shift) as u8;
        }
    }
    pub fn reset(&mut self) {
        self.ring.fill(DSD_SILENCE);
        self.at = 0;
        self.last = DSD_SILENCE;
    }
}
