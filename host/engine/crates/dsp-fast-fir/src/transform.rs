// SPDX-License-Identifier: MIT
//! The transform: real data in, a spectrum out, in place, in an order of its own.
//!
//! A block of `K` real samples is a polynomial. [`Transform::forward`] evaluates it at `K/2` points, those with
//! `t^(K/2) = i`; [`Transform::inverse`] goes back. Multiplying two such spectra bin by bin multiplies the
//! polynomials modulo `t^K + 1`: a convolution whose overhang comes back with its sign changed. A fast convolver
//! throws the overhang away or leaves room for it, so the sign never matters, and compared with an ordinary real
//! transform there is no separate step for real data, no special first bin and no reordering.
// SOURCE: public | C. Percival, "Rapid multiplication modulo the sum and difference of highly composite numbers", Math. Comp. 72, 2003, section 3 (right-angle convolution, after Crandall and Fagin 1994)

use crate::num::{Cx, Num, Quad, Real};
use crate::roots::Roots;
use crate::simd::simd_fn;

/// Four neighbouring complex numbers, real parts first. One cache line in double precision.
pub type Cell<T> = Cx<<T as Real>::Quad>;

/// The multipliers `s`, `s^2`, `s^3` of one butterfly.
type Twist<N> = [Cx<N>; 3];

/// Blocks up to this many cells are finished level by level; larger ones are first cut into 16.
// SOURCE: own | docs/dsp/convolver-notes.md "Tuning values"
const LEAF: usize = 128;

pub struct Transform<T: Real> {
    cells: usize,
    /// Present when the number of halvings is odd.
    halving: Option<Cx<T>>,
    /// One list per level, one entry per block of that level.
    levels: Vec<Vec<Twist<T>>>,
    /// The last level works inside the cells, on four blocks at a time.
    last: Vec<Twist<T::Quad>>,
}

/// The angle that belongs to block `node`: its binary digits in reverse, as a fraction of a turn.
/// The polynomial `t^m - e(a)` splits into `t^(m/2) - e(a/2)` and `t^(m/2) - e(a/2 + 1/2)`; numbering the halves
/// `2 node` and `2 node + 1` gives this rule at every level.
// SOURCE: common | the FFT as repeated polynomial remainders
// SOURCE: own | the numbering: docs/dsp/convolver-notes.md "The transform"
fn angle(node: usize) -> u64 {
    (node as u64).reverse_bits()
}

impl<T: Real> Transform<T> {
    /// `len` real samples; a power of two, at least 32.
    pub fn new(len: usize) -> Self {
        Self::rooted(len, 2)
    }

    /// `root` 2 starts from `t^(len/2) = i`, `root` 0 from `t^(len/2) = 1`.
    pub(crate) fn rooted(len: usize, root: usize) -> Self {
        assert!(len.is_power_of_two() && (32..=1 << 28).contains(&len), "transform length {len}");
        let roots = Roots::new();
        let get = |turn: u64| {
            let w = roots.get(turn);
            Cx { re: T::from_dd(w.re), im: T::from_dd(w.im) }
        };
        let twist = |node: usize| {
            let a = angle(node) >> 2;
            [get(a), get(a.wrapping_mul(2)), get(a.wrapping_mul(3))]
        };
        let cells = len / 8;
        let halvings = cells.trailing_zeros();
        let halving = (halvings % 2 == 1).then(|| get(angle(root) >> 1));
        let mut blocks = 1 + (halvings % 2) as usize;
        let mut levels = vec![];
        while blocks < cells {
            levels.push((0..blocks).map(|b| twist(root * blocks + b)).collect());
            blocks *= 4;
        }
        let last = (0..cells / 4)
            .map(|c| {
                let t: [Twist<T>; 4] = std::array::from_fn(|lane| twist(root * cells + 4 * c + lane));
                std::array::from_fn(|k| Cx { re: T::Quad::from_lanes(t.map(|t| t[k].re)), im: T::Quad::from_lanes(t.map(|t| t[k].im)) })
            })
            .collect();
        Transform { cells, halving, levels, last }
    }

    /// Length in real samples.
    pub fn len(&self) -> usize {
        8 * self.cells
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    /// Bytes of tables.
    pub fn bytes(&self) -> usize {
        (self.levels.iter().map(|l| l.len()).sum::<usize>() + 4 * self.last.len()) * std::mem::size_of::<Twist<T>>()
    }

    /// Data to spectrum. Real sample `j` goes in as the real part of number `j`, sample `K/2 + j` as its imaginary part.
    pub fn forward(&self, data: &mut [Cell<T>]) {
        assert_eq!(data.len(), self.cells);
        match self.halving {
            Some(w) => {
                split8::<T>(data, w, &self.levels[0]);
                for (k, d) in data.chunks_exact_mut((self.cells / 8).max(8)).enumerate() {
                    self.down(d, 1, k);
                }
            }
            None => self.down(data, 0, 0),
        }
    }

    /// Spectrum to data, multiplied by `K/2`.
    pub fn inverse(&self, data: &mut [Cell<T>]) {
        assert_eq!(data.len(), self.cells);
        match self.halving {
            Some(w) => {
                for (k, d) in data.chunks_exact_mut((self.cells / 8).max(8)).enumerate() {
                    self.up(d, 1, k);
                }
                join8::<T>(data, w, &self.levels[0]);
            }
            None => self.up(data, 0, 0),
        }
    }

    // Large blocks are cut in 16 in one sweep and the parts finished one after the other, so that all but the
    // first sweeps run inside the cache.
    // SOURCE: public | Johnson and Frigo 2008, section 3 (depth-first recursion)
    fn down(&self, data: &mut [Cell<T>], level: usize, block: usize) {
        if data.len() <= LEAF {
            return leaf_down::<T>(data, &self.levels[level..], &self.last, block);
        }
        split16::<T>(data, &self.levels[level][block], &self.levels[level + 1][4 * block..]);
        let part = data.len() / 16;
        for (k, d) in data.chunks_exact_mut(part).enumerate() {
            self.down(d, level + 2, 16 * block + k);
        }
    }

    fn up(&self, data: &mut [Cell<T>], level: usize, block: usize) {
        if data.len() <= LEAF {
            return leaf_up::<T>(data, &self.levels[level..], &self.last, block);
        }
        let part = data.len() / 16;
        for (k, d) in data.chunks_exact_mut(part).enumerate() {
            self.up(d, level + 2, 16 * block + k);
        }
        join16::<T>(data, &self.levels[level][block], &self.levels[level + 1][4 * block..]);
    }
}

/// `a0 + a1 u + a2 u^2 + a3 u^3` at `u = s, -s, is, -is`.
// SOURCE: common | radix-4 butterfly
#[inline(always)]
fn split4<N: Num>(a: [Cx<N>; 4], s: &Twist<N>) -> [Cx<N>; 4] {
    let (b1, b2, b3) = (a[1].mul(s[0]), a[2].mul(s[1]), a[3].mul(s[2]));
    let (p, m) = (a[0] + b2, a[0] - b2);
    let (q, d) = (b1 + b3, (b1 - b3).times_i());
    [p + q, p - q, m + d, m - d]
}

/// Undoes [`split4`], times 4.
#[inline(always)]
fn join4<N: Num>(c: [Cx<N>; 4], s: &Twist<N>) -> [Cx<N>; 4] {
    let (p, q) = (c[0] + c[1], c[0] - c[1]);
    let (m, d) = (c[2] + c[3], (c[3] - c[2]).times_i());
    [p + m, (q + d).mul_conj(s[0]), (p - m).mul_conj(s[1]), (q - d).mul_conj(s[2])]
}

#[inline(always)]
fn wide<T: Real>(w: Cx<T>) -> Cell<T> {
    Cx { re: T::Quad::splat(w.re), im: T::Quad::splat(w.im) }
}

#[inline(always)]
fn splat<T: Real>(t: &Twist<T>) -> Twist<T::Quad> {
    [wide::<T>(t[0]), wide::<T>(t[1]), wide::<T>(t[2])]
}

#[inline(always)]
fn transpose<T: Real>(c: [Cell<T>; 4]) -> [Cell<T>; 4] {
    let re = T::Quad::transpose([c[0].re, c[1].re, c[2].re, c[3].re]);
    let im = T::Quad::transpose([c[0].im, c[1].im, c[2].im, c[3].im]);
    [Cx { re: re[0], im: im[0] }, Cx { re: re[1], im: im[1] }, Cx { re: re[2], im: im[2] }, Cx { re: re[3], im: im[3] }]
}

/// Splits a block into `N` equal parts.
#[inline(always)]
fn parts<C, const N: usize>(data: &mut [C]) -> [&mut [C]; N] {
    let part = data.len() / N;
    let mut rest = data;
    std::array::from_fn(|_| {
        let (a, b) = std::mem::take(&mut rest).split_at_mut(part);
        rest = b;
        a
    })
}

simd_fn! {
/// One halving and one level of [`split4`] in one sweep.
fn split8<T: Real>(data: &mut [Cell<T>], halving: Cx<T>, inner: &[Twist<T>]) {
    let w = wide::<T>(halving);
    let inner = [splat::<T>(&inner[0]), splat::<T>(&inner[1])];
    let d: [&mut [Cell<T>]; 8] = parts(data);
    for g in 0..d[0].len() {
        let mut x = [[Cell::<T>::default(); 4]; 2];
        for j in 0..4 {
            let (a, b) = (d[j][g], d[4 + j][g].mul(w));
            (x[0][j], x[1][j]) = (a + b, a - b);
        }
        for k in 0..2 {
            let y = split4(x[k], &inner[k]);
            for j in 0..4 {
                d[4 * k + j][g] = y[j];
            }
        }
    }
}
}

simd_fn! {
fn join8<T: Real>(data: &mut [Cell<T>], halving: Cx<T>, inner: &[Twist<T>]) {
    let w = wide::<T>(halving);
    let inner = [splat::<T>(&inner[0]), splat::<T>(&inner[1])];
    let d: [&mut [Cell<T>]; 8] = parts(data);
    for g in 0..d[0].len() {
        let mut x = [[Cell::<T>::default(); 4]; 2];
        for k in 0..2 {
            x[k] = join4([d[4 * k][g], d[4 * k + 1][g], d[4 * k + 2][g], d[4 * k + 3][g]], &inner[k]);
        }
        for j in 0..4 {
            let (a, b) = (x[0][j], x[1][j]);
            (d[j][g], d[4 + j][g]) = (a + b, (a - b).mul_conj(w));
        }
    }
}
}

simd_fn! {
/// Two levels of [`split4`] in one sweep over memory.
fn split16<T: Real>(data: &mut [Cell<T>], outer: &Twist<T>, inner: &[Twist<T>]) {
    let outer = splat::<T>(outer);
    let inner = [splat::<T>(&inner[0]), splat::<T>(&inner[1]), splat::<T>(&inner[2]), splat::<T>(&inner[3])];
    let d: [&mut [Cell<T>]; 16] = parts(data);
    for g in 0..d[0].len() {
        let mut x = [[Cell::<T>::default(); 4]; 4];
        for j in 0..4 {
            x[j] = split4([d[j][g], d[4 + j][g], d[8 + j][g], d[12 + j][g]], &outer);
        }
        for k in 0..4 {
            let y = split4([x[0][k], x[1][k], x[2][k], x[3][k]], &inner[k]);
            for j in 0..4 {
                d[4 * k + j][g] = y[j];
            }
        }
    }
}
}

simd_fn! {
fn join16<T: Real>(data: &mut [Cell<T>], outer: &Twist<T>, inner: &[Twist<T>]) {
    let outer = splat::<T>(outer);
    let inner = [splat::<T>(&inner[0]), splat::<T>(&inner[1]), splat::<T>(&inner[2]), splat::<T>(&inner[3])];
    let d: [&mut [Cell<T>]; 16] = parts(data);
    for g in 0..d[0].len() {
        let mut x = [[Cell::<T>::default(); 4]; 4];
        for k in 0..4 {
            x[k] = join4([d[4 * k][g], d[4 * k + 1][g], d[4 * k + 2][g], d[4 * k + 3][g]], &inner[k]);
        }
        for j in 0..4 {
            let y = join4([x[0][j], x[1][j], x[2][j], x[3][j]], &outer);
            for k in 0..4 {
                d[4 * k + j][g] = y[k];
            }
        }
    }
}
}

simd_fn! {
fn leaf_down<T: Real>(data: &mut [Cell<T>], levels: &[Vec<Twist<T>>], last: &[Twist<T::Quad>], block: usize) {
    let cells = data.len();
    // Only the shortest transform, 64 samples, comes here with no level left but the one inside the cells.
    let Some((inner, levels)) = levels.split_last() else {
        for (d, t) in data.chunks_exact_mut(4).zip(last) {
            let d: &mut [Cell<T>; 4] = d.try_into().unwrap();
            *d = split4(transpose::<T>(*d), t);
        }
        return;
    };
    let mut size = cells;
    let mut first = block;
    for level in levels {
        for (d, t) in data.chunks_exact_mut(size).zip(&level[first..]) {
            let t = splat::<T>(t);
            let [a, b, c, e] = parts(d);
            for (((a, b), c), e) in a.iter_mut().zip(b).zip(c).zip(e) {
                [*a, *b, *c, *e] = split4([*a, *b, *c, *e], &t);
            }
        }
        size /= 4;
        first *= 4;
    }
    let first = block * cells / 4;
    for ((d, s), t) in data.chunks_exact_mut(4).zip(&inner[first..]).zip(&last[first..]) {
        let d: &mut [Cell<T>; 4] = d.try_into().unwrap();
        *d = split4(transpose::<T>(split4(*d, &splat::<T>(s))), t);
    }
}
}

simd_fn! {
fn leaf_up<T: Real>(data: &mut [Cell<T>], levels: &[Vec<Twist<T>>], last: &[Twist<T::Quad>], block: usize) {
    let cells = data.len();
    let Some((inner, levels)) = levels.split_last() else {
        for (d, t) in data.chunks_exact_mut(4).zip(last) {
            let d: &mut [Cell<T>; 4] = d.try_into().unwrap();
            *d = transpose::<T>(join4(*d, t));
        }
        return;
    };
    let first = block * cells / 4;
    for ((d, s), t) in data.chunks_exact_mut(4).zip(&inner[first..]).zip(&last[first..]) {
        let d: &mut [Cell<T>; 4] = d.try_into().unwrap();
        *d = join4(transpose::<T>(join4(*d, t)), &splat::<T>(s));
    }
    let mut size = 16;
    for level in levels.iter().rev() {
        let first = block * cells / size;
        for (d, t) in data.chunks_exact_mut(size).zip(&level[first..]) {
            let t = splat::<T>(t);
            let [a, b, c, e] = parts(d);
            for (((a, b), c), e) in a.iter_mut().zip(b).zip(c).zip(e) {
                [*a, *b, *c, *e] = join4([*a, *b, *c, *e], &t);
            }
        }
        size *= 4;
    }
}
}

/// Puts a block of up to `K` real samples, zeros after them, where [`Transform::forward`] wants them.
pub fn load<T: Real>(x: impl Iterator<Item = T>, data: &mut [Cell<T>]) {
    let mut x = x.fuse();
    let mut next4 = || T::Quad::from_lanes(std::array::from_fn(|_| x.next().unwrap_or_default()));
    for c in data.iter_mut() {
        c.re = next4();
    }
    for c in data.iter_mut() {
        c.im = next4();
    }
}

/// Real sample `j` of a block of data.
#[inline(always)]
pub fn sample<T: Real>(data: &[Cell<T>], j: usize) -> T {
    let (cell, lane) = (j / 4, j % 4);
    match cell.checked_sub(data.len()) {
        None => data[cell].re.lanes()[lane],
        Some(cell) => data[cell].im.lanes()[lane],
    }
}
