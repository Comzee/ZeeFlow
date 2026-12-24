// SPDX-License-Identifier: MIT
//! The random sources. A dither value is in steps of the output word.

/// Stream of dither values.
pub trait Dither: Copy + Send {
    fn next(&mut self) -> f64;
}

/// xoshiro256++: 256 bits of state, period 2^256 - 1.
// SOURCE: public | D. Blackman, S. Vigna, "Scrambled Linear Pseudorandom Number Generators", ACM TOMS, 2021, arXiv:1805.01407, Fig. 4 with
//         A = 17, B = 45, R = 23, https://arxiv.org/abs/1805.01407. Own code from the printed recurrence.
#[derive(Clone, Copy, Debug)]
pub struct Xoshiro([u64; 4]);

impl Xoshiro {
    /// Streams of one seed are 2^128 values apart, so channels never share a stretch of it.
    pub fn new(seed: u64, channel: u32) -> Self {
        // SOURCE: public | G. L. Steele, D. Lea, C. H. Flood, "Fast Splittable Pseudorandom Number Generators", OOPSLA 2014: SplitMix64,
        //         the finaliser with David Stafford's constants. Filling the state with it is the advice of Blackman and Vigna 2021,
        //         end of section 5
        let mut counter = seed;
        let mut random = Xoshiro([0; 4].map(|_: u64| {
            counter = counter.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let z = (counter ^ (counter >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        }));
        for _ in 0..channel {
            random.jump();
        }
        random
    }

    pub fn next(&mut self) -> u64 {
        let s = &mut self.0;
        let result = s[0].wrapping_add(s[3]).rotate_left(23).wrapping_add(s[0]);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        result
    }

    /// Skips 2^128 values.
    // SOURCE: public | the jump polynomial of Blackman and Vigna's xoshiro256++, https://prng.di.unimi.it/xoshiro256plusplus.c (public domain);
    //         recomputed from the recurrence, without it, by design/generator.py
    pub(crate) fn jump(&mut self) {
        const JUMP: [u64; 4] = [0x180e_c6d3_3cfd_0aba, 0xd5a6_1266_f0c9_392c, 0xa958_2618_e03f_c9aa, 0x39ab_dc45_29b1_661c];
        let mut sum = [0; 4];
        for bit in 0..256 {
            if JUMP[bit / 64] >> (bit % 64) & 1 == 1 {
                for (a, b) in sum.iter_mut().zip(self.0) {
                    *a ^= b;
                }
            }
            self.next();
        }
        self.0 = sum;
    }

    /// Uniform from -1/2 to 1/2.
    fn uniform(&mut self) -> f64 {
        const SCALE: f64 = 1.0 / (1u128 << 64) as f64;
        self.next() as i64 as f64 * SCALE
    }

    /// Triangular from -1 to 1: the difference of two uniform values, the halves of one random word.
    // SOURCE: own | dither on a grid of g steps leaves a bias of at most g/2, here 2^-33 step
    fn triangular(&mut self) -> f64 {
        const SCALE: f64 = 1.0 / (1u64 << 32) as f64;
        let word = self.next();
        ((word >> 32) as i64 - (word & 0xffff_ffff) as i64) as f64 * SCALE
    }
}

/// No dither.
#[derive(Clone, Copy)]
pub struct Nothing;
impl Dither for Nothing {
    #[inline(always)]
    fn next(&mut self) -> f64 {
        0.0
    }
}

/// Rectangular, 1 step wide: the least width that removes distortion.
// SOURCE: public | Lipshitz, Wannamaker, Vanderkooy 1992 (see design.rs): rectangular dither of 1 step
#[derive(Clone, Copy)]
pub struct Rect(pub Xoshiro);
impl Dither for Rect {
    #[inline(always)]
    fn next(&mut self) -> f64 {
        self.0.uniform()
    }
}

/// Triangular, 2 steps wide: the quietest dither that leaves neither distortion nor noise modulation.
// SOURCE: public | Wannamaker 1997 (see lib.rs), Theorem 4.11
#[derive(Clone, Copy)]
pub struct Tri(pub Xoshiro);
impl Dither for Tri {
    #[inline(always)]
    fn next(&mut self) -> f64 {
        self.0.triangular()
    }
}

/// Triangular plus the sum of 64 coin tosses, which rounds the triangle into a bell of sigma = 1/2 step.
/// Unlike a true Gaussian it keeps both exact properties of the triangle, and it takes the same time for every sample.
// SOURCE: own | docs/dsp/dither.md "The dithers" and design/dithers.py
// SOURCE: public | S. P. Lipshitz, J. Vanderkooy, "Pulse-Code Modulation: An Overview", JAES 52(3), 2004, p. 210: Gaussian dither of
//         sigma = 1/2 step, 1.25 dB noisier than triangular dither (as passed on in
//         docs/research/dsp/06-dither-noise-shaping/quantisation-and-dither-theory.md section 5)
#[derive(Clone, Copy)]
pub struct Bell(pub Xoshiro);
impl Dither for Bell {
    #[inline(always)]
    fn next(&mut self) -> f64 {
        // The number of ones in 64 bits has variance 16. This scale makes that 1/12, which with the triangle's 1/6 gives 1/4.
        const COIN: f64 = 0.072_168_783_648_703_22; // 1 / sqrt(192)
        let ones = self.0.next().count_ones() as i32 - 32;
        ones as f64 * COIN + self.0.triangular()
    }
}

/// A true Gaussian, sigma = 0.65 step. A Gaussian never reaches the two exact properties; this width leaves a mean error of at most
/// 0.00008 step and lets the noise power swing by 0.007 dB.
// SOURCE: own | the sweep in design/dithers.py: the smallest sigma in steps of 0.05 that keeps the mean within
//         0.0001 step and the noise power within 0.01 dB
#[derive(Clone, Copy)]
pub struct Gaussian(pub Xoshiro);
impl Dither for Gaussian {
    #[inline(always)]
    fn next(&mut self) -> f64 {
        const SIGMA: f64 = 0.65;
        // SOURCE: common | Box-Muller transform, one of the two values, so that every sample costs the same
        let mut open = || ((self.0.next() >> 12) as f64 + 0.5) / (1u64 << 52) as f64; // never 0
        let radius = (-2.0 * open().ln()).sqrt();
        SIGMA * radius * (std::f64::consts::TAU * open()).cos()
    }
}

/// The difference of successive rectangular values: triangular like `Tri`, but with its power moved to high frequencies.
// SOURCE: public | Wannamaker 1997 (see lib.rs), Corollary 5.1: integer coefficients 1 and -1 keep the total error independent of the signal
#[derive(Clone, Copy)]
pub struct Tilt {
    random: Xoshiro,
    last: f64,
}
impl Tilt {
    pub fn new(mut random: Xoshiro) -> Self {
        let last = random.uniform();
        Tilt { random, last }
    }
}
impl Dither for Tilt {
    #[inline(always)]
    fn next(&mut self) -> f64 {
        let new = self.random.uniform();
        let step = new - self.last;
        self.last = new;
        step
    }
}

/// Two steps wide. The variance at a whole step is twice that at a half step.
// SOURCE: own | docs/dsp/dither-notes.md "Dither levels", integer-width rectangles
#[derive(Clone, Copy)]
pub struct WideRect(pub Xoshiro);
impl Dither for WideRect {
    #[inline(always)]
    fn next(&mut self) -> f64 {
        2.0 * self.0.uniform()
    }
}

/// Coloured dither. A fresh value or the negative of the last value, with probabilities 3/8 and 5/8.
// SOURCE: own | docs/dsp/dither-notes.md "Alternating dither", probability and width from the idle spectrum
pub(crate) const EXTRA: f64 = 0.09;
#[derive(Clone, Copy)]
pub struct Treble {
    random: Xoshiro,
    last: f64,
}
impl Treble {
    pub fn new(mut random: Xoshiro) -> Self {
        let last = Self::fresh(random.next());
        Self { random, last }
    }

    // SOURCE: own | split one word into three selector bits and two independent uniforms. Midpoints give exact symmetry.
    fn fresh(word: u64) -> f64 {
        let u = ((word >> 32) as i32 as f64 + 0.5) / 4294967296.0;
        let v = ((word as i32 >> 3) as f64 + 0.5) / 536870912.0;
        u + EXTRA * v
    }
}
impl Dither for Treble {
    #[inline(always)]
    fn next(&mut self) -> f64 {
        let word = self.random.next();
        // SOURCE: own | docs/dsp/dither-notes.md "Alternating dither", three out of eight values refresh
        self.last = if word & 7 < 3 { Self::fresh(word) } else { -self.last };
        self.last
    }
}

/// A uniform value 1 step wide plus 64 coin tosses of sigma = 1/6 step: sigma = 1/3 step in all, 1.1 dB quieter than the triangle.
/// The uniform part keeps the mean exact, which a Gaussian of that size does not. The noise power moves by 2.8 dB.
// SOURCE: own | design/published.py part 1: the size that gives both published levels of a player's "Gauss1"
#[derive(Clone, Copy)]
pub struct NarrowBell(pub Xoshiro);
impl Dither for NarrowBell {
    #[inline(always)]
    fn next(&mut self) -> f64 {
        const COIN: f64 = 1.0 / 24.0; // the number of ones in 64 bits has sigma 4; a 24th of that is 1/6
        let ones = self.0.next().count_ones() as i32 - 32;
        ones as f64 * COIN + self.0.uniform()
    }
}
