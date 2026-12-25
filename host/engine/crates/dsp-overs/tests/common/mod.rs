// SPDX-License-Identifier: MIT
//! Shared by the tests: repeatable random numbers and tones.
#![allow(dead_code)]

/// xorshift64*
pub struct Random(pub u64);

impl Random {
    pub fn next(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545F4914F6CDD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn below(&mut self, n: usize) -> usize { (self.next() * n as f64) as usize }
    pub fn noise(&mut self, len: usize, peak: f64) -> Vec<f64> { (0..len).map(|_| (2.0 * self.next() - 1.0) * peak).collect() }
}

pub fn tone(len: usize, hz: f64, rate: f64, peak: f64, phase: f64) -> Vec<f64> {
    (0..len).map(|i| peak * (std::f64::consts::TAU * ((hz * i as f64) % rate / rate) + phase).sin()).collect()
}

/// Runs `work` over `audio` in blocks of random length, 0 to 700.
pub fn in_random_blocks(audio: &mut [f64], seed: u64, mut work: impl FnMut(&mut [f64])) {
    let mut random = Random(seed);
    let mut left = audio;
    while !left.is_empty() {
        let (now, later) = left.split_at_mut(random.below(701).min(left.len()));
        work(now);
        left = later;
    }
}

pub fn bits(x: &[f64]) -> Vec<u64> { x.iter().map(|x| x.to_bits()).collect() }

pub fn largest(x: &[f64]) -> f64 { x.iter().fold(0.0, |a, b| a.max(b.abs())) }

/// The points between the samples, `times` for each, from so many samples to either side: with 160 right up to 0.47 of the rate, with 16 up to 0.42.
pub fn up_to_the_edge(x: &[f64], times: usize, side: usize) -> Vec<f64> {
    use std::f64::consts::PI;
    let tap = |t: f64| if t == 0.0 { 1.0 } else { (PI * t).sin() / (PI * t) * (0.5 + 0.5 * (PI * t / side as f64).cos()) };
    let taps: Vec<Vec<f64>> = (0..times).map(|j| (0..2 * side).map(|k| tap(k as f64 - (side - 1) as f64 - j as f64 / times as f64)).collect()).collect();
    x.windows(2 * side).flat_map(|w| taps.iter().map(move |t| t.iter().zip(w).map(|(t, w)| t * w).sum())).collect()
}
