// SPDX-License-Identifier: MIT
//! Finds the compensation of a loop by listening to the loop itself.
//!
//! The loop runs on a known signal; the average of its filter output, as a function of the input, is what the quantiser's curve costs.
//! SOURCE: own | docs/dsp/dsd-compensated.md "The compensation": the compensation equals that average; least squares over a smooth basis takes the average and leaves the noise out

use crate::design::solve;
use crate::search::{Tuning, delay, modulator};
use std::f64::consts::TAU;

/// Test signal: three tones that together reach 1 and never repeat. (amplitude, cycles per sample)
/// SOURCE: own | docs/dsp/dsd-compensated-notes.md "Compensation": levels up to just under the range, frequencies from 1 to 30 kHz at DSD256
const TONES: [(f64, f64); 3] = [(0.600, 1.093e-4), (0.283, 7.291e-4), (0.117, 2.713e-3)];
/// SOURCE: own | the same: twice or eight times as long, or a second fit on what is left, changes nothing measurable
const SAMPLES: usize = 1 << 18;

pub fn fit_curve(t: &mut Tuning, paths: usize) {
    // inside the range, or the clipped samples would spoil the fit; 0.6 is enough, and wider ranges gain nothing from more
    let peak = t.range.min(0.6) * 0.9999;
    let input: Vec<f64> = (0..SAMPLES).map(|k| peak * TONES.iter().map(|(a, f)| a * (TAU * (f * k as f64).fract()).sin()).sum::<f64>()).collect();
    let mut bytes = vec![0u8; SAMPLES / 8];
    let mut m = modulator(t, paths, 1);
    let doubled: Vec<f64> = input.iter().map(|u| 2.0 * u).collect(); // 1.0 is 50 % modulation
    m.process(&doubled, &mut bytes);
    let late = delay(paths);
    let mut x = vec![0.0; t.filter.order];
    let mut normal = vec![vec![0.0; 5]; 4];
    for (k, u) in input[..SAMPLES - late].iter().enumerate() {
        let w: f64 = x.iter().zip(&t.filter.weights).map(|(x, a)| x * a).sum();
        let v = u * u;
        // SOURCE: common | normal equations of least squares
        let row = [*u, u * v, u * v * v, u * v * v * v, w];
        for i in 0..4 { for j in 0..5 { normal[i][j] += row[i] * row[j]; } }
        let bit = k + late;
        let y = if bytes[bit / 8] >> (7 - bit % 8) & 1 == 1 { 1.0 } else { -1.0 };
        advance(&mut x, &t.filter.gains, *u, y);
    }
    t.curve.copy_from_slice(&solve(normal));
}

/// One step of the loop filter of `design.rs` for a single path, in the order in which the running loop rounds.
/// SOURCE: own | docs/dsp/dsd-compensated-notes.md "Compensation": nothing corrects this copy, and a difference in the last digit grows with the
/// fourth power of time in a filter with five integrators at 0 Hz
fn advance(x: &mut [f64], gains: &[f64], u: f64, bit: f64) {
    let mut feed = x[0];
    x[0] = x[0] + u - bit;
    for (pair, g) in x[1..].chunks_exact_mut(2).zip(gains) {
        let next = pair[1];
        pair[0] = pair[0] + feed - g * next;
        pair[1] += pair[0];
        feed = next;
    }
}
