// SPDX-License-Identifier: MIT
//! Numbers the transforms work on: `f64`, the double-double [`Dd`], and four of either side by side.
//!
//! Every algorithm in this crate is written once, over these traits. `f64` uses only IEEE 754 additions,
//! multiplications and fused multiply-adds in a fixed order, so the result has the same bits on every machine.

use std::ops::{Add, Mul, Neg, Sub};

/// Plain arithmetic.
pub trait Num: Copy + Default + Send + Sync + 'static + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Neg<Output = Self> {
    /// `self * m + a`, rounded once where the type can.
    fn mul_add(self, m: Self, a: Self) -> Self;
}

/// Four numbers handled together. A "lane" is one of the four.
pub trait Quad: Num {
    type One: Num;
    fn from_lanes(v: [Self::One; 4]) -> Self;
    fn lanes(self) -> [Self::One; 4];
    #[inline(always)]
    fn splat(x: Self::One) -> Self {
        Self::from_lanes([x; 4])
    }
    /// Rows become columns.
    fn transpose(rows: [Self; 4]) -> [Self; 4];
}

/// A precision the engine can run in.
pub trait Real: Num {
    type Quad: Quad<One = Self>;
    const NAME: &'static str;
    fn from_f64(x: f64) -> Self;
    fn from_dd(x: Dd<f64>) -> Self;
    fn to_f64(self) -> f64;
    /// Four numbers to the nearest doubles.
    fn round(q: Self::Quad) -> F4;
}

impl Num for f64 {
    #[inline(always)]
    fn mul_add(self, m: Self, a: Self) -> Self {
        f64::mul_add(self, m, a)
    }
}

impl Real for f64 {
    type Quad = F4;
    const NAME: &'static str = "double";
    #[inline(always)]
    fn from_f64(x: f64) -> Self {
        x
    }
    #[inline(always)]
    fn from_dd(x: Dd<f64>) -> Self {
        x.hi
    }
    #[inline(always)]
    fn to_f64(self) -> f64 {
        self
    }
    #[inline(always)]
    fn round(q: F4) -> F4 {
        q
    }
}

/// Four `f64`. Written lane by lane; the compiler turns it into vector instructions.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C, align(32))]
pub struct F4(pub [f64; 4]);

macro_rules! lanewise {
    ($($op:ident $f:ident $t:tt)*) => {$(
        impl $op for F4 {
            type Output = F4;
            #[inline(always)]
            fn $f(self, b: F4) -> F4 {
                let (a, b) = (self.0, b.0);
                F4([a[0] $t b[0], a[1] $t b[1], a[2] $t b[2], a[3] $t b[3]])
            }
        }
    )*};
}
lanewise!(Add add + Sub sub - Mul mul *);

impl Neg for F4 {
    type Output = F4;
    #[inline(always)]
    fn neg(self) -> F4 {
        let a = self.0;
        F4([-a[0], -a[1], -a[2], -a[3]])
    }
}

impl Num for F4 {
    #[inline(always)]
    fn mul_add(self, m: F4, a: F4) -> F4 {
        let (x, m, a) = (self.0, m.0, a.0);
        F4([x[0].mul_add(m[0], a[0]), x[1].mul_add(m[1], a[1]), x[2].mul_add(m[2], a[2]), x[3].mul_add(m[3], a[3])])
    }
}

impl Quad for F4 {
    type One = f64;
    #[inline(always)]
    fn from_lanes(v: [f64; 4]) -> F4 {
        F4(v)
    }
    #[inline(always)]
    fn lanes(self) -> [f64; 4] {
        self.0
    }
    #[inline(always)]
    fn transpose([a, b, c, d]: [F4; 4]) -> [F4; 4] {
        let (a, b, c, d) = (a.0, b.0, c.0, d.0);
        [F4([a[0], b[0], c[0], d[0]]), F4([a[1], b[1], c[1], d[1]]), F4([a[2], b[2], c[2], d[2]]), F4([a[3], b[3], c[3], d[3]])]
    }
}

/// Double-double: an unevaluated sum of two doubles, about 106 bits.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dd<F> {
    pub hi: F,
    pub lo: F,
}

/// `a + b` exactly, as rounded sum and error.
// SOURCE: public | Joldes, Muller, Popescu, "Tight and rigorous error bounds for basic building blocks of double-word arithmetic", ACM TOMS 44(2), 2017, Algorithm 2 (2Sum: Knuth, Moller)
#[inline(always)]
fn two_sum<F: Num>(a: F, b: F) -> Dd<F> {
    let s = a + b;
    let t = s - a;
    Dd { hi: s, lo: (a - (s - t)) + (b - t) }
}

/// The same when `|a| >= |b|`.
// SOURCE: public | Joldes, Muller, Popescu 2017, Algorithm 1 (Fast2Sum: Dekker 1971)
#[inline(always)]
fn quick_two_sum<F: Num>(a: F, b: F) -> Dd<F> {
    let s = a + b;
    Dd { hi: s, lo: b - (s - a) }
}

impl<F: Num> Add for Dd<F> {
    type Output = Self;
    // The short addition. Its error is small against |x| + |y|, not against the sum. A transform's error is
    // measured against the energy of the block, so nothing better is needed.
    // SOURCE: public | Joldes, Muller, Popescu 2017, Algorithm 5 (SloppyDWPlusDW)
    #[inline(always)]
    fn add(self, y: Self) -> Self {
        let s = two_sum(self.hi, y.hi);
        quick_two_sum(s.hi, s.lo + (self.lo + y.lo))
    }
}

impl<F: Num> Neg for Dd<F> {
    type Output = Self;
    #[inline(always)]
    fn neg(self) -> Self {
        Dd { hi: -self.hi, lo: -self.lo }
    }
}

impl<F: Num> Sub for Dd<F> {
    type Output = Self;
    #[inline(always)]
    fn sub(self, y: Self) -> Self {
        self + -y
    }
}

impl<F: Num> Mul for Dd<F> {
    type Output = Self;
    // SOURCE: public | Joldes, Muller, Popescu 2017, Algorithm 11 (DWTimesDW2, with fused multiply-add)
    #[inline(always)]
    fn mul(self, y: Self) -> Self {
        let p = self.hi * y.hi;
        let e = self.hi.mul_add(y.hi, -p);
        let cross = self.lo.mul_add(y.hi, self.hi * y.lo);
        quick_two_sum(p, e + cross)
    }
}

impl<F: Num> Num for Dd<F> {
    #[inline(always)]
    fn mul_add(self, m: Self, a: Self) -> Self {
        self * m + a
    }
}

impl Real for Dd<f64> {
    type Quad = Dd<F4>;
    const NAME: &'static str = "double-double";
    #[inline(always)]
    fn from_f64(x: f64) -> Self {
        Dd { hi: x, lo: 0.0 }
    }
    #[inline(always)]
    fn from_dd(x: Dd<f64>) -> Self {
        x
    }
    #[inline(always)]
    fn to_f64(self) -> f64 {
        self.hi + self.lo
    }
    #[inline(always)]
    fn round(q: Dd<F4>) -> F4 {
        q.hi + q.lo
    }
}

impl Quad for Dd<F4> {
    type One = Dd<f64>;
    #[inline(always)]
    fn from_lanes(v: [Dd<f64>; 4]) -> Self {
        Dd { hi: F4([v[0].hi, v[1].hi, v[2].hi, v[3].hi]), lo: F4([v[0].lo, v[1].lo, v[2].lo, v[3].lo]) }
    }
    #[inline(always)]
    fn lanes(self) -> [Dd<f64>; 4] {
        std::array::from_fn(|i| Dd { hi: self.hi.0[i], lo: self.lo.0[i] })
    }
    #[inline(always)]
    fn transpose(m: [Self; 4]) -> [Self; 4] {
        let hi = F4::transpose([m[0].hi, m[1].hi, m[2].hi, m[3].hi]);
        let lo = F4::transpose([m[0].lo, m[1].lo, m[2].lo, m[3].lo]);
        [Dd { hi: hi[0], lo: lo[0] }, Dd { hi: hi[1], lo: lo[1] }, Dd { hi: hi[2], lo: lo[2] }, Dd { hi: hi[3], lo: lo[3] }]
    }
}

/// A complex number over any [`Num`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Cx<N> {
    pub re: N,
    pub im: N,
}

impl<N: Num> Cx<N> {
    #[inline(always)]
    pub fn mul(self, w: Self) -> Self {
        Cx { re: self.re.mul_add(w.re, -(self.im * w.im)), im: self.re.mul_add(w.im, self.im * w.re) }
    }
    /// `self * conj(w)`.
    #[inline(always)]
    pub fn mul_conj(self, w: Self) -> Self {
        Cx { re: self.re.mul_add(w.re, self.im * w.im), im: self.im.mul_add(w.re, -(self.re * w.im)) }
    }
    /// `self * i`.
    #[inline(always)]
    pub fn times_i(self) -> Self {
        Cx { re: -self.im, im: self.re }
    }
}

impl<N: Num> Add for Cx<N> {
    type Output = Self;
    #[inline(always)]
    fn add(self, b: Self) -> Self {
        Cx { re: self.re + b.re, im: self.im + b.im }
    }
}

impl<N: Num> Sub for Cx<N> {
    type Output = Self;
    #[inline(always)]
    fn sub(self, b: Self) -> Self {
        Cx { re: self.re - b.re, im: self.im - b.im }
    }
}
