// SPDX-License-Identifier: MIT
//! `M` numbers side by side, one per search path, and the one operation that is not plain arithmetic: keeping the best `M` of `2 M` candidates.
//!
//! There is one kernel (`search.rs`), written over this trait. Plain arrays serve every machine and every width; on x86 with AVX2
//! the widths 2, 4 and 8 use vector registers. Both give the same bits: only IEEE add, subtract, multiply, compare and moves are used, never a fused multiply-add.

/// One value per path.
pub trait Lanes: Copy + Send + 'static {
    const M: usize;
    /// Which candidate each new path came from.
    type Pick: Copy + Send;
    fn splat(v: f64) -> Self;
    fn from_fn(f: impl Fn(usize) -> f64) -> Self;
    fn get(self, i: usize) -> f64;
    fn add(self, o: Self) -> Self;
    fn sub(self, o: Self) -> Self;
    fn mul(self, o: Self) -> Self;
    fn abs(self) -> Self;
    /// Of the `M` better and `M` worse children, the `M` cheapest, with their costs. New lane `i` holds the smaller of the `i`-th dearest
    /// better child and the `i`-th cheapest worse child, so the cheapest path of all always sits in lane `M - 1`.
    fn keep_best(better: Self, worse: Self) -> (Self, Self::Pick);
    /// Each new path's value, fetched from its parent.
    fn take(self, p: Self::Pick) -> Self;
    /// Each new path's output bit, as the sign of a zero: that of its parent's quantiser input, turned round for a worse child.
    fn bits(q: Self, p: Self::Pick) -> Self;
    /// This positive number with the sign of an output bit: `self * y` without the multiplication.
    fn times_bit(self, y: Self) -> Self;
    /// Parents (one bit plane of `M` bits per index bit) and, above them, the plane of output bits (1 = +1).
    fn pack(p: Self::Pick, y: Self) -> u32;
    /// Runs `job` compiled for this type's instruction set.
    ///
    /// # Safety
    /// The processor must have the instruction set this type stands for.
    unsafe fn enter(job: impl Job);
}

/// Work to be compiled for an instruction set. `run` must be marked `#[inline(always)]`: only what is inlined gets the instructions
/// (a closure would do the same job, but the compiler may decline to inline it, at a cost of a factor of thirty).
pub trait Job { fn run(self); }

/// Reads one entry of [`Lanes::pack`]: (output bit, parent) of `lane`.
#[inline(always)]
pub fn unpack(word: u32, m: usize, lane: usize) -> (u32, usize) {
    let planes = m.trailing_zeros() as usize;
    let w = word >> lane;
    let mut parent = 0;
    for j in 0..planes { parent |= ((w >> (j * m)) as usize & 1) << j; }
    (w >> (planes * m) & 1, parent)
}

/// Puts the candidate's number in the lowest bits of its cost, so that sorting costs sorts candidates and no two are equal.
/// SOURCE: own | docs/dsp/dsd-compensated-notes.md "Search" (selection by tagged costs; changes a cost by less than 2^-48 of itself)
#[inline(always)]
fn tagged(cost: f64, id: usize, m: usize) -> f64 { f64::from_bits(cost.to_bits() & !(2 * m as u64 - 1) | id as u64) }

/// Sorts ascending without a branch: comparisons in a fixed order. SOURCE: common | Batcher's networks for 2, 4 and 8 (Knuth, TAOCP vol. 3, 5.3.4)
#[inline(always)]
fn sort<const M: usize>(v: &mut [f64; M]) {
    let network: &[(usize, usize)] = match M {
        2 => &[(0, 1)],
        4 => &[(0, 1), (2, 3), (0, 2), (1, 3), (1, 2)],
        _ => &[(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (1, 2), (5, 6), (0, 4), (1, 5), (2, 6), (3, 7), (2, 4), (3, 5), (1, 2), (3, 4), (5, 6)],
    };
    for &(i, j) in network {
        let (a, b) = (v[i], v[j]);
        v[i] = if a < b { a } else { b };
        v[j] = if a < b { b } else { a };
    }
}

impl<const M: usize> Lanes for [f64; M] {
    const M: usize = M;
    type Pick = [u32; M];
    #[inline(always)] fn splat(v: f64) -> Self { [v; M] }
    #[inline(always)] fn from_fn(f: impl Fn(usize) -> f64) -> Self { std::array::from_fn(f) }
    #[inline(always)] fn get(self, i: usize) -> f64 { self[i] }
    #[inline(always)] fn add(self, o: Self) -> Self { std::array::from_fn(|i| self[i] + o[i]) }
    #[inline(always)] fn sub(self, o: Self) -> Self { std::array::from_fn(|i| self[i] - o[i]) }
    #[inline(always)] fn mul(self, o: Self) -> Self { std::array::from_fn(|i| self[i] * o[i]) }
    #[inline(always)] fn abs(self) -> Self { std::array::from_fn(|i| self[i].abs()) }
    #[inline(always)]
    fn keep_best(better: Self, worse: Self) -> (Self, Self::Pick) {
        if M == 1 { return (better, [0; M]); }
        let mut b: Self = std::array::from_fn(|i| tagged(better[i], i, M));
        let mut w: Self = std::array::from_fn(|i| tagged(worse[i], i + M, M));
        sort(&mut b);
        sort(&mut w);
        let kept: Self = std::array::from_fn(|i| if b[M - 1 - i] < w[i] { b[M - 1 - i] } else { w[i] });
        (kept, std::array::from_fn(|i| kept[i].to_bits() as u32 & (2 * M as u32 - 1)))
    }
    #[inline(always)] fn take(self, p: Self::Pick) -> Self { std::array::from_fn(|i| self[p[i] as usize & (M - 1)]) }
    #[inline(always)]
    fn bits(q: Self, p: Self::Pick) -> Self {
        std::array::from_fn(|i| if q[p[i] as usize & (M - 1)].is_sign_negative() != (p[i] as usize >= M) { -0.0 } else { 0.0 })
    }
    #[inline(always)] fn times_bit(self, y: Self) -> Self { std::array::from_fn(|i| f64::from_bits(self[i].to_bits() | y[i].to_bits())) }
    #[inline(always)]
    fn pack(p: Self::Pick, y: Self) -> u32 {
        let planes = M.trailing_zeros() as usize;
        let mut word = 0;
        for i in 0..M {
            for j in 0..planes { word |= (p[i] >> j & 1) << (j * M + i); }
            word |= (y[i].is_sign_positive() as u32) << (planes * M + i);
        }
        word
    }
    #[inline(always)] unsafe fn enter(job: impl Job) { job.run() }
}

#[cfg(target_arch = "x86_64")]
pub use avx2::{Eight, Four, Two};

/// Vector forms of widths 2, 4 and 8. Every method is `unsafe` inside for one reason only: it uses AVX2, which `enter` promises is there.
#[cfg(target_arch = "x86_64")]
#[allow(unsafe_op_in_unsafe_fn)]
mod avx2 {
    use super::{Job, Lanes};
    use std::arch::x86_64::*;

    #[target_feature(enable = "avx2")]
    unsafe fn with_avx2(job: impl Job) { job.run() }

    #[derive(Clone, Copy)]
    pub struct Two(__m128d);
    #[derive(Clone, Copy)]
    pub struct Four(__m256d);
    #[derive(Clone, Copy)]
    pub struct Eight(__m256d, __m256d);
    /// Candidate numbers, and the same as a control for `vpermps`.
    #[derive(Clone, Copy)]
    pub struct Pick4 { id: __m256i, ctl: __m256i }

    /// Sorting network for four, ascending. SOURCE: common | Batcher's merge-exchange network (Knuth, TAOCP vol. 3, 5.3.4)
    #[inline(always)]
    unsafe fn sort4(v: __m256d) -> __m256d {
        let s = _mm256_permute_pd::<0b0101>(v);
        let v = _mm256_blend_pd::<0b1010>(_mm256_min_pd(v, s), _mm256_max_pd(v, s));
        let s = _mm256_permute2f128_pd::<0x01>(v, v);
        let v = _mm256_blend_pd::<0b1100>(_mm256_min_pd(v, s), _mm256_max_pd(v, s));
        let s = _mm256_permute4x64_pd::<0b11_01_10_00>(v);
        _mm256_blend_pd::<0b0100>(_mm256_min_pd(v, s), _mm256_max_pd(v, s))
    }
    #[inline(always)] unsafe fn reverse(v: __m256d) -> __m256d { _mm256_permute4x64_pd::<0b00_01_10_11>(v) }
    /// Sorts a bitonic four, ascending.
    #[inline(always)]
    unsafe fn merge4(v: __m256d) -> __m256d {
        let s = _mm256_permute2f128_pd::<0x01>(v, v);
        let v = _mm256_blend_pd::<0b1100>(_mm256_min_pd(v, s), _mm256_max_pd(v, s));
        let s = _mm256_permute_pd::<0b0101>(v);
        _mm256_blend_pd::<0b1010>(_mm256_min_pd(v, s), _mm256_max_pd(v, s))
    }
    /// Sorts eight, ascending. SOURCE: common | bitonic merge (Batcher 1968; Knuth, TAOCP vol. 3, 5.3.4)
    #[inline(always)]
    unsafe fn sort8(a: __m256d, b: __m256d) -> (__m256d, __m256d) {
        let (a, b) = (sort4(a), reverse(sort4(b)));
        (merge4(_mm256_min_pd(a, b)), merge4(_mm256_max_pd(a, b)))
    }
    #[inline(always)]
    unsafe fn tag(cost: __m256d, first: i64, mask: i64) -> __m256d {
        let id = _mm256_setr_epi64x(first, first + 1, first + 2, first + 3);
        _mm256_castsi256_pd(_mm256_or_si256(_mm256_and_si256(_mm256_castpd_si256(cost), _mm256_set1_epi64x(!mask)), id))
    }
    #[inline(always)]
    unsafe fn pick(kept: __m256d) -> Pick4 {
        let id = _mm256_castpd_si256(kept);
        let low = _mm256_and_si256(id, _mm256_set1_epi64x(3));
        let twice = _mm256_add_epi64(low, low);
        Pick4 { id, ctl: _mm256_or_si256(twice, _mm256_or_si256(_mm256_slli_epi64::<32>(twice), _mm256_set1_epi64x(1 << 32))) }
    }
    #[inline(always)] unsafe fn fetch(v: __m256d, p: Pick4) -> __m256d { _mm256_castps_pd(_mm256_permutevar8x32_ps(_mm256_castpd_ps(v), p.ctl)) }
    /// Bit `63 - S` of every number, as a 4-bit mask.
    #[inline(always)] unsafe fn plane<const S: i32>(p: Pick4) -> u32 { _mm256_movemask_pd(_mm256_castsi256_pd(_mm256_slli_epi64::<S>(p.id))) as u32 }
    #[inline(always)]
    unsafe fn sign_of(q: __m256d, flip: __m256i) -> __m256d {
        _mm256_and_pd(_mm256_set1_pd(-0.0), _mm256_xor_pd(q, _mm256_castsi256_pd(flip)))
    }
    #[inline(always)] unsafe fn plus(y: __m256d) -> u32 { !_mm256_movemask_pd(y) as u32 & 15 }

    /// Four of eight: parents 4 to 7 live in the second register; bit 2 of the number, moved to the sign, chooses.
    #[inline(always)]
    unsafe fn fetch8(v: Eight, p: Pick4) -> __m256d { _mm256_blendv_pd(fetch(v.0, p), fetch(v.1, p), _mm256_castsi256_pd(_mm256_slli_epi64::<61>(p.id))) }
    #[inline(always)]
    unsafe fn half_word(p: Pick4, y: __m256d) -> u32 { plane::<63>(p) | plane::<62>(p) << 8 | plane::<61>(p) << 16 | plus(y) << 24 }

    impl Lanes for Two {
        const M: usize = 2;
        type Pick = __m128i;
        #[inline(always)] fn splat(v: f64) -> Self { unsafe { Two(_mm_set1_pd(v)) } }
        #[inline(always)] fn from_fn(f: impl Fn(usize) -> f64) -> Self { unsafe { Two(_mm_setr_pd(f(0), f(1))) } }
        #[inline(always)] fn get(self, i: usize) -> f64 { let mut o = [0.0; 2]; unsafe { _mm_storeu_pd(o.as_mut_ptr(), self.0) }; o[i] }
        #[inline(always)] fn add(self, o: Self) -> Self { unsafe { Two(_mm_add_pd(self.0, o.0)) } }
        #[inline(always)] fn sub(self, o: Self) -> Self { unsafe { Two(_mm_sub_pd(self.0, o.0)) } }
        #[inline(always)] fn mul(self, o: Self) -> Self { unsafe { Two(_mm_mul_pd(self.0, o.0)) } }
        #[inline(always)] fn abs(self) -> Self { unsafe { Two(_mm_andnot_pd(_mm_set1_pd(-0.0), self.0)) } }
        #[inline(always)]
        fn keep_best(better: Self, worse: Self) -> (Self, __m128i) {
            unsafe {
                let clear = _mm_castsi128_pd(_mm_set1_epi64x(!3));
                let b = _mm_or_pd(_mm_and_pd(better.0, clear), _mm_castsi128_pd(_mm_set_epi64x(1, 0)));
                let w = _mm_or_pd(_mm_and_pd(worse.0, clear), _mm_castsi128_pd(_mm_set_epi64x(3, 2)));
                let (bs, ws) = (_mm_permute_pd::<1>(b), _mm_permute_pd::<1>(w));
                let falling = _mm_unpacklo_pd(_mm_max_pd(b, bs), _mm_min_pd(b, bs));
                let rising = _mm_unpacklo_pd(_mm_min_pd(w, ws), _mm_max_pd(w, ws));
                let kept = _mm_min_pd(falling, rising);
                (Two(kept), _mm_castpd_si128(kept))
            }
        }
        // `vpermilpd` reads bit 1 of its control; the parent is bit 0 of the number
        #[inline(always)] fn take(self, p: __m128i) -> Self { unsafe { Two(_mm_permutevar_pd(self.0, _mm_add_epi64(p, p))) } }
        #[inline(always)]
        fn bits(q: Self, p: __m128i) -> Self { unsafe { Two(_mm_and_pd(_mm_set1_pd(-0.0), _mm_xor_pd(q.take(p).0, _mm_castsi128_pd(_mm_slli_epi64::<62>(p))))) } }
        #[inline(always)] fn times_bit(self, y: Self) -> Self { unsafe { Two(_mm_or_pd(self.0, y.0)) } }
        #[inline(always)]
        fn pack(p: __m128i, y: Self) -> u32 {
            unsafe { _mm_movemask_pd(_mm_castsi128_pd(_mm_slli_epi64::<63>(p))) as u32 | (!_mm_movemask_pd(y.0) as u32 & 3) << 2 }
        }
        #[inline(always)] unsafe fn enter(job: impl Job) { with_avx2(job) }
    }

    impl Lanes for Four {
        const M: usize = 4;
        type Pick = Pick4;
        #[inline(always)] fn splat(v: f64) -> Self { unsafe { Four(_mm256_set1_pd(v)) } }
        #[inline(always)] fn from_fn(f: impl Fn(usize) -> f64) -> Self { unsafe { Four(_mm256_setr_pd(f(0), f(1), f(2), f(3))) } }
        #[inline(always)] fn get(self, i: usize) -> f64 { let mut o = [0.0; 4]; unsafe { _mm256_storeu_pd(o.as_mut_ptr(), self.0) }; o[i] }
        #[inline(always)] fn add(self, o: Self) -> Self { unsafe { Four(_mm256_add_pd(self.0, o.0)) } }
        #[inline(always)] fn sub(self, o: Self) -> Self { unsafe { Four(_mm256_sub_pd(self.0, o.0)) } }
        #[inline(always)] fn mul(self, o: Self) -> Self { unsafe { Four(_mm256_mul_pd(self.0, o.0)) } }
        #[inline(always)] fn abs(self) -> Self { unsafe { Four(_mm256_andnot_pd(_mm256_set1_pd(-0.0), self.0)) } }
        #[inline(always)]
        fn keep_best(better: Self, worse: Self) -> (Self, Pick4) {
            unsafe {
                let kept = _mm256_min_pd(reverse(sort4(tag(better.0, 0, 7))), sort4(tag(worse.0, 4, 7)));
                (Four(kept), pick(kept))
            }
        }
        #[inline(always)] fn take(self, p: Pick4) -> Self { unsafe { Four(fetch(self.0, p)) } }
        #[inline(always)] fn bits(q: Self, p: Pick4) -> Self { unsafe { Four(sign_of(fetch(q.0, p), _mm256_slli_epi64::<61>(p.id))) } }
        #[inline(always)] fn times_bit(self, y: Self) -> Self { unsafe { Four(_mm256_or_pd(self.0, y.0)) } }
        #[inline(always)] fn pack(p: Pick4, y: Self) -> u32 { unsafe { plane::<63>(p) | plane::<62>(p) << 4 | plus(y.0) << 8 } }
        #[inline(always)] unsafe fn enter(job: impl Job) { with_avx2(job) }
    }

    impl Lanes for Eight {
        const M: usize = 8;
        type Pick = (Pick4, Pick4);
        #[inline(always)] fn splat(v: f64) -> Self { unsafe { let v = _mm256_set1_pd(v); Eight(v, v) } }
        #[inline(always)] fn from_fn(f: impl Fn(usize) -> f64) -> Self { unsafe { Eight(_mm256_setr_pd(f(0), f(1), f(2), f(3)), _mm256_setr_pd(f(4), f(5), f(6), f(7))) } }
        #[inline(always)] fn get(self, i: usize) -> f64 { if i < 4 { Four(self.0).get(i) } else { Four(self.1).get(i - 4) } }
        #[inline(always)] fn add(self, o: Self) -> Self { unsafe { Eight(_mm256_add_pd(self.0, o.0), _mm256_add_pd(self.1, o.1)) } }
        #[inline(always)] fn sub(self, o: Self) -> Self { unsafe { Eight(_mm256_sub_pd(self.0, o.0), _mm256_sub_pd(self.1, o.1)) } }
        #[inline(always)] fn mul(self, o: Self) -> Self { unsafe { Eight(_mm256_mul_pd(self.0, o.0), _mm256_mul_pd(self.1, o.1)) } }
        #[inline(always)] fn abs(self) -> Self { Eight(Four(self.0).abs().0, Four(self.1).abs().0) }
        #[inline(always)]
        fn keep_best(better: Self, worse: Self) -> (Self, Self::Pick) {
            unsafe {
                let (b0, b1) = sort8(tag(better.0, 0, 15), tag(better.1, 4, 15));
                let (w0, w1) = sort8(tag(worse.0, 8, 15), tag(worse.1, 12, 15));
                let (k0, k1) = (_mm256_min_pd(reverse(b1), w0), _mm256_min_pd(reverse(b0), w1));
                (Eight(k0, k1), (pick(k0), pick(k1)))
            }
        }
        #[inline(always)]
        fn take(self, p: Self::Pick) -> Self {
            unsafe { Eight(fetch8(self, p.0), fetch8(self, p.1)) }
        }
        #[inline(always)]
        fn bits(q: Self, p: Self::Pick) -> Self {
            let q = q.take(p);
            unsafe { Eight(sign_of(q.0, _mm256_slli_epi64::<60>(p.0.id)), sign_of(q.1, _mm256_slli_epi64::<60>(p.1.id))) }
        }
        #[inline(always)] fn times_bit(self, y: Self) -> Self { unsafe { Eight(_mm256_or_pd(self.0, y.0), _mm256_or_pd(self.1, y.1)) } }
        #[inline(always)]
        fn pack(p: Self::Pick, y: Self) -> u32 {
            unsafe { half_word(p.0, y.0) | half_word(p.1, y.1) << 4 }
        }
        #[inline(always)] unsafe fn enter(job: impl Job) { with_avx2(job) }
    }
}
