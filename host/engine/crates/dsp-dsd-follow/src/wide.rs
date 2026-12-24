// SPDX-License-Identifier: MIT
//! Eight numbers handled at once: plain arrays on any machine, two AVX registers where there are any.
use crate::chain::{BLOCK, Vec8};

pub trait Wide: Copy {
    fn load(a: &Vec8) -> Self;
    fn store(self) -> Vec8;
    fn plus(self, b: Self) -> Self;
    fn minus(self, b: Self) -> Self;
    fn times(self, b: Self) -> Self;
    /// `self + a · by`
    fn plus_scaled(self, a: &Vec8, by: f64) -> Self;
    /// NaN becomes 0, the rest is held within ±`limit`.
    fn cleaned(self, limit: f64) -> Self;
    /// The largest magnitude.
    fn peak(self) -> f64;
    /// Each number within ± its limit, and whether any had to be changed.
    fn held(self, limit: &Vec8) -> (Self, bool);
    /// Eight one-bit decisions in turn. `self` is the quantiser input before any of them; the output y = ±1 of sample i
    /// takes `later[i][j] · y` from sample j. Returns the bits, first sample highest.
    fn decide(self, later: &[Vec8; BLOCK - 1]) -> usize;
}

impl Wide for Vec8 {
    #[inline(always)]
    fn load(a: &Vec8) -> Self { *a }
    #[inline(always)]
    fn store(self) -> Vec8 { self }
    #[inline(always)]
    fn plus(self, b: Self) -> Self { std::array::from_fn(|i| self[i] + b[i]) }
    #[inline(always)]
    fn minus(self, b: Self) -> Self { std::array::from_fn(|i| self[i] - b[i]) }
    #[inline(always)]
    fn times(self, b: Self) -> Self { std::array::from_fn(|i| self[i] * b[i]) }
    #[inline(always)]
    fn plus_scaled(self, a: &Vec8, by: f64) -> Self { std::array::from_fn(|i| self[i] + a[i] * by) }
    #[inline(always)]
    fn cleaned(self, limit: f64) -> Self { self.map(|x| if x.is_nan() { 0.0 } else { x.clamp(-limit, limit) }) }
    #[inline(always)]
    fn peak(self) -> f64 { self.iter().fold(0.0, |m, x| x.abs().max(m)) }
    #[inline(always)]
    fn held(self, limit: &Vec8) -> (Self, bool) {
        let held: Vec8 = std::array::from_fn(|i| self[i].min(limit[i]).max(-limit[i]));
        (held, held != self)
    }
    #[inline(always)]
    fn decide(mut self, later: &[Vec8; BLOCK - 1]) -> usize {
        for i in 0..BLOCK - 1 { let y = 1f64.copysign(self[i]); for j in i + 1..BLOCK { self[j] -= later[i][j] * y; } }
        self.iter().fold(0, |bits, v| bits << 1 | v.is_sign_positive() as usize)
    }
}

/// Only for code that runs after a check for AVX2 and FMA.
#[cfg(target_arch = "x86_64")]
pub use avx::Avx;

#[cfg(target_arch = "x86_64")]
mod avx {
    use super::{BLOCK, Vec8, Wide};
    use std::arch::x86_64::*;

    #[derive(Clone, Copy)]
    pub struct Avx(__m256d, __m256d);

    // SAFETY, for all of these: the one user of `Avx` is a function compiled for AVX2 and FMA and called after a check for them.
    impl Wide for Avx {
        #[inline(always)]
        fn load(a: &Vec8) -> Self { unsafe { Avx(_mm256_loadu_pd(a.as_ptr()), _mm256_loadu_pd(a.as_ptr().add(4))) } }
        #[inline(always)]
        fn store(self) -> Vec8 {
            let mut a = [0.0; 8];
            unsafe { _mm256_storeu_pd(a.as_mut_ptr(), self.0); _mm256_storeu_pd(a.as_mut_ptr().add(4), self.1); }
            a
        }
        #[inline(always)]
        fn plus(self, b: Self) -> Self { unsafe { Avx(_mm256_add_pd(self.0, b.0), _mm256_add_pd(self.1, b.1)) } }
        #[inline(always)]
        fn minus(self, b: Self) -> Self { unsafe { Avx(_mm256_sub_pd(self.0, b.0), _mm256_sub_pd(self.1, b.1)) } }
        #[inline(always)]
        fn times(self, b: Self) -> Self { unsafe { Avx(_mm256_mul_pd(self.0, b.0), _mm256_mul_pd(self.1, b.1)) } }
        #[inline(always)]
        fn plus_scaled(self, a: &Vec8, by: f64) -> Self {
            unsafe { let (a, by) = (Self::load(a), _mm256_set1_pd(by)); Avx(_mm256_fmadd_pd(a.0, by, self.0), _mm256_fmadd_pd(a.1, by, self.1)) }
        }
        #[inline(always)]
        fn cleaned(self, limit: f64) -> Self {
            unsafe {
                let (l, m) = (_mm256_set1_pd(limit), _mm256_set1_pd(-limit));
                let a = _mm256_and_pd(self.0, _mm256_cmp_pd::<_CMP_ORD_Q>(self.0, self.0));
                let b = _mm256_and_pd(self.1, _mm256_cmp_pd::<_CMP_ORD_Q>(self.1, self.1));
                Avx(_mm256_max_pd(_mm256_min_pd(a, l), m), _mm256_max_pd(_mm256_min_pd(b, l), m))
            }
        }
        #[inline(always)]
        fn peak(self) -> f64 {
            unsafe {
                let sign = _mm256_set1_pd(-0.0);
                let m = _mm256_max_pd(_mm256_andnot_pd(sign, self.0), _mm256_andnot_pd(sign, self.1));
                let m = _mm_max_pd(_mm256_castpd256_pd128(m), _mm256_extractf128_pd::<1>(m));
                _mm_cvtsd_f64(_mm_max_sd(m, _mm_unpackhi_pd(m, m)))
            }
        }
        #[inline(always)]
        fn held(self, limit: &Vec8) -> (Self, bool) {
            unsafe {
                let (l, sign) = (Self::load(limit), _mm256_set1_pd(-0.0));
                let a = _mm256_max_pd(_mm256_min_pd(self.0, l.0), _mm256_xor_pd(l.0, sign));
                let b = _mm256_max_pd(_mm256_min_pd(self.1, l.1), _mm256_xor_pd(l.1, sign));
                let changed = _mm256_or_pd(_mm256_cmp_pd::<_CMP_NEQ_UQ>(a, self.0), _mm256_cmp_pd::<_CMP_NEQ_UQ>(b, self.1));
                (Avx(a, b), _mm256_movemask_pd(changed) != 0)
            }
        }
        #[inline(always)]
        fn decide(self, later: &[Vec8; BLOCK - 1]) -> usize {
            // one number to a register, so that a decision reaches the next one in and, xor and subtract
            unsafe {
                let (start, sign) = (self.store(), _mm_set1_pd(-0.0));
                let mut v = [_mm_setzero_pd(); BLOCK];
                for j in 0..BLOCK { v[j] = _mm_load_sd(&start[j]); }
                for i in 0..BLOCK - 1 {
                    let y = _mm_and_pd(v[i], sign);
                    for j in i + 1..BLOCK { v[j] = _mm_sub_sd(v[j], _mm_xor_pd(_mm_load_sd(&later[i][j]), y)); }
                }
                let mut negative = 0;
                for i in 0..BLOCK / 2 { negative |= _mm_movemask_pd(_mm_unpacklo_pd(v[2 * i + 1], v[2 * i])) << (6 - 2 * i); }
                (negative ^ 0xFF) as usize
            }
        }
    }
}

#[cfg(all(test, target_arch = "x86_64"))]
mod tests {
    use super::*;

    /// Every operation of the AVX form against the plain one. Only `plus_scaled` may differ, in its last digit: it rounds once, not twice.
    #[test]
    fn both_forms_do_the_same() {
        if !(is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma")) { return; }
        let mut s = 1u64;
        let mut number = |size: f64| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; size * ((s >> 11) as f64 / (1u64 << 52) as f64 - 1.0) };
        for round in 0..10_000 {
            let (mut a, b): (Vec8, Vec8) = (std::array::from_fn(|_| number(2.0)), std::array::from_fn(|_| number(2.0)));
            let limit: Vec8 = std::array::from_fn(|i| if i == 0 { f64::INFINITY } else { 1.0 + number(1.0) });
            let later: [Vec8; BLOCK - 1] = std::array::from_fn(|_| std::array::from_fn(|_| number(1.0)));
            let (x, y) = (Avx::load(&a), Avx::load(&b));
            assert_eq!(x.plus(y).store(), a.plus(b));
            assert_eq!(x.minus(y).store(), a.minus(b));
            assert_eq!(x.peak(), a.peak());
            assert_eq!((x.held(&limit).0.store(), x.held(&limit).1), a.held(&limit));
            assert_eq!(x.decide(&later), a.decide(&later));
            for (p, q) in x.plus_scaled(&b, 0.3).store().iter().zip(a.plus_scaled(&b, 0.3)) { assert!((p - q).abs() < 1e-15); }
            a[round % 8] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.0][round % 4];
            assert_eq!(Avx::load(&a).cleaned(0.7).store(), a.cleaned(0.7));
        }
    }
}
