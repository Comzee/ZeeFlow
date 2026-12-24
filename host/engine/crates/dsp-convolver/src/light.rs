// SPDX-License-Identifier: MIT
//! The two light second filters of the two-stage form.
//!
//! [`upsampler`]: factors of 2, 4 .. 256, 16 taps per output. [`bridge`]: any ratio, so also from 352.8 to 768 kHz, 28 taps
//! per output. Which to take: docs/dsp/resampling.md "The light second filter".
//!
//! After the chosen filter has raised the rate at least 8 times, the music fills at most a sixteenth
//! of the new rate. Between such dense samples any point can be computed from 16 neighbours. Each
//! phase of this filter is that computation: a fractional delay that is exact at eight frequencies
//! spread over 0 to 1/8 of the intermediate rate, and off by less than -230 dB between them.
//! Ripple and images are the same thing here, so that one figure bounds both.

use crate::plan::Ratio;
use dsp_api::{Fir, Phase};
use std::f64::consts::PI;

/// Taps per phase.
// SOURCE: own | design/light_filter_study.out: 14 gives -203 dB, 16 gives -231 dB, 20 gives -288 dB
const WIDTH: usize = 16;
const HALF: usize = WIDTH / 2;

/// Upper end of the band that is kept exact, as a share of the intermediate rate. With a first
/// stage of 8x that is the whole source rate, twice what the source can hold, so that the images a
/// gentle first filter lets through are treated as carefully as the music.
// SOURCE: own | docs/dsp/resampling.md "The light second filter"
pub const EDGE: f64 = 1.0 / 8.0;

/// Raises the rate by `factor`.
pub fn upsampler(factor: u32) -> Fir {
    let r = factor as usize;
    let mut taps = vec![0.0; WIDTH * r];
    let centre = HALF * r;
    taps[centre] = 1.0; // phase 0 passes the intermediate samples through untouched
    for p in 1..=r / 2 {
        for (k, w) in delay_weights(p as f64 / r as f64).into_iter().enumerate() {
            // the neighbour at position k - (HALF - 1) seen from the point p / r
            let i = centre + p + (HALF - 1) * r - k * r;
            taps[i] = w;
            taps[2 * centre - i] = w;
        }
    }
    Fir { name: "light-up", up: factor, down: 1, taps, centre: centre as f64, phase: Phase::Linear }
}

/// Lowers the rate by `factor`: the same filter read the other way round. What was the image
/// rejection is now the alias rejection of 0 to [`EDGE`] of the lower rate.
// SOURCE: common | transposition of a multirate network turns an interpolator into a decimator
pub fn downsampler(factor: u32) -> Fir {
    let up = upsampler(factor);
    let taps = up.taps.iter().map(|t| t / factor as f64).collect();
    Fir { name: "light-down", up: 1, down: factor, taps, ..up }
}

/// Weights of the 16 samples at -7, -6 .. 8 that give the value at `at` (0 to 1).
// SOURCE: own | design/light_filter_study.py, `cheb_exact`; Chebyshev points as near-minimax
// interpolation nodes are common knowledge of approximation theory
fn delay_weights(at: f64) -> [f64; WIDTH] {
    // about the middle of the samples the problem splits into a cosine and a sine half
    let v = at - 0.5;
    let omega: [f64; HALF] = std::array::from_fn(|i| 2.0 * PI * EDGE * (PI * (2 * i + 1) as f64 / (2 * WIDTH) as f64).cos());
    let even = solve(omega.map(|w| std::array::from_fn(|j| (w * (j as f64 + 0.5)).cos())), omega.map(|w| (w * v).cos()));
    let odd = solve(omega.map(|w| std::array::from_fn(|j| (w * (j as f64 + 0.5)).sin())), omega.map(|w| (w * v).sin()));
    std::array::from_fn(|k| if k >= HALF { (even[k - HALF] + odd[k - HALF]) / 2.0 } else { (even[HALF - 1 - k] - odd[HALF - 1 - k]) / 2.0 })
}

/// Taps per output of the bridge.
// SOURCE: own | docs/dsp/resampling.md "The bridge": 20 taps leave 1e-13 at 5/8 of the source rate, 24 leave 4e-16, 28 1e-18
const BRIDGE_POINTS: usize = 28;

/// Brings a signal that is already oversampled at least 8 times to any other rate, `up / down` times its own: every output
/// is computed from its 28 neighbours by the polynomial through them. Does not filter: what lies above the new rate's
/// Nyquist frequency must be gone already. `None` for a ratio with a zero in it or a table above 2^24 taps.
pub fn bridge(up: u32, down: u32) -> Option<Fir> {
    Some(Fir { name: "bridge", ..polynomial(BRIDGE_POINTS, up, down)? })
}

/// Every output from the polynomial through its `points` neighbours. How many points a signal needs that ends at `band` times
/// the input rate: [`polynomial_error`]. `None` unless `points` is even, 2 to 40, and the ratio one [`bridge`] would take.
pub fn polynomial(points: usize, up: u32, down: u32) -> Option<Fir> {
    if up == 0 || down == 0 || points % 2 != 0 || !(2..=40).contains(&points) {
        return None;
    }
    let ratio = Ratio::new(up as usize, down as usize);
    let (a, b, half) = (ratio.up as i64, ratio.down as i64, points as i64 / 2);
    // the delay is a whole number of outputs
    let centre = (half * a + b - 1) / b * b;
    if centre > 1 << 23 {
        return None;
    }
    // tap 0 is zero, and so would be its mirror image at 2 * centre, which is left out: one tap less per output
    let mut taps = vec![0.0; 2 * centre as usize];
    taps[centre as usize] = 1.0;
    let mut row = vec![0.0; points];
    // SOURCE: common | barycentric Lagrange interpolation at equidistant points; the weights are binomial coefficients
    for r in 1..=a / 2 {
        let offset = |i: usize| r - a * (i as i64 + 1 - half);
        let mut binomial = 1i64; // at most 7e10 for 40 points: exact
        for (i, w) in row.iter_mut().enumerate() {
            *w = binomial as f64 / offset(i) as f64;
            binomial = -binomial * (points - 1 - i) as i64 / (i + 1) as i64;
        }
        let norm = compensated_sum(&row);
        // the phase on the other side of the sample is the same one read backwards
        for (i, w) in row.iter().enumerate() {
            taps[(centre + offset(i)) as usize] = *w / norm;
            taps[(centre - offset(i)) as usize] = *w / norm;
        }
    }
    Some(Fir { name: "polynomial", up: a as u32, down: b as u32, taps, centre: centre as f64, phase: Phase::Linear })
}

/// The most a [`polynomial`] can be off for a tone of up to `band` input rates: C(n, n/2) (pi band / 2)^n.
// SOURCE: own | the remainder of Lagrange interpolation at the middle point: docs/dsp/resampling-notes.md "The bridge's error"
pub fn polynomial_error(points: usize, band: f64) -> f64 {
    let x = PI * band / 2.0;
    (1..=points / 2).fold(1.0, |e, k| e * x * x * (points / 2 + k) as f64 / k as f64)
}

// SOURCE: common | Kahan's compensated summation
fn compensated_sum(x: &[f64]) -> f64 {
    let (mut sum, mut lost) = (0.0, 0.0);
    for v in x {
        let y = v - lost;
        let t = sum + y;
        lost = (t - sum) - y;
        sum = t;
    }
    sum
}

/// Gaussian elimination with partial pivoting.
// SOURCE: common | Golub and Van Loan, "Matrix Computations"
fn solve(mut a: [[f64; HALF]; HALF], mut b: [f64; HALF]) -> [f64; HALF] {
    for col in 0..HALF {
        let pivot = (col..HALF).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs())).expect("not empty");
        a.swap(col, pivot);
        b.swap(col, pivot);
        for row in col + 1..HALF {
            let f = a[row][col] / a[col][col];
            for j in col..HALF {
                a[row][j] -= f * a[col][j];
            }
            b[row] -= f * b[col];
        }
    }
    for row in (0..HALF).rev() {
        let known: f64 = (row + 1..HALF).map(|j| a[row][j] * b[j]).sum();
        b[row] = (b[row] - known) / a[row][row];
    }
    b
}
