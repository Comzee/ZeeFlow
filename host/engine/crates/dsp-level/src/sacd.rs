// SPDX-License-Identifier: MIT
//! A check on finished DSD: does it keep the peak rule of the Super Audio CD?

/// The rule: at most 24 ones or 24 zeros in any 28 bits in a row, which is 20/28 of full modulation. One channel, the first
/// bit of a byte highest. It changes nothing, and it does not check the format's rules on long-term level and on ultrasonic
/// noise.
#[derive(Default)]
pub struct DsdWindows {
    bits: u32,
    filled: u8,
    /// Places in the stream where the rule is broken.
    pub violations: u64,
    /// The largest sum of 28 bits counted as +1 and -1; the limit is 20.
    pub peak_sum: u32,
}

impl DsdWindows {
    pub fn observe(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            for shift in (0..8).rev() {
                self.bits = ((self.bits << 1) | u32::from((byte >> shift) & 1)) & ((1 << 28) - 1);
                self.filled = (self.filled + 1).min(28);
                if self.filled == 28 {
                    let sum = (2 * self.bits.count_ones()).abs_diff(28);
                    self.peak_sum = self.peak_sum.max(sum);
                    if sum > 20 {
                        self.violations = self.violations.saturating_add(1);
                    }
                }
            }
        }
    }

    pub fn reset(&mut self) { *self = Self::default(); }
}
