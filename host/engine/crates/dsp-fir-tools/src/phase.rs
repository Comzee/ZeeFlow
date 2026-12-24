// SPDX-License-Identifier: MIT
//! Minimum- and mixed-phase versions of a linear-phase low-pass, with the same magnitude.
//!
//! The conversion runs once, on a prototype at four times the lower rate. The impulse response of such a low-pass is a
//! smooth curve that can then be read at any other rate, so a filter is the same at every output rate, and the large
//! transform does not grow with the ratio.

use crate::exact::{exp_neg, ln, sum};
use crate::wide::{Double, Fft, Real, sin_pi, symmetric_spectrum};
use crate::window::Window;
use dsp_api::{Fir, Phase};
use std::f64::consts::PI;

// SOURCE: own | the lowest whole ratio whose images the 28-sample kernel removes, design/phase.py
const GRID: usize = 4;
/// Transform length per prototype tap.
// SOURCE: own | design/phase.py: error against transform length
const TRANSFORM_PER_TAP: usize = 256;
/// The kernel that reads the prototype between its samples: its length in them, and the beta of its Kaiser window. It is
/// flat up to 0.58 of the lower rate and removes the prototype's images, both to -285 dB.
// SOURCE: own | design/phase.py
const KERNEL: usize = 28;
const KERNEL_BETA: f64 = 31.0;

/// An impulse response that can be read at any rate.
pub struct Curve {
    samples: Vec<f64>,
    first: i64,
}

impl Curve {
    /// `low_pass` is one half of a symmetric impulse response, from its middle at 0 to `length` / 2, in samples of the
    /// lower rate; `depth` its stopband in dB. `linear_share` is how much of the linear delay stays: 0 gives minimum
    /// phase, 1 linear phase.
    // SOURCE: public | N. Damera-Venkata, B. L. Evans, S. R. McCaslin, Design of optimal minimum phase digital FIR filters using
    // discrete Hilbert transforms, IEEE Trans. Signal Processing 48(5), 2000, https://users.ece.utexas.edu/~bevans/papers/2000/minPhase/minPhase.pdf
    pub fn new(low_pass: impl Fn(Double) -> Double, length: usize, depth: f64, linear_share: f64) -> Self {
        let half = length * GRID / 2;
        let n = (2 * half * TRANSFORM_PER_TAP).next_power_of_two();
        // The logarithm turns rounding noise at the bottom of the stopband into errors of phase, so this first transform
        // alone runs in 106 bits. In 64 bits a 250 dB filter would have taps wrong by -150 dB of the peak (design/phase.py).
        let taps: Vec<Double> = (0..=half).map(|k| low_pass(Double::from(k as f64 / GRID as f64))).collect();
        let fine = symmetric_spectrum(&taps, n);
        let at_zero = fine[0];

        // ln |H|, with |H|^2 lifted by a small constant, so that it stays smooth between the zeros of the stopband. The lift
        // changes the middle value of the autocorrelation only, so a minimum-phase filter keeps its length.
        // SOURCE: public | O. Herrmann, H. W. Schuessler, Design of nonrecursive digital filters with minimum phase, Electronics
        // Letters 6(11), 1970; docs/research/dsp/04-phase-time-domain-apodizing/phase-and-minimum-phase.md section 5
        // SOURCE: own | its size, design/phase.py
        let lift = exp_neg((depth + 6.0) / 10.0 * std::f64::consts::LN_10);
        let log: Vec<f64> = fine.iter().map(|v| (*v / at_zero).value()).map(|v| 0.5 * ln(v * v + lift)).collect();

        // Phase of the minimum-phase filter = transform of the odd part of the folded cepstrum.
        let transform = Fft::new(n);
        let mut x: Vec<(f64, f64)> = (0..n).map(|k| (log[k.min(n - k)], 0.0)).collect();
        transform.run(&mut x);
        for (k, v) in x.iter_mut().enumerate() {
            let sign = if k == 0 || k == n / 2 { 0.0 } else if k < n / 2 { 1.0 } else { -1.0 };
            *v = (sign * v.0 / n as f64, 0.0);
        }
        transform.run(&mut x);
        // SOURCE: common | the phase of a mixture is the mixture of the phases. The linear part is left out: time zero is where
        // the linear share has its middle. The minus sign turns the forward transform that follows into an inverse one.
        for (k, v) in x.iter_mut().enumerate() {
            let half_turns = (1.0 - linear_share) * v.1 / PI;
            let size = exp_neg(-log[k.min(n - k)]) / n as f64;
            *v = (size * sin_pi(0.5 - half_turns), -size * sin_pi(half_turns));
        }
        transform.run(&mut x);

        // A minimum-phase filter is as long as its original. A mixed one does not end; what is cut here is below -245 dB.
        // SOURCE: own | design/phase.py
        let (before, after) = if linear_share == 0.0 { (0, 2 * half + 1) } else { (2 * half * 15 / 16, 2 * half * 21 / 16) };
        let samples = (0..before + after).map(|k| x[(n + k - before) % n].0).collect();
        Curve { samples, first: -(before as i64) }
    }

    /// The curve at `per` points per sample of the lower rate.
    // SOURCE: common | band-limited interpolation with a windowed sinc (J. O. Smith, Digital Audio Resampling Home Page,
    // https://ccrma.stanford.edu/~jos/resample/)
    fn read(&self, per: u32) -> Vec<f64> {
        let kernel = Window::kaiser(KERNEL_BETA);
        let (up, per, reach) = (GRID as i64, per as i64, KERNEL as i64 / 2);
        // The kernel for each distinct place between two prototype samples.
        let rows: Vec<[f64; KERNEL]> = (0..per)
            .map(|p| std::array::from_fn(|i| kernel.low_pass(1.0, KERNEL as f64, p as f64 / per as f64 + (reach - 1 - i as i64) as f64)))
            .collect();
        let last = self.first + self.samples.len() as i64;
        ((self.first - reach) * per / up..(last + reach) * per / up)
            .map(|k| {
                let base = (k * up).div_euclid(per) - (reach - 1) - self.first;
                let row = &rows[(k * up).rem_euclid(per) as usize];
                let sample = |i: usize| self.samples.get(usize::try_from(base + i as i64).ok()?).map(|s| s * row[i]);
                (0..KERNEL).filter_map(sample).sum()
            })
            .collect()
    }

    /// The finished filter for a conversion by `up` / `down`. `centre` is the delay of the lowest frequencies, which is what
    /// lines it up with other filters.
    pub fn fir(&self, name: &'static str, up: u32, down: u32, phase: Phase) -> Fir {
        let mut taps = self.read(up.max(down));
        // The ends that are only rounding go.
        let floor = taps.iter().fold(0.0f64, |a, t| a.max(t.abs())) * 1e-16;
        let used = |t: &f64| t.abs() > floor;
        taps.truncate(taps.iter().rposition(used).map_or(0, |i| i + 1));
        taps.drain(..taps.iter().position(used).unwrap_or(0));
        let total = sum(taps.iter().copied());
        // SOURCE: common | group delay at zero frequency = first moment of the taps
        let centre = sum(taps.iter().zip(0u32..).map(|(h, k)| k as f64 * h)) / total;
        taps.iter_mut().for_each(|h| *h *= up as f64 / total);
        Fir { name, up, down, taps, centre, phase }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against a conversion in 126 bits by an independent program, design/phase.py, which also wrote the file.
    #[test]
    fn taps_match_a_wider_calculation() {
        // cut, length, beta, depth, linear share: the table CASES of design/phase.py
        let cases = [
            ("deep-minimum", 20_723.0 / 22_050.0, 256, 27.6, 245.0, 0.0),
            ("steep-minimum", 21_792.0 / 22_050.0, 584, 28.1, 246.0, 0.0),
            ("closed-intermediate", 20_515.0 / 22_050.0, 203, 21.27, 200.0, 0.75),
            ("gentle-minimum", 19_007.0 / 22_050.0, 46, 11.67, 114.0, 0.0),
        ];
        for (name, cut, length, beta, depth, share) in cases {
            let window = Window::kaiser(beta);
            let curve = Curve::new(|t| window.low_pass(cut, length as f64, t), length, depth, share);
            let mut worst: f64 = 0.0;
            for line in include_str!("../tests/phase_reference.csv").lines().filter(|l| l.starts_with(name)) {
                let mut f = line.split(',').skip(1);
                let (index, want): (usize, f64) = (f.next().unwrap().parse().unwrap(), f.next().unwrap().parse().unwrap());
                worst = worst.max((curve.samples[index] - want).abs());
            }
            println!("{name}: largest tap error {worst:.1e}, peak {:.2}", curve.samples.iter().fold(0.0f64, |a, v| a.max(v.abs())));
            assert!(worst < 1e-14, "{name}: {worst:.1e}");
        }
    }

    /// Between the points of the grid, and in every other way too: the magnitude is that of the linear-phase filter.
    #[test]
    fn magnitude_is_kept_at_any_rate() {
        use crate::measure::gain;
        let (cut, length, window) = (0.93, 80, Window::kaiser(23.0));
        let steps = 7;
        let half: Vec<f64> = (0..=length * steps / 2).map(|n| window.low_pass(cut, length as f64, n as f64 / steps as f64)).collect();
        let taps: Vec<f64> = half.iter().skip(1).rev().chain(&half).copied().collect();
        let scale = steps as f64 / sum(taps.iter().copied());
        let linear = Fir { name: "", up: 7, down: 3, taps: taps.iter().map(|t| t * scale).collect(), centre: 280.0, phase: Phase::Linear };
        for (share, phase) in [(0.0, Phase::Minimum), (0.75, Phase::Intermediate)] {
            let fir = Curve::new(|t| window.low_pass(cut, length as f64, t), length, 212.0, share).fir("", 7, 3, phase);
            for k in 0..500 {
                let turns = k as f64 / 1000.0;
                assert!((gain(&fir, turns, 1.0) - gain(&linear, turns, 1.0)).abs() < 5e-11, "{phase:?} {turns}");
            }
        }
    }
}
