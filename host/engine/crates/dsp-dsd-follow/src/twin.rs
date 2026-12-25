// SPDX-License-Identifier: MIT
//! Two loops that take turns: one makes the even bits, the other the odd ones, each at half the bit rate. That gives 0.50 changes of the bit per bit in
//! place of 0.69, and a noise that falls again towards half the bit rate. What it is for: docs/dsp/dsd-follow.md.
use crate::chain::BLOCK;
use crate::modulator::{Follow, State, Tables};
use dsp_api::{Kept, Modulator};
use std::sync::Arc;

/// Bits made at a time, which is the delay: the least that [`Modulator::delay`] allows. Each loop needs its samples in blocks of eight.
// SOURCE: own | docs/dsp/dsd-follow-notes.md "Two loops in turn": frames up to 1024 bits are no faster
const FRAME: usize = 32;

/// One channel. Its tables are those of [`shape`](crate::shape) `seven-twin`, whose angles are per bit of one loop.
// SOURCE: public | two loops at half the rate, taking turns: the published spectra of AMSDM7 are mirrored about a quarter of the bit rate and change 0.50 times per bit; Sautium HQPlayer atlas v1, 2026, CC BY 4.0, https://sautium.net/hqplayer/atlas/
// SOURCE: common | time-interleaved modulator without cross-coupling: the noise of each loop, N(z), comes out as N(z²)
pub struct Twin {
    loops: [Follow; 2],
    /// Samples waiting for each loop, and the bits of the frame before, waiting to go out.
    input: [[f64; FRAME / 2]; 2],
    output: [u8; FRAME / 8],
    /// Bytes of the frame that have come in.
    filled: usize,
}

/// The usual byte for DSD silence.
// SOURCE: common | 0x69
const IDLE: u8 = 0x69;

impl Twin {
    /// Channels that play together should get different seeds.
    pub fn new(tables: Arc<Tables>, seed: u64) -> Twin {
        Twin { loops: [Follow::new(tables.clone(), seed), Follow::new(tables, !seed)], input: [[0.0; FRAME / 2]; 2], output: [IDLE; FRAME / 8], filled: 0 }
    }

    fn turn(&mut self) {
        let mut bits = [[0; FRAME / 16]; 2];
        for ((one, input), bits) in self.loops.iter_mut().zip(&self.input).zip(&mut bits) { one.process(input, bits); }
        for ((out, even), odd) in self.output.chunks_exact_mut(2).zip(bits[0]).zip(bits[1]) { out.copy_from_slice(&(spread(even) << 1 | spread(odd)).to_be_bytes()); }
    }
}

impl Modulator for Twin {
    fn process(&mut self, input: &[f64], output: &mut [u8]) {
        for (block, out) in input.chunks_exact(BLOCK).zip(output) {
            for (k, pair) in block.chunks_exact(2).enumerate() { for (input, x) in self.input.iter_mut().zip(pair) { input[self.filled * BLOCK / 2 + k] = *x; } }
            *out = self.output[self.filled];
            self.filled = (self.filled + 1) % (FRAME / 8);
            if self.filled == 0 { self.turn(); }
        }
    }
    fn reset(&mut self) {
        for one in &mut self.loops { one.reset(); }
        (self.output, self.filled) = ([IDLE; FRAME / 8], 0);
    }
    /// Stretches in which a loop was overloaded, of both loops together.
    fn overloads(&self) -> u64 { self.loops.iter().map(|one| one.overloads()).sum() }
    fn delay(&self) -> usize { FRAME }
    fn save(&self, place: &mut Kept) -> bool {
        let now = Moment { loops: [self.loops[0].state.clone(), self.loops[1].state.clone()], input: self.input, output: self.output, filled: self.filled };
        place.put(&now, |kept, now| *kept = now.clone())
    }
    fn restore(&mut self, kept: &Kept) -> bool {
        let Some(kept) = kept.get::<Moment>() else { return false };
        for (one, state) in self.loops.iter_mut().zip(&kept.loops) { one.state = state.clone(); }
        (self.input, self.output, self.filled) = (kept.input, kept.output, kept.filled);
        true
    }
}

/// All that changes in a [`Twin`] while it runs.
#[derive(Clone)]
struct Moment { loops: [State; 2], input: [[f64; FRAME / 2]; 2], output: [u8; FRAME / 8], filled: usize }

/// The bits of a byte with a 0 before each.
// SOURCE: common | interleaving of bits by shifts and masks (Morton numbers)
fn spread(byte: u8) -> u16 {
    let x = byte as u16;
    let x = (x | x << 4) & 0x0F0F;
    let x = (x | x << 2) & 0x3333;
    (x | x << 1) & 0x5555
}
