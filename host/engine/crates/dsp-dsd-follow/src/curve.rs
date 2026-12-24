// SPDX-License-Identifier: MIT
//! The compensation of a loop: what its two-valued decision bends, bent back in front of it.
use crate::chain::{Chain, Vec8, dot};
use crate::modulator::Noise;
use std::f64::consts::TAU;

/// Coefficients of `u, u³, u⁵, u⁷`, with `u` the modulation.
pub type Curve = [f64; 4];

/// Least modulation of the test signal: quiet loops are measured well beyond the level they serve, or the high powers would be guesswork.
// SOURCE: own | docs/dsp/dsd-follow-notes.md "The bend": 0.05 spoils the quiet loops, 0.25 and 0.4 are alike
const LEAST: f64 = 0.4;
/// Length of the measurement, and what is left out at its start.
// SOURCE: own | the same: four times as long changes nothing
const SAMPLES: usize = 1 << 15;
const SETTLE: usize = 1 << 10;
/// Cycles per sample of the test tone; its phases never repeat.
// SOURCE: common | a share of the golden ratio, 2.6 kHz at DSD64
const TONE: f64 = 0.000_927_05;

/// Runs the loop on a tone and fits the average output of its filter, which is what the decision costs, as a function of the input.
// SOURCE: own | docs/dsp/dsd-compensated.md "The compensation": derivation
pub fn fit(chain: &Chain, weights: &Vec8, level: f64, dither: f64) -> Curve {
    let level = level.max(LEAST);
    let mut noise = Noise::new(1);
    let mut x = [0.0; 8];
    // SOURCE: common | normal equations of least squares
    let mut sums = [[0.0f64; 5]; 4];
    for k in (0..SAMPLES).step_by(8) {
        for (k, d) in (k..).zip(noise.next(dither, dither)) {
            let shape = (TAU * (TONE * k as f64).fract()).sin();
            let (u, push) = (level * shape, dot(weights, &x));
            if k >= SETTLE {
                let square = shape * shape;
                let row = [shape, shape * square, shape * square * square, shape * square * square * square, push];
                for i in 0..4 { for j in 0..5 { sums[i][j] += row[i] * row[j]; } }
            }
            x = chain.advance(&x, u - 1f64.copysign(u + push + d));
        }
    }
    let found = solve(sums);
    std::array::from_fn(|i| found[i] / level.powi(2 * i as i32 + 1))
}

/// Four equations; the last column is the right side.
// SOURCE: common | Gaussian elimination; the matrix is positive definite, so no pivots need to be sought
fn solve(mut a: [[f64; 5]; 4]) -> Curve {
    for i in 0..4 {
        for j in i + 1..4 {
            let f = a[j][i] / a[i][i];
            for k in i..5 { a[j][k] -= f * a[i][k]; }
        }
    }
    let mut c = [0.0; 4];
    for i in (0..4).rev() { c[i] = (a[i][4] - (i + 1..4).map(|j| a[i][j] * c[j]).sum::<f64>()) / a[i][i]; }
    c
}
