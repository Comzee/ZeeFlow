// SPDX-License-Identifier: MIT
//! The points between the samples, for rates at which the samples alone do not show how high the waveform goes.
//!
//! At 88.2 kHz a pulse that reaches up to half the rate can stand at full scale on every sample and 2.9 dB over between them. The DAC computes those points,
//! and what does not fit there is cut off after all. So the limiter works on a finer grid; the samples themselves stay in it, bit for bit.
// SOURCE: public | a windowed sinc in branches, with the samples as one of them, is textbook

use std::f64::consts::PI;

/// From here on the samples are close enough: what is between them is 0.1 dB higher at most.
// SOURCE: own | docs/dsp/overs-notes.md "Between the samples"
const FINE_HZ: f64 = 300_000.0;
/// Samples to either side that a point between them is made from: right within 0.002 up to 0.43 of the rate.
const SIDE: usize = 16;
const BETA: f64 = 6.0;

/// So many times finer has the grid to be.
pub fn times(rate_hz: f64) -> usize { [1, 2, 4].into_iter().find(|n| rate_hz * *n as f64 >= FINE_HZ).unwrap_or(4) }

pub struct Finer {
    /// For each point between two samples, one after the other: the weights of the samples around it.
    branches: Vec<Vec<f64>>,
    past: Vec<f64>,
}

impl Finer {
    pub fn new(times: usize, step: usize) -> Finer {
        let branch = |j: usize| {
            let at = |k: usize| k as f64 - (SIDE - 1) as f64 - j as f64 / times as f64;
            let raw: Vec<f64> = (0..2 * SIDE).map(|k| (PI * at(k)).sin() / (PI * at(k)) * crate::pulse::window(at(k) / SIDE as f64, BETA)).collect();
            let sum: f64 = raw.iter().sum();
            raw.iter().map(|x| x / sum).collect()
        };
        Finer { branches: (1..times).map(branch).collect(), past: vec![0.0; 2 * SIDE - 1 + step] }
    }

    /// Samples from in to out, at the rate of the samples.
    pub fn delay() -> usize { SIDE }

    /// One step: `fine` gets `times` points for each sample of `input`, the first of them the sample itself.
    pub fn run(&mut self, input: &[f64], fine: &mut [f64]) {
        let (times, keep) = (self.branches.len() + 1, 2 * SIDE - 1);
        self.past.copy_within(input.len().., 0);
        self.past[keep..].copy_from_slice(input);
        for (around, out) in self.past.windows(2 * SIDE).zip(fine.chunks_exact_mut(times)) {
            out[0] = around[SIDE - 1];
            for (out, weights) in out[1..].iter_mut().zip(&self.branches) {
                let mut sums = [0.0; 8];
                for (w, x) in weights.chunks_exact(8).zip(around.chunks_exact(8)) { for i in 0..8 { sums[i] += w[i] * x[i]; } }
                let y: f64 = sums.iter().sum();
                *out = if y.is_finite() { y } else { 0.0 };
            }
        }
    }

    pub fn reset(&mut self) { self.past.fill(0.0); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_samples_stay_and_the_points_between_are_right() {
        assert_eq!([88_200.0, 96_000.0, 176_400.0, 192_000.0, 352_800.0, 768_000.0].map(times), [4, 4, 2, 2, 1, 1]);
        for (times, share) in [(2, 0.02), (4, 0.23), (4, 0.43)] {
            let (n, step) = (440, 44);
            let wave = |t: f64| (2.0 * PI * share * t + 0.3).sin();
            let x: Vec<f64> = (0..n).map(|i| wave(i as f64)).collect();
            let mut y = vec![0.0; n * times];
            let mut finer = Finer::new(times, step);
            for (x, y) in x.chunks_exact(step).zip(y.chunks_exact_mut(step * times)) { finer.run(x, y); }
            for (i, y) in y.iter().enumerate().skip(2 * SIDE * times) {
                let t = i as f64 / times as f64 - SIDE as f64;
                assert!((y - wave(t)).abs() < 2e-3, "{times}, {share}: {y} at {t}");
                assert!(i % times > 0 || *y == x[i / times - SIDE]);
            }
        }
    }
}
