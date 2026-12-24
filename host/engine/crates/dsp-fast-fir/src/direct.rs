// SPDX-License-Identifier: MIT
//! The plain sum, for short filters, for no waiting at all, and as a reference.

use dsp_api::Fir;
use crate::engine::{clean, touched};
use crate::num::{Num, Quad, Real};
use crate::simd::simd_fn;
use std::sync::Arc;

/// Longest stretch summed without splitting.
// SOURCE: own | docs/dsp/convolver-notes.md "Tuning values"
const STRETCH: usize = 128;

/// The taps of every output phase, last tap first, zeros in front up to a multiple of 4.
pub(crate) struct Taps<T> {
    pub up: usize,
    pub down: usize,
    per_phase: usize,
    taps: Vec<T>,
}

impl<T: Real> Taps<T> {
    pub fn new(fir: &Fir) -> Self {
        let up = fir.up as usize;
        let per_phase = fir.taps.len().div_ceil(up).next_multiple_of(4);
        let tap = |i: usize| T::from_f64(fir.taps.get(i).copied().unwrap_or(0.0));
        let taps = (0..up).flat_map(|r| (0..per_phase).rev().map(move |j| r + j * up)).map(tap).collect();
        Taps { up, down: fir.down as usize, per_phase, taps }
    }

    pub fn bytes(&self) -> usize {
        std::mem::size_of_val(&self.taps[..])
    }
}

/// One running channel.
pub(crate) struct Direct<T> {
    pub filter: Arc<Taps<T>>,
    past: Vec<T>,
    filled: usize,
    /// Position of the next output after the newest input, in units of `1 / up` input samples.
    phase: usize,
}

impl<T: Real> Direct<T> {
    pub fn new(filter: Arc<Taps<T>>) -> Self {
        let n = filter.per_phase;
        let mut d = Direct { past: touched(2 * n + 1024), filter, filled: 0, phase: 0 };
        d.reset();
        d
    }

    pub fn reset(&mut self) {
        self.past.fill(T::default());
        self.filled = self.filter.per_phase - 1;
        self.phase = 0;
    }

    pub fn bytes(&self) -> usize {
        std::mem::size_of_val(&self.past[..])
    }

    /// Takes one input sample and hands each output sample it completes to `out`.
    #[inline]
    pub fn push(&mut self, x: f64, mut out: impl FnMut(f64)) {
        let f = &*self.filter;
        let n = f.per_phase;
        if self.filled == self.past.len() {
            self.past.copy_within(self.filled - (n - 1).., 0);
            self.filled = n - 1;
        }
        self.past[self.filled] = T::from_f64(clean(x));
        self.filled += 1;
        while self.phase < f.up {
            out(dot(&f.taps[self.phase * n..][..n], &self.past[self.filled - n..self.filled]).to_f64());
            self.phase += f.down;
        }
        self.phase -= f.up;
    }
}

/// Sum of products, long ones in halves: the rounding error then grows with the logarithm of the length.
// SOURCE: public | pairwise summation: Blanchard, Higham, Mary 2020, section 2.3
pub fn dot<T: Real>(a: &[T], b: &[T]) -> T {
    debug_assert_eq!(a.len(), b.len());
    if a.len() <= STRETCH {
        return stretch(a, b);
    }
    let half = (a.len() / 2).next_multiple_of(STRETCH);
    dot(&a[..half], &b[..half]) + dot(&a[half..], &b[half..])
}

simd_fn! {
fn stretch<T: Real>(a: &[T], b: &[T]) -> T {
    let load = |v: &[T]| T::Quad::from_lanes([v[0], v[1], v[2], v[3]]);
    let mut s = [T::Quad::default(); 4];
    let (a16, b16) = (a.chunks_exact(16), b.chunks_exact(16));
    let (a4, b4) = (a16.remainder().chunks_exact(4), b16.remainder().chunks_exact(4));
    let ends = a4.remainder().iter().zip(b4.remainder());
    for (a, b) in a16.zip(b16) {
        s[0] = load(&a[0..4]).mul_add(load(&b[0..4]), s[0]);
        s[1] = load(&a[4..8]).mul_add(load(&b[4..8]), s[1]);
        s[2] = load(&a[8..12]).mul_add(load(&b[8..12]), s[2]);
        s[3] = load(&a[12..16]).mul_add(load(&b[12..16]), s[3]);
    }
    for (i, (a, b)) in a4.zip(b4).enumerate() {
        s[i] = load(a).mul_add(load(b), s[i]);
    }
    let l = ((s[0] + s[1]) + (s[2] + s[3])).lanes();
    let mut t = (l[0] + l[1]) + (l[2] + l[3]);
    for (a, b) in ends {
        t = a.mul_add(*b, t);
    }
    t
}
}
