// SPDX-License-Identifier: MIT
//! The three inner loops, and the four-lane vector they are written with.
//!
//! Each loop exists once, generic over [`Four`]. A caller picks the vector type once per block with
//! [`Cpu::detect`] and runs its whole loop inside a function compiled for that type, so that nothing
//! here is ever called through a pointer.

/// Four complex numbers, real parts first. Products of these need no shuffling.
pub type Lanes = [f64; 8];

/// Which vector type this processor can run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cpu {
    Portable,
    #[cfg(target_arch = "x86_64")]
    Avx2Fma,
}

impl Cpu {
    pub fn detect() -> Cpu {
        #[cfg(target_arch = "x86_64")]
        if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") {
            return Cpu::Avx2Fma;
        }
        Cpu::Portable
    }
}

/// Four numbers that move together.
pub trait Four: Copy {
    fn load(from: &[f64; 4]) -> Self;
    fn splat(x: f64) -> Self;
    fn array(self) -> [f64; 4];
    fn add(self, other: Self) -> Self;
    /// self * b + c
    fn mul_add(self, b: Self, c: Self) -> Self;
    /// c - self * b
    fn neg_mul_add(self, b: Self, c: Self) -> Self;
}

/// For any processor; the compiler makes the best of it.
impl Four for [f64; 4] {
    #[inline(always)]
    fn load(from: &[f64; 4]) -> Self {
        *from
    }
    #[inline(always)]
    fn splat(x: f64) -> Self {
        [x; 4]
    }
    #[inline(always)]
    fn array(self) -> [f64; 4] {
        self
    }
    #[inline(always)]
    fn add(self, other: Self) -> Self {
        std::array::from_fn(|i| self[i] + other[i])
    }
    #[inline(always)]
    fn mul_add(self, b: Self, c: Self) -> Self {
        std::array::from_fn(|i| self[i] * b[i] + c[i])
    }
    #[inline(always)]
    fn neg_mul_add(self, b: Self, c: Self) -> Self {
        std::array::from_fn(|i| c[i] - self[i] * b[i])
    }
}

/// SAFETY of every block below: values of this type are only made in functions compiled for AVX2 and
/// FMA, which only run after `Cpu::detect` has found both.
#[cfg(target_arch = "x86_64")]
impl Four for std::arch::x86_64::__m256d {
    #[inline(always)]
    fn load(from: &[f64; 4]) -> Self {
        unsafe { std::arch::x86_64::_mm256_loadu_pd(from.as_ptr()) }
    }
    #[inline(always)]
    fn splat(x: f64) -> Self {
        unsafe { std::arch::x86_64::_mm256_set1_pd(x) }
    }
    #[inline(always)]
    fn array(self) -> [f64; 4] {
        unsafe { std::mem::transmute(self) }
    }
    #[inline(always)]
    fn add(self, other: Self) -> Self {
        unsafe { std::arch::x86_64::_mm256_add_pd(self, other) }
    }
    #[inline(always)]
    fn mul_add(self, b: Self, c: Self) -> Self {
        unsafe { std::arch::x86_64::_mm256_fmadd_pd(self, b, c) }
    }
    #[inline(always)]
    fn neg_mul_add(self, b: Self, c: Self) -> Self {
        unsafe { std::arch::x86_64::_mm256_fnmadd_pd(self, b, c) }
    }
}

/// Dot product. Both slices have the same length, a multiple of 4.
// SOURCE: common | several independent accumulators to hide the latency of the additions; 16 lanes also
// keep the rounding error of a long sum low
// (docs/research/dsp/10-numerics-realtime-implementation/summation-and-dot-product-error.md, section 4)
#[inline(always)]
pub fn dot<V: Four>(a: &[f64], b: &[f64]) -> f64 {
    let (a16, a4) = a.as_chunks::<16>();
    let (b16, b4) = b.as_chunks::<16>();
    let mut acc = [V::splat(0.0); 4];
    for (x, y) in a16.iter().zip(b16) {
        let (x, y) = (x.as_chunks::<4>().0, y.as_chunks::<4>().0);
        for i in 0..4 {
            acc[i] = V::load(&x[i]).mul_add(V::load(&y[i]), acc[i]);
        }
    }
    for (i, (x, y)) in a4.as_chunks::<4>().0.iter().zip(b4.as_chunks::<4>().0).enumerate() {
        acc[i] = V::load(x).mul_add(V::load(y), acc[i]);
    }
    let [p, q, r, s] = acc[0].add(acc[1]).add(acc[2].add(acc[3])).array();
    (p + q) + (r + s)
}

/// `N` groups of four neighbouring phases for one input position: sum over k of taps[k][phase] * x[k].
#[inline(always)]
pub fn tile<V: Four, const N: usize>(taps: &[[[f64; 4]; N]], x: &[f64]) -> [[f64; 4]; N] {
    let mut acc = [V::splat(0.0); N];
    for (t, &v) in taps.iter().zip(x) {
        let v = V::splat(v);
        for i in 0..N {
            acc[i] = V::load(&t[i]).mul_add(v, acc[i]);
        }
    }
    acc.map(V::array)
}

/// y += h * x, complex.
#[inline(always)]
pub fn cmac<V: Four>(y: &mut [Lanes], h: &[Lanes], x: &[Lanes]) {
    for ((y, h), x) in y.iter_mut().zip(h).zip(x) {
        let load = |z: &Lanes| {
            let four = z.as_chunks::<4>().0;
            (V::load(&four[0]), V::load(&four[1]))
        };
        let ((yr, yi), (hr, hi), (xr, xi)) = (load(y), load(h), load(x));
        let four = y.as_chunks_mut::<4>().0;
        four[0] = hi.neg_mul_add(xi, hr.mul_add(xr, yr)).array();
        four[1] = hi.mul_add(xr, hr.mul_add(xi, yi)).array();
    }
}

/// The largest and smallest magnitudes that count as signal: +240 dBFS and -2000 dBFS.
// SOURCE: own | docs/dsp/resampling.md "Garbage in"
const LOUDEST: f64 = 1e12;
const QUIETEST: f64 = 1e-100;

/// Passes audio unchanged. NaN, infinity, absurd values and denormals become 0, so that nothing
/// can spread through a transform block or slow the arithmetic down.
#[inline(always)]
pub fn clean(x: f64) -> f64 {
    if x.abs() >= QUIETEST && x.abs() <= LOUDEST { x } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The portable loops, which a machine with AVX2 never picks by itself, against plain sums, and
    /// against the vector ones where those can run.
    #[test]
    fn both_vector_types_compute_the_same() {
        let wave = |seed: usize| move |i: usize| ((i * 7919 + seed) % 1009) as f64 / 504.0 - 1.0;
        let (a, b): (Vec<f64>, Vec<f64>) = ((0..84).map(wave(1)).collect(), (0..84).map(wave(500)).collect());
        let group = |seed| -> Vec<Lanes> { (0..9).map(|g| std::array::from_fn(|i| wave(seed)(8 * g + i))).collect() };
        let taps: Vec<[[f64; 4]; 2]> = (0..10).map(|k| [std::array::from_fn(|i| wave(3)(8 * k + i)), std::array::from_fn(|i| wave(3)(8 * k + 4 + i))]).collect();

        fn all<V: Four>(a: &[f64], b: &[f64], taps: &[[[f64; 4]; 2]], h: &[Lanes], x: &[Lanes]) -> Vec<f64> {
            let mut sum = vec![[0.5; 8]; h.len()];
            cmac::<V>(&mut sum, h, x);
            let mut out = vec![dot::<V>(a, b)];
            out.extend(tile::<V, 2>(taps, b).as_flattened());
            out.extend(sum.as_flattened());
            out
        }
        let (h, x) = (group(7), group(11));
        let mut plain = vec![a.iter().zip(&b).map(|(x, y)| x * y).sum::<f64>()];
        plain.extend((0..8).map(|p| taps.iter().zip(&b).map(|(t, v)| t[p / 4][p % 4] * v).sum::<f64>()));
        for (h, x) in h.iter().zip(&x) {
            plain.extend((0..4).map(|i| 0.5 + h[i] * x[i] - h[4 + i] * x[4 + i]));
            plain.extend((0..4).map(|i| 0.5 + h[i] * x[4 + i] + h[4 + i] * x[i]));
        }
        let close = |got: &[f64]| got.len() == plain.len() && got.iter().zip(&plain).all(|(g, p)| (g - p).abs() < 1e-13);
        assert!(close(&all::<[f64; 4]>(&a, &b, &taps, &h, &x)));
        #[cfg(target_arch = "x86_64")]
        if Cpu::detect() == Cpu::Avx2Fma {
            #[target_feature(enable = "avx2,fma")]
            fn fast(a: &[f64], b: &[f64], taps: &[[[f64; 4]; 2]], h: &[Lanes], x: &[Lanes]) -> Vec<f64> {
                all::<std::arch::x86_64::__m256d>(a, b, taps, h, x)
            }
            // SAFETY: both features were just detected.
            assert!(close(&unsafe { fast(&a, &b, &taps, &h, &x) }));
        }
    }
}
