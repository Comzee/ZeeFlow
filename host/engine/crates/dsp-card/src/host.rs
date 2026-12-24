// SPDX-License-Identifier: MIT
//! The processor's version of the convolution: what the card is compared with, and what takes over from it.
//!
//! A [`HostChain`] keeps the recent input and can compute any recent cycle from it. While the card works it only stores
//! input, which costs next to nothing; the spectra of old blocks are made when they are first asked for.

use crate::layout::Layout;
use dsp_api::Fir;
use realfft::{num_complex::Complex, ComplexToReal, RealFftPlanner, RealToComplex};
use std::sync::Arc;

type C64 = Complex<f64>;

/// One filter stage, ready for use: the cut, the spectra of all branches, and the transforms. Shared by all channels.
pub struct Stage {
    pub layout: Layout,
    /// The most the stage can make of an input whose samples are within +-1: the largest sum of |tap| over the taps that one
    /// output uses.
    pub gain: f64,
    /// `[p][part · down + q][k]`, k = 0..=block, scaled so that forward, product and inverse give the convolution.
    spectra: Vec<C64>,
    forward: Arc<dyn RealToComplex<f64>>,
    inverse: Arc<dyn ComplexToReal<f64>>,
}

impl Stage {
    pub fn new(fir: &Fir, layout: Layout) -> Stage {
        assert_eq!((fir.taps.len(), fir.up as usize, fir.down as usize), (layout.taps, layout.up, layout.down), "layout made for another filter");
        assert!(fir.taps.iter().all(|t| t.is_finite()), "filter holds a value that is not a number");
        let mut planner = RealFftPlanner::<f64>::new();
        let forward = planner.plan_fft_forward(2 * layout.block);
        let inverse = planner.plan_fft_inverse(2 * layout.block);
        let bins = layout.block + 1;
        let mut spectra = vec![C64::default(); layout.up * layout.sources() * bins];
        let mut window = forward.make_input_vec();
        let mut scratch = forward.make_scratch_vec();
        let scale = 1.0 / (2 * layout.block) as f64;             // a power of two: no rounding
        for p in 0..layout.up { for s in 0..layout.sources() {
            layout.branch(&fir.taps, p, s % layout.down, s / layout.down, &mut window);
            let h = &mut spectra[(p * layout.sources() + s) * bins..][..bins];
            forward.process_with_scratch(&mut window, h, &mut scratch).expect("sizes match");
            for v in h.iter_mut() { *v *= scale; }
        } }
        // Output `m` uses the taps `m * down mod up` and every `up`-th from there on.
        let mut sums = vec![0.0; layout.up];
        for (i, t) in fir.taps.iter().enumerate() { sums[i % layout.up] += t.abs(); }
        let gain = sums.into_iter().fold(0.0, f64::max);
        Stage { layout, gain, spectra, forward, inverse }
    }

    fn branch(&self, p: usize, source: usize) -> &[C64] {
        let bins = self.layout.block + 1;
        &self.spectra[(p * self.layout.sources() + source) * bins..][..bins]
    }

    /// The spectra as the card wants them: bit-reversed, `k = 0` and `k = block` (both real) together in the first place,
    /// and halved, because the card leaves out the factors ½ of the two real-to-complex steps.
    // SOURCE: own | docs/dsp/graphics-card-notes.md "Why nothing has to be sorted"
    #[cfg(feature = "cuda")]
    pub fn card_spectra(&self) -> Vec<C64> {
        let n = self.layout.block;
        let bits = n.trailing_zeros();
        let mut out = Vec::with_capacity(self.layout.up * self.layout.sources() * n);
        for h in self.spectra.chunks_exact(n + 1) {
            out.push(Complex::new(h[0].re, h[n].re) * 0.5);
            out.extend((1..n).map(|r| h[crate::twiddle::reverse(r, bits)] * 0.5));
        }
        out
    }
}

/// `acc += h · x`, bin by bin.
#[inline(always)]
fn add_products(acc: &mut [C64], h: &[C64], x: &[C64]) {
    for ((a, h), x) in acc.iter_mut().zip(h).zip(x) {
        a.re = (-h.im).mul_add(x.im, h.re.mul_add(x.re, a.re));
        a.im = h.im.mul_add(x.re, h.re.mul_add(x.im, a.im));
    }
}

/// The same with the instructions of processors since 2013, two bins at a time; same bits, 2 to 3 times as fast.
// SOURCE: common | complex product with fused multiply-add, real and imaginary parts interleaved
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
fn add_products_avx(acc: &mut [C64], h: &[C64], x: &[C64]) {
    use std::arch::x86_64::*;
    let n = acc.len() & !1;
    assert!(h.len() >= acc.len() && x.len() >= acc.len());
    let flip = _mm256_setr_pd(-0.0, 0.0, -0.0, 0.0);
    for i in (0..n).step_by(2) {
        // SAFETY: i + 1 < n <= the length of all three slices, and Complex<f64> is two f64 in a row (repr(C)).
        unsafe {
            let (a, h, x) = (acc.as_mut_ptr().add(i).cast::<f64>(), h.as_ptr().add(i).cast::<f64>(), x.as_ptr().add(i).cast::<f64>());
            let (h, x) = (_mm256_loadu_pd(h), _mm256_loadu_pd(x));
            let sum = _mm256_fmadd_pd(_mm256_movedup_pd(h), x, _mm256_loadu_pd(a));
            _mm256_storeu_pd(a, _mm256_fmadd_pd(_mm256_xor_pd(_mm256_permute_pd(h, 0xf), flip), _mm256_permute_pd(x, 5), sum));
        }
    }
    add_products(&mut acc[n..], &h[n..], &x[n..]);
}

type AddProducts = fn(&mut [C64], &[C64], &[C64]);

fn fastest_add_products() -> AddProducts {
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") {
        // SAFETY: the processor has just said that it knows these instructions.
        return |acc, h, x| unsafe { add_products_avx(acc, h, x) };
    }
    |acc, h, x| add_products(acc, h, x)
}

/// Products added in a row before they go into the total; keeps the error of long sums from growing.
// SOURCE: public | measured in docs/research/dsp/10-numerics-realtime-implementation/fft-and-convolution-error.md §6
// SOURCE: own | group of 16, as on the card: docs/dsp/graphics-card-notes.md "Accuracy"
const GROUP: usize = 16;
/// Branches transformed before their outputs are interleaved: one cache line of f64.
// SOURCE: own | docs/dsp/graphics-card-notes.md "The kernels"
const TILE: usize = 8;

/// One channel of one stage.
struct StageState {
    stage: Arc<Stage>,
    /// Ring of the last `kept` blocks of input, `block · down` samples each.
    history: Vec<f64>,
    kept: usize,
    /// Blocks received since the last reset.
    received: i64,
    /// Ring of `parts` blocks of spectra, `[place][q][k]`, and the block each place holds.
    seen: Vec<C64>,
    holds: Vec<i64>,
    window: Vec<f64>,
    total: Vec<C64>,
    group: Vec<C64>,
    tile: Vec<f64>,
    scratch: Vec<C64>,
    add_products: AddProducts,
}

const NOTHING: i64 = i64::MIN;

impl StageState {
    fn new(stage: Arc<Stage>, kept: usize) -> StageState {
        let l = stage.layout;
        let bins = l.block + 1;
        StageState {
            history: vec![0.0; kept * l.block * l.down],
            kept,
            received: 0,
            seen: vec![C64::default(); l.sources() * bins],
            holds: vec![NOTHING; l.parts],
            window: vec![0.0; 2 * l.block],
            total: vec![C64::default(); bins],
            group: vec![C64::default(); bins],
            tile: vec![0.0; TILE * l.block],
            scratch: vec![C64::default(); stage.forward.get_scratch_len().max(stage.inverse.get_scratch_len())],
            add_products: fastest_add_products(),
            stage,
        }
    }

    fn restart(&mut self, block: i64) {
        self.received = block;
        self.holds.fill(NOTHING);
    }

    fn push(&mut self, input: &[f64]) {
        let size = self.stage.layout.block * self.stage.layout.down;
        for block in input.chunks_exact(size) {
            let place = self.received.rem_euclid(self.kept as i64) as usize;
            self.history[place * size..][..size].copy_from_slice(block);
            self.received += 1;
        }
    }

    /// Makes sure the spectra of input block `b` (>= 0) are there.
    fn transform_input(&mut self, b: i64) {
        let l = self.stage.layout;
        let place = (b % l.parts as i64) as usize;
        if self.holds[place] == b { return; }
        debug_assert!(b < self.received && b > self.received - self.kept as i64);
        let (n, size, bins) = (l.block, l.block * l.down, l.block + 1);
        for q in 0..l.down {
            for (half, block) in [b - 1, b].into_iter().enumerate() {
                let window = &mut self.window[half * n..][..n];
                if block < 0 { window.fill(0.0); continue; }
                let from = &self.history[block.rem_euclid(self.kept as i64) as usize * size..][..size];
                for (w, x) in window.iter_mut().zip(from[q..].iter().step_by(l.down)) { *w = *x; }
            }
            let out = &mut self.seen[(place * l.down + q) * bins..][..bins];
            self.stage.forward.process_with_scratch(&mut self.window, out, &mut self.scratch).expect("sizes match");
        }
        self.holds[place] = b;
    }

    /// Output of the blocks `first ..` into `out`.
    fn run(&mut self, first: i64, out: &mut [f64]) {
        let l = self.stage.layout;
        for (b, out) in (first..).zip(out.chunks_exact_mut(l.block * l.up)) {
            for part in (0..l.parts as i64).rev() { if b >= part { self.transform_input(b - part); } }
            for p0 in (0..l.up).step_by(TILE) {
                let branches = TILE.min(l.up - p0);
                for p in 0..branches { self.branch_output(b, p0 + p, p); }
                for (j, row) in out.chunks_exact_mut(l.up).enumerate() {
                    for (p, y) in row[p0..p0 + branches].iter_mut().enumerate() { *y = self.tile[p * l.block + j]; }
                }
            }
        }
    }

    /// Output block `b` of branch `p`, into row `row` of the tile.
    fn branch_output(&mut self, b: i64, p: usize, row: usize) {
        let l = self.stage.layout;
        let bins = l.block + 1;
        let known = l.parts.min(b as usize + 1) * l.down;            // before the start there was silence
        self.total.fill(C64::default());
        for first in (0..known).step_by(GROUP) {
            self.group.fill(C64::default());
            for s in first..known.min(first + GROUP) {
                let place = (b as usize - s / l.down) % l.parts;
                let x = &self.seen[(place * l.down + s % l.down) * bins..][..bins];
                (self.add_products)(&mut self.group, self.stage.branch(p, s), x);
            }
            for (t, g) in self.total.iter_mut().zip(&self.group) { *t += *g; }
        }
        self.total[0].im = 0.0;
        self.total[bins - 1].im = 0.0;
        self.stage.inverse.process_with_scratch(&mut self.total, &mut self.window, &mut self.scratch).expect("sizes match");
        // overlap-save: the second half is good
        self.tile[row * l.block..][..l.block].copy_from_slice(&self.window[l.block..]);
    }
}

/// One channel of a filter of one or two stages.
pub struct HostChain {
    first: StageState,
    second: Option<StageState>,
    middle: Vec<f64>,
    /// Cycles whose output of the first stage has gone into the second.
    passed_on: i64,
    /// Cycles of the first stage that fill the second one's memory.
    replay: i64,
}

impl HostChain {
    pub fn new(stages: &[Arc<Stage>]) -> HostChain {
        assert!(matches!(stages.len(), 1 | 2), "one or two stages");
        let l = stages[0].layout;
        let replay = stages.get(1).map_or(0, |s| replay_cycles(&s.layout));
        // Two cycles are kept besides, because a late card is only noticed one cycle later.
        let kept = l.parts + l.blocks_per_cycle * (replay + 2);
        let second = stages.get(1).map(|s| {
            assert_eq!(s.layout.cycle_in(), l.cycle_out(), "the second stage must take what the first one gives");
            StageState::new(s.clone(), s.layout.parts + s.layout.blocks_per_cycle)
        });
        let middle = vec![0.0; if second.is_some() { l.cycle_out() } else { 0 }];
        HostChain { first: StageState::new(stages[0].clone(), kept), second, middle, passed_on: 0, replay: replay as i64 }
    }

    /// Takes in one cycle of input.
    pub fn push(&mut self, input: &[f64]) { self.first.push(input) }

    /// Computes the output of cycle `cycle`, which must be one of the last two pushed.
    pub fn run(&mut self, cycle: i64, out: &mut [f64]) {
        let per_cycle = self.first.stage.layout.blocks_per_cycle as i64;
        let Some(second) = &mut self.second else { return self.first.run(cycle * per_cycle, out) };
        let blocks = second.stage.layout.blocks_per_cycle as i64;
        let from = if self.passed_on == cycle { cycle } else { (cycle - self.replay).max(0) };
        if self.passed_on != cycle { second.restart(from * blocks); }
        for c in from..=cycle {
            self.first.run(c * per_cycle, &mut self.middle);
            second.push(&self.middle);
        }
        second.run(cycle * blocks, out);
        self.passed_on = cycle + 1;
    }

    pub fn reset(&mut self) {
        self.first.restart(0);
        if let Some(second) = &mut self.second { second.restart(0); }
        self.passed_on = 0;
    }
}

/// Cycles until a second stage with this layout has seen all the input it remembers.
pub(crate) fn replay_cycles(second: &Layout) -> usize { second.memory_blocks().div_ceil(second.blocks_per_cycle) }
