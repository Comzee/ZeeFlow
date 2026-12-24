// SPDX-License-Identifier: MIT
//! Upsampling with a long FIR by FFT ("overlap-save").
//!
//! One step takes the last K source samples, of which only the newest are new:
//!
//! 1. transform them (K points);
//! 2. repeat that spectrum L times: this *is* the spectrum of the signal with L - 1 zeros after each sample;
//! 3. multiply by the filter's spectrum (K x L points, made once);
//! 4. transform back and drop the start, which the missing older samples have spoiled.
//!
//! The result equals the plain sum over all taps up to the rounding of 64-bit numbers.

use crate::fft::RealFft;
use std::sync::Arc;
use dsp_api::{Fir, Resampler};

/// The smallest transform of source samples: short filters still work in blocks of some 90 ms at 44.1 kHz.
const MIN_BLOCK: usize = 4096;

/// What the channels share: the transforms and the filter's spectrum.
struct Plan {
    up: usize,
    taps: usize,
    centre: f64,
    /// Source samples a step repeats from the one before, and the new ones it takes.
    history: usize,
    step: usize,
    small: RealFft,
    large: RealFft,
    re: Vec<f64>,
    im: Vec<f64>,
}

/// One channel.
pub struct FftResampler {
    plan: Arc<Plan>,
    /// The last K source samples; the first `history + filled` are valid.
    window: Vec<f64>,
    filled: usize,
    /// Source samples since the last reset, and output samples given.
    taken: u64,
    given: u64,
    small: (Vec<f64>, Vec<f64>),
    large: (Vec<f64>, Vec<f64>),
    out: Vec<f64>,
}

/// One resampler per channel for `fir`. `None` for a design with a `down` other than 1 or an `up` that is no power of two.
pub fn resamplers(fir: &Fir, channels: usize) -> Option<Vec<Box<dyn Resampler>>> {
    let up = fir.up as usize;
    if fir.down != 1 || !up.is_power_of_two() || fir.taps.is_empty() {
        return None;
    }
    let history = (fir.taps.len() - 1).div_ceil(up);
    let block = (4 * history).next_power_of_two().max(MIN_BLOCK);
    let (small, large) = (RealFft::new(block), RealFft::new(block * up));
    let mut padded = fir.taps.clone();
    padded.resize(block * up, 0.0);
    let (mut re, mut im) = (vec![0.0; large.bins()], vec![0.0; large.bins()]);
    large.forward(&padded, &mut re, &mut im);
    let plan = Arc::new(Plan { up, taps: fir.taps.len(), centre: fir.centre, history, step: block - history, small, large, re, im });
    Some((0..channels).map(|_| Box::new(FftResampler::new(plan.clone())) as Box<dyn Resampler>).collect())
}

impl FftResampler {
    fn new(plan: Arc<Plan>) -> FftResampler {
        let pair = |n: usize| (vec![0.0; n], vec![0.0; n]);
        FftResampler {
            window: vec![0.0; plan.small.len()],
            filled: 0,
            taken: 0,
            given: 0,
            small: pair(plan.small.bins()),
            large: pair(plan.large.bins()),
            out: vec![0.0; plan.large.len()],
            plan,
        }
    }

    /// Computes the window. Its new samples' output is then in `out`, from `history * up` on.
    fn transform(&mut self) {
        let p = &*self.plan;
        let block = p.small.len();
        let (sr, si) = (&mut self.small.0, &mut self.small.1);
        p.small.forward(&self.window, sr, si);
        let (lr, li) = (&mut self.large.0, &mut self.large.1);
        for k in 0..p.large.bins() {
            // Bin k of the repeated spectrum; its upper half is the mirror image of the lower.
            let j = k & (block - 1);
            let (xr, xi) = if j <= block / 2 { (sr[j], si[j]) } else { (sr[block - j], -si[block - j]) };
            lr[k] = xr * p.re[k] - xi * p.im[k];
            li[k] = xr * p.im[k] + xi * p.re[k];
        }
        p.large.inverse(lr, li, &mut self.out);
    }

    fn feed(&mut self, mut input: &[f64], output: &mut Vec<f64>) {
        let (history, step, up) = (self.plan.history, self.plan.step, self.plan.up);
        while !input.is_empty() {
            let n = input.len().min(step - self.filled);
            let at = history + self.filled;
            self.window[at..at + n].copy_from_slice(&input[..n]);
            self.filled += n;
            input = &input[n..];
            if self.filled == step {
                self.transform();
                output.extend_from_slice(&self.out[history * up..]);
                self.given += (step * up) as u64;
                self.window.copy_within(step.., 0);
                self.filled = 0;
            }
        }
    }
}

impl Resampler for FftResampler {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        self.taken += input.len() as u64;
        self.feed(input, output);
    }

    /// In all, `up` samples for each source sample and the filter's length less one after them.
    fn flush(&mut self, output: &mut Vec<f64>) {
        if self.taken > 0 {
            let total = self.taken * self.plan.up as u64 + self.plan.taps as u64 - 1;
            let from = output.len();
            let before = self.given;
            while self.given < total {
                let silence = [0.0; 256];
                let n = silence.len().min(self.plan.step - self.filled);
                self.feed(&silence[..n], output);
            }
            output.truncate(from + (total - before) as usize);
        }
        self.reset();
    }

    fn reset(&mut self) {
        self.window.fill(0.0);
        (self.filled, self.taken, self.given) = (0, 0, 0);
    }

    fn max_output(&self, input_len: usize) -> usize {
        (input_len + self.plan.step) / self.plan.step * self.plan.step * self.plan.up
    }

    fn delay(&self) -> f64 {
        self.plan.centre
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kaiser::KAISER;
    use std::f64::consts::PI;
    use dsp_api::{FirDesign, Phase};

    fn run(r: &mut dyn Resampler, input: &[f64], chunk: usize) -> Vec<f64> {
        let mut out = Vec::new();
        for c in input.chunks(chunk) {
            let before = out.len();
            r.process(c, &mut out);
            assert!(out.len() - before <= r.max_output(c.len()));
        }
        r.flush(&mut out);
        out
    }

    #[test]
    fn equals_the_plain_sum() {
        // An unsymmetrical filter with no pattern, so that a shifted or mirrored one would be seen.
        let mut s = 7u64;
        let mut random = || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (s >> 32) as f64 / 2f64.powi(31) - 1.0
        };
        for (up, taps, frames) in [(4u32, 333usize, 9000usize), (1, 64, 5000), (16, 1, 10), (2, 9001, 100)] {
            let taps: Vec<f64> = (0..taps).map(|_| random()).collect();
            let x: Vec<f64> = (0..frames).map(|_| random()).collect();
            let fir = Fir { name: "test", up, down: 1, centre: 0.0, phase: Phase::Minimum, taps: taps.clone() };
            let mut r = resamplers(&fir, 1).unwrap().remove(0);
            let y = run(&mut *r, &x, 777);
            let u = up as usize;
            assert_eq!(y.len(), frames * u + taps.len() - 1);
            for (n, v) in y.iter().enumerate() {
                let mut sum = 0.0;
                let mut k = n % u;
                while k < taps.len() && k <= n {
                    sum += taps[k] * x.get((n - k) / u).copied().unwrap_or(0.0);
                    k += u;
                }
                assert!((sum - v).abs() < 1e-10, "up {up}, sample {n}: {sum}, got {v}");
            }
            // After a flush the next music finds nothing of the last.
            assert_eq!(run(&mut *r, &x, 5000), y);
        }
    }

    #[test]
    fn a_tone_comes_out_as_the_same_tone() {
        let mut r = resamplers(&KAISER.design(44_100, 705_600).unwrap(), 2).unwrap().remove(1);
        let x: Vec<f64> = (0..44_100).map(|n| 0.5 * (2.0 * PI * 19_000.0 * n as f64 / 44_100.0).sin()).collect();
        let y = run(&mut *r, &x, 1024);
        let delay = r.delay() as usize;
        for n in 100_000..600_000 {
            let want = 0.5 * (2.0 * PI * 19_000.0 * n as f64 / 705_600.0).sin();
            assert!((y[n + delay] - want).abs() < 2e-7, "sample {n}: {want}, got {}", y[n + delay]);
        }
    }

    #[test]
    fn silence_and_nothing() {
        let mut r = resamplers(&KAISER.design(48_000, 96_000).unwrap(), 1).unwrap().remove(0);
        assert!(run(&mut *r, &[0.0; 5000], 500).iter().all(|x| *x == 0.0));
        assert!(run(&mut *r, &[], 1).is_empty());
    }

    #[test]
    fn a_design_it_cannot_run_is_refused() {
        let mut f = KAISER.design(48_000, 96_000).unwrap();
        f.down = 3;
        assert!(resamplers(&f, 1).is_none());
        (f.down, f.up) = (1, 3);
        assert!(resamplers(&f, 1).is_none());
    }
}
