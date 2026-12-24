// SPDX-License-Identifier: MIT
//! A small DSD modulator and repeatable random numbers for the tests and studies.
#![allow(dead_code)]

use std::f64::consts::{PI, TAU};

/// Error feedback through second-order sections: the quantiser's error e comes out as e filtered with
/// (1 - 2 cos(w) / z + 1/z^2) / (denominator), one pair per section, which has little of it below 20 kHz and more above.
pub struct TestModulator {
    /// b1 - a1, 1 - a2, a1, a2 and two memories, for each section.
    sections: Vec<[f64; 6]>,
    pub largest: f64,
}

impl TestModulator {
    /// Order 5 or 7. Zeros at the Legendre nodes over 20 kHz of DSD64, high-pass Butterworth poles, largest noise gain 1.5.
    pub fn new(order: usize) -> Self {
        let (corner, nodes): (f64, &[f64]) = match order {
            5 => (112.354, &[0.0, 0.538_469_310_105_683, 0.906_179_845_938_664]),
            7 => (81.076, &[0.0, 0.405_845_151_377_397, 0.741_531_185_599_394, 0.949_107_912_342_759]),
            _ => panic!("orders 5 and 7 only"),
        };
        let w = (PI * corner / 2822.4).tan();
        let sections = nodes.iter().enumerate().map(|(k, x)| {
            if k == 0 {
                let a1 = (w - 1.0) / (w + 1.0);
                return [-1.0 - a1, 0.0, a1, 0.0, 0.0, 0.0];
            }
            let damping = 2.0 * (PI * k as f64 / order as f64).cos() * w;
            let n = 1.0 + damping + w * w;
            let (a1, a2) = (2.0 * (w * w - 1.0) / n, (1.0 - damping + w * w) / n);
            [-2.0 * (TAU * x * 20.0 / 2822.4).cos() - a1, 1.0 - a2, a1, a2, 0.0, 0.0]
        });
        TestModulator { sections: sections.collect(), largest: 0.0 }
    }

    pub fn bit(&mut self, x: f64) -> bool {
        // Each section passes its present input, so what the chain owes is the sum of the first memories.
        let owed: f64 = self.sections.iter().map(|s| s[4]).sum();
        let wanted = x + owed;
        self.largest = self.largest.max(wanted.abs());
        let bit = wanted >= 0.0;
        let mut e = if bit { 1.0 } else { -1.0 } - wanted;
        for s in &mut self.sections {
            let y = e + s[4];
            (s[4], s[5]) = (s[0] * e - s[2] * s[4] + s[5], s[1] * e - s[3] * s[4]);
            e = y;
        }
        bit
    }
}

/// `count` bytes of a sine: `frequency` in cycles per bit, `level` 0.5 = 0 dB SACD.
pub fn sine_dsd(order: usize, frequency: f64, level: f64, count: usize) -> Vec<u8> {
    let mut m = TestModulator::new(order);
    let mut n = 0;
    let out = (0..count).map(|_| (0..8).fold(0, |byte, _| {
        n += 1;
        byte << 1 | m.bit(level * (TAU * (frequency * (n - 1) as f64).fract()).sin()) as u8
    })).collect();
    assert!(m.largest < 2.0, "the test modulator overloaded: {}", m.largest);
    out
}

/// xorshift64*
pub struct Random(pub u64);

impl Random {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn bytes(&mut self, count: usize) -> Vec<u8> {
        (0..count).map(|_| (self.next() >> 56) as u8).collect()
    }
}
