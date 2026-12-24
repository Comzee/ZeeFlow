// SPDX-License-Identifier: MIT
//! The ordinary real transform, bins in order, for meters, spectrograms and filter design. The convolvers do not
//! use it: they need no order.

use crate::engine::touched;
use crate::num::{Cx, Num, Quad, Real};
use crate::roots::Roots;
use crate::transform::{Cell, Transform};

/// Real transform of `len` samples to `len / 2 + 1` bins, `X[k] = sum x[j] exp(-2 pi i j k / len)`, and back.
pub struct RealFft<T: Real> {
    half: Transform<T>,
    work: Vec<Cell<T>>,
    /// `exp(-2 pi i k / len)` for the first quarter turn.
    turn: Vec<Cx<T>>,
}

fn conj<T: Num>(z: Cx<T>) -> Cx<T> {
    Cx { re: z.re, im: -z.im }
}

impl<T: Real> RealFft<T> {
    /// `len`: a power of two, at least 32.
    pub fn new(len: usize) -> Self {
        let roots = Roots::new();
        let shift = 64 - len.trailing_zeros();
        let turn = (0..=len / 4)
            .map(|k| {
                let w = roots.get((k as u64) << shift);
                Cx { re: T::from_dd(w.re), im: -T::from_dd(w.im) }
            })
            .collect();
        RealFft { half: Transform::rooted(len, 0), work: touched(len / 8), turn }
    }

    pub fn len(&self) -> usize {
        self.half.len()
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    /// Calls `f(cell, lane, k)` for the place of every bin `k` of the complex transform of half length. The
    /// transform leaves the value at `exp(2 pi i r / n)` at the place whose number is `r` with its bits reversed,
    /// and bin `k` is `r = -k`.
    // SOURCE: own | docs/dsp/convolver-notes.md "The transform"
    fn places(cells: usize, mut f: impl FnMut(usize, usize, usize)) {
        let n = 4 * cells;
        let shift = usize::BITS - n.trailing_zeros();
        for cell in 0..cells {
            for lane in 0..4 {
                let node = cell / 4 * 16 + 4 * lane + cell % 4;
                f(cell, lane, (n - (node.reverse_bits() >> shift)) % n);
            }
        }
    }

    pub fn forward(&mut self, x: &[T], bins: &mut [Cx<T>]) {
        let (len, n) = (self.len(), self.len() / 2);
        assert!(x.len() == len && bins.len() == n + 1);
        // Even samples as real parts, odd ones as imaginary parts.
        // SOURCE: common | real transform by a complex one of half length
        for (c, x) in self.work.iter_mut().zip(x.chunks_exact(8)) {
            *c = Cx { re: T::Quad::from_lanes([x[0], x[2], x[4], x[6]]), im: T::Quad::from_lanes([x[1], x[3], x[5], x[7]]) };
        }
        self.half.forward(&mut self.work);
        Self::places(n / 4, |c, l, k| bins[k] = Cx { re: self.work[c].re.lanes()[l], im: self.work[c].im.lanes()[l] });
        bins[n] = bins[0];
        let half = T::from_f64(0.5);
        for k in 0..=n / 2 {
            let (a, b) = (bins[k], conj(bins[n - k]));
            let (even, odd) = (a + b, (b - a).times_i().mul(self.turn[k]));
            let (p, q) = (even + odd, conj(even - odd));
            bins[k] = Cx { re: p.re * half, im: p.im * half };
            bins[n - k] = Cx { re: q.re * half, im: q.im * half };
        }
    }

    /// The exact inverse, with its factor `1 / len`. The imaginary parts of the first and last bin are ignored.
    /// Uses `bins` as working space.
    pub fn inverse(&mut self, bins: &mut [Cx<T>], x: &mut [T]) {
        let (len, n) = (self.len(), self.len() / 2);
        assert!(x.len() == len && bins.len() == n + 1);
        (bins[0].im, bins[n].im) = (T::default(), T::default());
        for k in 0..=n / 2 {
            let (a, b) = (bins[k], conj(bins[n - k]));
            let (even, odd) = (a + b, (a - b).mul_conj(self.turn[k]).times_i());
            (bins[k], bins[n - k]) = (even + odd, conj(even - odd));
        }
        Self::places(n / 4, |c, l, k| {
            let (mut re, mut im) = (self.work[c].re.lanes(), self.work[c].im.lanes());
            (re[l], im[l]) = (bins[k].re, bins[k].im);
            self.work[c] = Cx { re: T::Quad::from_lanes(re), im: T::Quad::from_lanes(im) };
        });
        self.half.inverse(&mut self.work);
        let scale = T::from_f64(1.0 / len as f64);
        for (c, x) in self.work.iter().zip(x.chunks_exact_mut(8)) {
            let (re, im) = (c.re.lanes(), c.im.lanes());
            for i in 0..4 {
                x[2 * i] = re[i] * scale;
                x[2 * i + 1] = im[i] * scale;
            }
        }
    }
}
