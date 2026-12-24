// SPDX-License-Identifier: MIT
//! Random numbers for the dither.

/// A small, fast generator: one 64-bit state, period 2^64, any seed.
// SOURCE: common | SplitMix64 (Steele, Lea and Flood, 2014); written from the known recipe, whose reference code by S. Vigna is in the public domain
#[derive(Clone, Copy, Debug)]
pub(crate) struct Dither(u64);

impl Dither {
    pub fn new(seed: u64) -> Self {
        Dither(seed)
    }

    #[inline(always)]
    fn bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Evenly spread over -0.5 to 0.5.
    #[inline(always)]
    pub fn uniform(&mut self) -> f64 {
        (self.bits() as i64) as f64 * (0.5 / 9_223_372_036_854_775_808.0)
    }
}
