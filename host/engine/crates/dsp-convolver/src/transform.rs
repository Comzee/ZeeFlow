// SPDX-License-Identifier: MIT
//! Running an FIR in the frequency domain: overlap-save, with the rate change done on the spectra.
//!
//! A block of `fft_in` inputs is transformed at the input rate. Zero-stuffing by `up` only repeats
//! that spectrum, and keeping every `down`-th sample only folds the product, so neither costs a
//! transform: the forward one runs at the input rate and the inverse one at the output rate.
//! Long filters are cut into `parts` equal pieces that share the input spectra.
// SOURCE: common | overlap-save convolution; uniformly partitioned form with a frequency-domain delay line
// SOURCE: public | the repeated spectrum in place of zero-stuffing: R. Sykes, libsoxr, DFT stage, as described in
// docs/research/dsp/03-multirate-structures-and-src-code/fast-convolution-and-staging.md, section 2 (idea only, no code)
// SOURCE: own | the folding for whole-number ratios up/down, and its memory layout: docs/dsp/resampling.md "By transform"

use crate::kernels::{clean, cmac, Cpu, Four, Lanes};
use crate::plan::{Ratio, Stage};
use realfft::num_complex::Complex64;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};
use std::sync::Arc;

/// Block sizes, all in input samples.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// Inputs between two transforms.
    pub hop: usize,
    /// Inputs spanned by one piece of the filter.
    pub span: usize,
    pub parts: usize,
}

impl Shape {
    pub fn fft_in(&self) -> usize {
        self.hop + self.span
    }
}

/// Groups of four bins worked on together: 4 KB each of sum, filter and spectrum, which fits any
/// first-level cache.
// SOURCE: own | docs/dsp/resampling.md "By transform"
const TILE: usize = 64;

/// The shared tables of one transform stage.
pub struct TransformPlan {
    ratio: Ratio,
    shape: Shape,
    /// The filter's spectrum in exactly the order in which `run_block` reads it.
    filter: Vec<Lanes>,
    forward: Arc<dyn RealToComplex<f64>>,
    inverse: Arc<dyn ComplexToReal<f64>>,
    cpu: Cpu,
}

impl TransformPlan {
    /// `shape` must come from [`crate::cost`]: hop and span are multiples of `down`, their sum of `4 * down`.
    pub fn new(taps: &[f64], ratio: Ratio, shape: Shape, cpu: Cpu) -> TransformPlan {
        let Ratio { up, down } = ratio;
        let fft_in = shape.fft_in();
        assert!(fft_in % (4 * down) == 0 && shape.span % down == 0);
        assert!(shape.parts == 1 || shape.span == shape.hop);
        assert!(shape.parts * shape.span * up >= taps.len());

        let fft_out = fft_in / down * up;
        let full = fft_in * up;
        let mut planner = RealFftPlanner::<f64>::new();
        let (forward, inverse) = (planner.plan_fft_forward(fft_in), planner.plan_fft_inverse(fft_out));

        // each piece's spectrum on the grid of the zero-stuffed block; both transforms are unscaled
        let big = planner.plan_fft_forward(full);
        let (mut time, mut scratch) = (big.make_input_vec(), big.make_scratch_vec());
        let spectra: Vec<Vec<Complex64>> = (0..shape.parts)
            .map(|p| {
                let from = (p * shape.span * up).min(taps.len());
                let piece = &taps[from..taps.len().min(from + shape.span * up)];
                time.fill(0.0);
                for (t, h) in time.iter_mut().zip(piece) {
                    *t = h / full as f64;
                }
                let mut spectrum = big.make_output_vec();
                big.process_with_scratch(&mut time, &mut spectrum, &mut scratch).expect("sizes match");
                spectrum
            })
            .collect();

        let groups = (fft_out / 2 + 1).div_ceil(4);
        let mut filter = Vec::with_capacity(groups * down * shape.parts);
        for tile in (0..groups).step_by(TILE) {
            for spectrum in &spectra {
                for fold in 0..down {
                    for group in tile..groups.min(tile + TILE) {
                        filter.push(gather(|i| {
                            let bin = (group * 4 + i + fold * fft_out) % full;
                            if bin <= full / 2 { spectrum[bin] } else { spectrum[full - bin].conj() }
                        }));
                    }
                }
            }
        }
        TransformPlan { ratio, shape, filter, forward, inverse, cpu }
    }
}

fn gather(bin: impl Fn(usize) -> Complex64) -> Lanes {
    std::array::from_fn(|i| if i < 4 { bin(i).re } else { bin(i - 4).im })
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
fn filter_avx2(plan: &TransformPlan, spectra: &[Lanes], newest: usize, sum: &mut [Lanes]) {
    filter_with::<std::arch::x86_64::__m256d>(plan, spectra, newest, sum)
}

/// Multiplies the input spectra with the filter's and folds the product onto the output's bins.
#[inline(always)]
fn filter_with<V: Four>(plan: &TransformPlan, spectra: &[Lanes], newest: usize, sum: &mut [Lanes]) {
    let Ratio { up, down } = plan.ratio;
    let (parts, ring) = (plan.shape.parts, plan.shape.fft_in() / 4);
    let fold_step = ring / down * up % ring;
    let mut filter = plan.filter.as_slice();
    sum.fill([0.0; 8]);
    for (tile, sum) in sum.chunks_mut(TILE).enumerate() {
        for part in 0..parts {
            let slot = (newest + parts - part) % parts;
            let spectrum = &spectra[slot * ring..][..ring];
            let mut at = tile * TILE % ring;
            for _ in 0..down {
                let (h, rest) = filter.split_at(sum.len());
                filter = rest;
                // the input's spectrum repeats: start again at its beginning whenever it ends
                let (mut done, mut from) = (0, at);
                while done < sum.len() {
                    let run = (sum.len() - done).min(ring - from);
                    cmac::<V>(&mut sum[done..done + run], &h[done..done + run], &spectrum[from..from + run]);
                    done += run;
                    from = 0;
                }
                at = (at + fold_step) % ring;
            }
        }
    }
}

/// One channel running through a [`TransformPlan`].
pub struct Transform {
    plan: Arc<TransformPlan>,
    /// The last `fft_in` inputs, oldest first; the first `filled` of them have arrived.
    past: Vec<f64>,
    filled: usize,
    /// Spectra of the last blocks, a ring of `parts`; `newest` is the current one.
    spectra: Vec<Lanes>,
    newest: usize,
    sum: Vec<Lanes>,
    work_in: Vec<f64>,
    bins_in: Vec<Complex64>,
    bins_out: Vec<Complex64>,
    work_out: Vec<f64>,
    scratch: Vec<Complex64>,
}

impl Transform {
    pub fn new(plan: Arc<TransformPlan>) -> Transform {
        let fft_in = plan.shape.fft_in();
        let bins_out = plan.inverse.make_input_vec();
        Transform {
            past: vec![0.0; fft_in],
            filled: plan.shape.span,
            spectra: vec![[0.0; 8]; plan.shape.parts * fft_in / 4],
            newest: 0,
            sum: vec![[0.0; 8]; bins_out.len().div_ceil(4)],
            work_in: plan.forward.make_input_vec(),
            bins_in: plan.forward.make_output_vec(),
            bins_out,
            work_out: plan.inverse.make_output_vec(),
            scratch: vec![Complex64::default(); plan.forward.get_scratch_len().max(plan.inverse.get_scratch_len())],
            plan,
        }
    }

    fn run_block(&mut self, output: &mut Vec<f64>) {
        let TransformPlan { ratio, shape, forward, inverse, cpu, .. } = &*self.plan;
        let fft_in = shape.fft_in();
        let ring = fft_in / 4;

        self.work_in.copy_from_slice(&self.past);
        forward.process_with_scratch(&mut self.work_in, &mut self.bins_in, &mut self.scratch).expect("sizes match");
        // the whole circle, not only its upper half: then every copy below runs forwards
        self.newest = (self.newest + 1) % shape.parts;
        for (g, lanes) in self.spectra[self.newest * ring..][..ring].iter_mut().enumerate() {
            *lanes = gather(|i| {
                let bin = 4 * g + i;
                if bin <= fft_in / 2 { self.bins_in[bin] } else { self.bins_in[fft_in - bin].conj() }
            });
        }

        match cpu {
            // SAFETY: `Avx2Fma` is only made by `Cpu::detect`, after it found both features.
            #[cfg(target_arch = "x86_64")]
            Cpu::Avx2Fma => unsafe { filter_avx2(&self.plan, &self.spectra, self.newest, &mut self.sum) },
            Cpu::Portable => filter_with::<[f64; 4]>(&self.plan, &self.spectra, self.newest, &mut self.sum),
        }

        for (i, bin) in self.bins_out.iter_mut().enumerate() {
            let g = &self.sum[i / 4];
            *bin = Complex64::new(g[i % 4], g[4 + i % 4]);
        }
        // real by symmetry; the inverse transform insists on an exact zero
        self.bins_out[0].im = 0.0;
        self.bins_out.last_mut().expect("never empty").im = 0.0;
        inverse.process_with_scratch(&mut self.bins_out, &mut self.work_out, &mut self.scratch).expect("sizes match");
        output.extend_from_slice(&self.work_out[shape.span / ratio.down * ratio.up..]);

        self.past.copy_within(shape.hop.., 0);
        self.filled = shape.span;
    }
}

impl Stage for Transform {
    fn push(&mut self, mut input: &[f64], output: &mut Vec<f64>) {
        while !input.is_empty() {
            let (now, later) = input.split_at(input.len().min(self.past.len() - self.filled));
            for (p, &x) in self.past[self.filled..].iter_mut().zip(now) {
                *p = clean(x);
            }
            self.filled += now.len();
            if self.filled == self.past.len() {
                self.run_block(output);
            }
            input = later;
        }
    }

    fn reset(&mut self) {
        self.past.fill(0.0);
        self.filled = self.plan.shape.span;
        self.spectra.fill([0.0; 8]);
        self.newest = 0;
    }

    fn max_output(&self, input: usize) -> usize {
        let Shape { hop, .. } = self.plan.shape;
        (input + hop - 1) / hop * (hop / self.plan.ratio.down * self.plan.ratio.up)
    }
}
