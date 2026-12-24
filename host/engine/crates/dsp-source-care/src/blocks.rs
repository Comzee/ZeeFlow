// SPDX-License-Identifier: MIT
//! Any block sizes in, fixed blocks for the work.

use crate::dsp::sane;

/// Turns any block sizes into the fixed blocks an algorithm wants. Adds one block of delay.
pub struct Blocks {
    input: Vec<f64>,
    output: Vec<f64>,
    fill: usize,
}

impl Blocks {
    pub fn new(block: usize) -> Self {
        Blocks { input: vec![0.0; block], output: vec![0.0; block], fill: 0 }
    }

    pub fn reset(&mut self) {
        self.output.fill(0.0);
        self.fill = 0;
    }

    /// `work(input block, output block)` runs each time a block is full.
    pub fn run(&mut self, mut data: &mut [f64], mut work: impl FnMut(&[f64], &mut [f64])) {
        while !data.is_empty() {
            let n = data.len().min(self.input.len() - self.fill);
            let (now, rest) = data.split_at_mut(n);
            for (i, x) in now.iter_mut().enumerate() {
                self.input[self.fill + i] = sane(*x);
                *x = self.output[self.fill + i];
            }
            self.fill += n;
            if self.fill == self.input.len() {
                work(&self.input, &mut self.output);
                self.fill = 0;
            }
            data = rest;
        }
    }
}
