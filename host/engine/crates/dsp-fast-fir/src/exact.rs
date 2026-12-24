// SPDX-License-Identifier: MIT
//! Sums of products of doubles with no rounding at all, to measure everything else against.
// SOURCE: public | the idea of a fixed-point register as wide as the number range: U. Kulisch, V. Snyder, "The exact dot product as basic tool for long interval arithmetic", KIT preprint 10/01, February 2010; own layout below

use crate::num::Dd;

/// 32 bits of weight per word, so carries can wait in the upper half. Word 0 has weight 2^-2176, below the
/// smallest product of two doubles (2^-2148); the last word is above the largest one (2^2048).
// SOURCE: own | design/constants.py
const WORDS: usize = 140;
const LOWEST: i32 = -2176;

/// An exact running sum. Good for 2^30 additions of finite numbers.
#[derive(Clone)]
pub struct Exact {
    words: [i64; WORDS],
}

/// `x` as `whole * 2^power`.
fn split(x: f64) -> (i64, i32) {
    let bits = x.to_bits();
    let (field, fraction) = ((bits >> 52 & 0x7ff) as i32, (bits & ((1 << 52) - 1)) as i64);
    let (whole, power) = if field == 0 { (fraction, -1074) } else { (fraction | 1 << 52, field - 1075) };
    (if x < 0.0 { -whole } else { whole }, power)
}

impl Default for Exact {
    fn default() -> Self {
        Exact { words: [0; WORDS] }
    }
}

impl Exact {
    fn add_scaled(&mut self, whole: i128, power: i32) {
        let up = (power - LOWEST) as usize;
        let (word, shift) = (up / 32, up % 32);
        let (negative, mut m) = (whole < 0, whole.unsigned_abs());
        // 106 bits, shifted by up to 31, in words of 32.
        let mut carry = 0u64;
        for w in &mut self.words[word..word + 5] {
            let part = (((m as u32 as u64) << shift) | carry) & 0xffff_ffff;
            carry = (m as u32 as u64) << shift >> 32;
            m >>= 32;
            *w += if negative { -(part as i64) } else { part as i64 };
        }
        debug_assert!(m == 0 && carry == 0);
    }

    pub fn add(&mut self, x: f64) {
        assert!(x.is_finite());
        let (whole, power) = split(x);
        self.add_scaled(whole as i128, power);
    }

    pub fn add_product(&mut self, a: f64, b: f64) {
        assert!(a.is_finite() && b.is_finite());
        let ((x, p), (y, q)) = (split(a), split(b));
        self.add_scaled(x as i128 * y as i128, p + q);
    }

    /// The sum, rounded to a double-double whose first part is the correctly rounded double.
    pub fn value(&self) -> Dd<f64> {
        let hi = self.nearest();
        let mut rest = self.clone();
        rest.add(-hi);
        Dd { hi, lo: rest.nearest() }
    }

    fn nearest(&self) -> f64 {
        // Settle the carries; the sign ends up in the last word.
        let mut w = self.words;
        for i in 0..WORDS - 1 {
            w[i + 1] += w[i] >> 32;
            w[i] &= 0xffff_ffff;
        }
        let negative = w[WORDS - 1] < 0;
        if negative {
            let mut borrow = 1;
            for x in &mut w[..WORDS - 1] {
                let v = (!*x & 0xffff_ffff) + borrow;
                *x = v & 0xffff_ffff;
                borrow = v >> 32;
            }
            w[WORDS - 1] = !w[WORDS - 1] + borrow;
        }
        let Some(top) = (0..WORDS).rev().find(|&i| w[i] != 0) else { return 0.0 };
        // The top 96 bits or so, with every lower bit folded into the last one; the conversion to double rounds
        // to nearest even.
        let word = |i: usize| if i <= top { w[top - i] as u128 } else { 0 };
        let mut m = word(0) << 96 | word(1) << 64 | word(2) << 32 | word(3);
        if top >= 4 && w[..top - 3].iter().any(|&x| x != 0) {
            m |= 1;
        }
        let power = LOWEST + 32 * (top as i32 - 3);
        let v = m as f64 * 2f64.powi(power / 2) * 2f64.powi(power - power / 2);
        if negative { -v } else { v }
    }
}
