// SPDX-License-Identifier: MIT
//! Filter design: the routines behind every row in [`crate::recipes`].
//!
//! Frequencies are in cycles per sample. Every result sums to 1 (unity gain at DC). Nothing is random or iterated
//! to a clock, so the same call gives the same taps, bit for bit, on the same machine and maths library.

use dsp_fir_tools::exact::bessel_i0;
use rustfft::{num_complex::Complex64, FftPlanner};
use std::f64::consts::PI;

/// Window of a windowed sinc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Window {
    /// Shortest filter for a given attenuation and transition.
    Kaiser,
    /// Longer, but the edge is a Gaussian integral: the least time spread for its bandwidth, no ripple structure.
    Gauss,
}

fn normalised(mut taps: Vec<f64>) -> Vec<f64> {
    let sum: f64 = taps.iter().sum();
    taps.iter_mut().for_each(|t| *t /= sum);
    taps
}

/// Kaiser transition factor D: `taps = D / transition` reaches `atten_db`, with window parameter `beta = pi D / 2`.
pub fn kaiser_factor(atten_db: f64) -> f64 {
    let excess = |d: f64| (2.0 / (PI * d.sqrt())).ln() - PI * d / 2.0 + atten_db / 20.0 * 10f64.ln();
    bisect(excess, 0.5, 100.0)
}

/// Distance, in standard deviations, at which a Gaussian edge has fallen to `atten_db`.
fn gauss_distance(atten_db: f64) -> f64 {
    let excess = |x: f64| {
        let tail = (1..=60).rev().fold(x, |c, k| x + k as f64 / c);
        -x * x / 2.0 - (tail * (2.0 * PI).sqrt()).ln() + atten_db / 20.0 * 10f64.ln()
    };
    bisect(excess, 1.0, 60.0)
}

/// Root of a falling function.
fn bisect(f: impl Fn(f64) -> f64, mut lo: f64, mut hi: f64) -> f64 {
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if f(mid) > 0.0 { lo = mid } else { hi = mid }
    }
    0.5 * (lo + hi)
}

/// Linear-phase low-pass of odd length, flat to `pass` and `atten_db` down from `stop` on.
pub fn windowed_sinc(pass: f64, stop: f64, atten_db: f64, window: Window) -> Vec<f64> {
    let width = stop - pass;
    let half = match window {
        Window::Kaiser => (kaiser_factor(atten_db) / width / 2.0).ceil(),
        // Standard deviation in time is distance / (pi width); cut where the window itself is `atten_db` down.
        Window::Gauss => (gauss_distance(atten_db) / (PI * width) * (atten_db / 10.0 * 10f64.ln()).sqrt()).ceil(),
    };
    sinc_of_half_length(half as usize, 0.5 * (pass + stop), atten_db, window)
}

/// The same with the length given: `taps` long, reaching `atten_db` at `stop` with the narrowest transition.
pub fn kaiser_sinc_of_length(taps: usize, stop: f64, atten_db: f64) -> Vec<f64> {
    let half = (taps - 1) / 2;
    sinc_of_half_length(half, stop - kaiser_factor(atten_db) / (2 * half) as f64 / 2.0, atten_db, Window::Kaiser)
}

fn sinc_of_half_length(half: usize, cut: f64, atten_db: f64, window: Window) -> Vec<f64> {
    let beta = PI * kaiser_factor(atten_db) / 2.0;
    let edge = 1.0 / bessel_i0(beta);
    let side: Vec<f64> = (0..=half)
        .map(|n| {
            let t = n as f64;
            let u = t / (half + 1) as f64;
            let w = match window {
                Window::Kaiser => bessel_i0(beta * (1.0 - u * u).sqrt()) * edge,
                Window::Gauss => (-u * u * atten_db / 20.0 * 10f64.ln()).exp(),
            };
            w * if n == 0 { 2.0 * cut } else { (2.0 * PI * (cut * t).fract()).sin() / (PI * t) }
        })
        .collect();
    normalised(side[1..].iter().rev().chain(&side).copied().collect())
}

/// Linear-phase filter with the magnitude `magnitude(f)`, `f` from 0 to 0.5, which must be smooth and fall to zero at 0.5.
/// The length follows from the shape: it ends where all taps left out together weigh less than -200 dB.
pub fn from_magnitude(magnitude: impl Fn(f64) -> f64) -> Vec<f64> {
    const GRID: usize = 1 << 18; // 80 times the longest result, so no time aliasing
    let mut spectrum: Vec<Complex64> =
        (0..GRID).map(|k| Complex64::new(magnitude(k.min(GRID - k) as f64 / GRID as f64), 0.0)).collect();
    FftPlanner::new().plan_fft_inverse(GRID).process(&mut spectrum);
    let side: Vec<f64> = spectrum[..GRID / 2].iter().map(|c| c.re / GRID as f64).collect();
    let half = kept_length(&side).max(2) - 1;
    normalised(side[1..=half].iter().rev().chain(&side[..=half]).copied().collect())
}

/// Every `step`-th tap of a symmetric filter, counted from the middle one: the same filter for a lower rate.
pub fn every(step: usize, taps: &[f64]) -> Vec<f64> {
    let first = (taps.len() / 2) % step;
    normalised(taps[first..].iter().step_by(step).copied().collect())
}

/// Number of leading taps to keep so that the rest sum, in absolute value, to less than 1e-10 (-200 dB).
fn kept_length(taps: &[f64]) -> usize {
    let mut left_out = 0.0;
    taps.iter().rposition(|t| { left_out += t.abs(); left_out > 1e-10 }).map_or(1, |i| i + 1)
}

/// Magnitude of a digital Butterworth low-pass (bilinear transform), 3.01 dB down at `corner`.
pub fn butterworth(order: i32, corner: f64) -> impl Fn(f64) -> f64 {
    let warp = move |f: f64| (PI * f).tan() / (PI * corner).tan();
    move |f| if f >= 0.5 { 0.0 } else { 1.0 / (1.0 + warp(f).powi(2 * order)).sqrt() }
}

/// Impulse response of a recursive low-pass: a fourth-order Bessel filter (3 dB down at `corner`) run as two recursive
/// sections, then `averages` two-point averages. It is over in microseconds, so it can be used as a finite filter: the
/// recursive response without a recursion.
pub fn bessel_with_averages(corner: f64, averages: usize) -> Vec<f64> {
    // Poles of the 4th-order Bessel low-pass that is 3.01 dB down at 1 rad/s.
    const POLES: [(f64, f64); 2] = [
        (-1.370_067_830_551_44, 0.410_249_717_493_752),
        (-0.995_208_764_350_274, 1.257_105_739_454_67),
    ];
    let mut taps = vec![0.0; 1 << 12];
    taps[0] = 1.0;
    for (re, im) in POLES {
        let (radius, angle) = ((2.0 * PI * corner * re).exp(), 2.0 * PI * corner * im);
        let (a1, a2) = (2.0 * radius * angle.cos(), radius * radius);
        let (mut y1, mut y2) = (0.0, 0.0);
        for t in taps.iter_mut() {
            *t += a1 * y1 - a2 * y2;
            (y2, y1) = (y1, *t);
        }
    }
    // Each average puts a zero at half the rate: the middle of the band that folds onto the music.
    for _ in 0..averages { taps = convolve(&taps, &[0.5, 0.5]) }
    let mut taps = normalised(taps);
    taps.truncate(kept_length(&taps));
    normalised(taps)
}

/// A sliding weighted average `width` samples wide with weights cos^`power`. No weight is negative, so the step
/// response only rises: no ringing at all. Power 0 is the plain average, 2 the Hann window, 4 falls off at 30 dB per octave.
pub fn weighted_average(power: i32, width: f64) -> Vec<f64> {
    let count = width.ceil() as usize;
    let middle = (count - 1) as f64 / 2.0;
    normalised((0..count).map(|n| (PI * (n as f64 - middle) / width).cos().powi(power)).collect())
}

/// The minimum-phase filter with the magnitude of `taps`; magnitudes below `floor` are raised smoothly to about `floor`.
pub fn minimum_phase(taps: &[f64], floor: f64) -> Vec<f64> {
    let size = (taps.len() * 64).next_power_of_two().max(1 << 16);
    let mut planner = FftPlanner::new();
    let (forward, inverse) = (planner.plan_fft_forward(size), planner.plan_fft_inverse(size));
    let mut work: Vec<Complex64> = taps.iter().map(|&t| Complex64::new(t, 0.0)).collect();
    work.resize(size, Complex64::ZERO);
    forward.process(&mut work);
    work.iter_mut().for_each(|c| *c = Complex64::new(0.5 * (c.norm_sqr() + floor * floor).ln(), 0.0));
    inverse.process(&mut work);
    for (n, c) in work.iter_mut().enumerate() {
        let fold = if n == 0 || n == size / 2 { 1.0 } else if n < size / 2 { 2.0 } else { 0.0 };
        *c = Complex64::new(c.re / size as f64 * fold, 0.0);
    }
    forward.process(&mut work);
    work.iter_mut().for_each(|c| *c = c.exp());
    inverse.process(&mut work);
    let mut out: Vec<f64> = work[..size / 2].iter().map(|c| c.re / size as f64).collect();
    // Beyond the original length there is only the rounding noise of the transforms.
    out.truncate(taps.len());
    normalised(out)
}

/// Two filters in series as one.
pub fn convolve(a: &[f64], b: &[f64]) -> Vec<f64> {
    let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    let mut out = vec![0.0; a.len() + b.len() - 1];
    for (i, s) in short.iter().enumerate() {
        out[i..i + long.len()].iter_mut().zip(long).for_each(|(o, l)| *o += s * l);
    }
    out
}

/// Delay in samples of the lowest frequencies: the centre of gravity of the taps.
pub fn centre_of_gravity(taps: &[f64]) -> f64 {
    taps.iter().enumerate().map(|(n, t)| n as f64 * t).sum::<f64>() / taps.iter().sum::<f64>()
}
