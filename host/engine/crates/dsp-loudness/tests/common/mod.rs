// SPDX-License-Identifier: MIT
#![allow(dead_code)]
use dsp_api::Level;

/// xorshift64*, for the tests only.
pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.max(1);
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.unit() * n as f64) as usize
    }
}

pub fn level(volume_db: f64, reference_db: f64, ceiling_db: f64) -> Level {
    Level { volume_db, reference_db: Some(reference_db), ceiling_db }
}
