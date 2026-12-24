// SPDX-License-Identifier: MIT
//! From one-bit samples at any DSD rate to what a modulator takes at any other.

use crate::filters::{DSD64, NoiseFilter, edge};
use dsp_api::{Fir, Phase};
use dsp_convolver::{Options, Plan};
use dsp_from_dsd::design::convolve;
use std::sync::Arc;

/// How much of the range above hearing a change of rate keeps, on top of the noise filter. Without a change of rate it has no effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Width { Narrow, Medium, Wide }

impl Width {
    pub const ALL: [(&'static str, Width); 3] = [("narrow", Width::Narrow), ("medium", Width::Medium), ("wide", Width::Wide)];

    /// Flat up to here and gone an octave above, Hz, for DSD64 as the lower of the two rates.
    // SOURCE: own | octaves around the 50 and 100 kHz of the SACD standard: docs/dsp/dsd-to-dsd-notes.md "Changing the rate"
    pub fn pass_hz(self) -> f64 {
        match self { Width::Narrow => 25_000.0, Width::Medium => 50_000.0, Width::Wide => 100_000.0 }
    }
}

/// DSD64 to DSD2048 of both rate families.
// SOURCE: common | the DSD rates
pub fn is_dsd_rate(hz: u32) -> bool {
    (0..6).any(|k| hz == 2_822_400 << k || hz == 3_072_000 << k)
}

/// Tables for one conversion; `plan.channel()` makes a channel. In goes +1 or -1 for every bit. Out comes the signal at the output rate, with 50 % modulation, the
/// 0 dB of an SACD, as 1.0: what our modulators call 0 dBFS. The filter's delay is taken off. `None` unless both are DSD rates.
pub fn plan(filter: &NoiseFilter, width: Width, source_hz: u32, output_hz: u32, max_block: Option<usize>) -> Option<Arc<Plan>> {
    if !is_dsd_rate(source_hz) || !is_dsd_rate(output_hz) {
        return None;
    }
    let common = gcd(source_hz, output_hz);
    let (up, down) = (output_hz / common, source_hz / common);
    let (mut taps, mut centre) = filter.taps();
    if up != down {
        let pass = width.pass_hz() / DSD64 * source_hz.min(output_hz) as f64 / source_hz as f64;
        // SOURCE: own | 180 dB: docs/dsp/dsd-to-dsd-notes.md "Changing the rate"
        let window = edge(pass, 2.0 * pass, 180.0);
        centre += (window.len() - 1) as f64 / 2.0;
        taps = convolve(&taps, &window);
    }
    // half of what a bit stream can hold becomes 1.0
    taps.iter_mut().for_each(|t| *t *= 2.0);
    let first = Fir { name: "noise filter", up: 1, down: if up == 1 { down } else { 1 }, taps, centre, phase: Phase::Linear };
    let options = Options { max_block, ..Options::default() };
    if up == 1 {
        return Plan::new(&[&first], &options).ok();
    }
    Plan::new(&[&first, &between(up, down)], &options).ok()
}

/// Reads values between samples: a polynomial through the 16 nearest. Exact enough, and cheap, because the first filter has left nothing above a fourteenth of the rate.
// SOURCE: common | Lagrange interpolation
// SOURCE: own | 16 points: docs/dsp/dsd-to-dsd-notes.md "Changing the rate"
fn between(up: u32, down: u32) -> Fir {
    const POINTS: i32 = 16;
    let half = POINTS / 2;
    let taps = (0..=POINTS * up as i32)
        .map(|j| {
            // the output lies `x` behind sample 0 and the tap belongs to sample `k`
            let floor = j.div_euclid(up as i32) - half;
            let (k, x) = (-floor, j.rem_euclid(up as i32) as f64 / up as f64);
            if k <= -half { 0.0 } else { (1 - half..=half).filter(|i| *i != k).map(|i| (x - i as f64) / (k - i) as f64).product() }
        })
        .collect();
    Fir { name: "between samples", up, down, taps, centre: (half as u32 * up) as f64, phase: Phase::Linear }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}
