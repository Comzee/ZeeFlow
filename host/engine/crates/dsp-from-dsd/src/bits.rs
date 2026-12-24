// SPDX-License-Identifier: MIT
//! Packed DSD in, one sample for every byte out: the first stage. In this crate a byte holds its first bit in the highest place.

use crate::design::{convolve, kaiser_factor, kaiser_sinc_of_length};
use crate::recipes::{Recipe, Shape};
use std::sync::Arc;

/// Turn bytes that hold the first bit in the lowest place (DSF with 1 bit per sample) into this crate's order.
pub fn lowest_bit_first(bytes: &mut [u8]) {
    bytes.iter_mut().for_each(|b| *b = b.reverse_bits())
}

/// Length of the first stage in bits: 240 keep folded noise 218 dB down, with 30 table columns.
pub const BYTE_STAGE_TAPS: usize = 240;
const COLUMNS: usize = BYTE_STAGE_TAPS / 8;
/// Samples that are still owed after the last byte.
pub const TAIL: usize = COLUMNS - 1;
/// The first sample that belongs to the first bit: the stage's delay, a whole number by the choice of its length.
pub const DELAY: usize = (BYTE_STAGE_TAPS / 2 - 1 - 7) / 8;
/// Bytes handled at a time. Any size gives the same output; this one stays in the fast cache.
pub const CHUNK: usize = 512;

/// The first stage's taps: flat to 1/32 of the bit rate, stopped from 3/32 on, where the next stage's pass band would
/// receive folded noise.
pub fn byte_stage_taps() -> Vec<f64> {
    // The deepest attenuation that this length reaches over a transition of 2/32 of the bit rate.
    let (mut low, mut high) = (100.0, 300.0);
    for _ in 0..60 {
        let mid = 0.5 * (low + high);
        if kaiser_factor(mid) < (BYTE_STAGE_TAPS - 1) as f64 / 16.0 { low = mid } else { high = mid }
    }
    let mut taps = kaiser_sinc_of_length(BYTE_STAGE_TAPS - 1, 3.0 / 32.0, low);
    taps.push(0.0);
    taps
}

/// The table kernel for the given conversion. Only the symmetric averages need a different front.
// SOURCE: own | docs/dsp/from-dsd-notes.md "Positive conversion". Six eight-bit averages suppress the even images.
pub fn front_taps(conversion: Recipe) -> Vec<f64> {
    if conversion.shape != Shape::Smooth { return byte_stage_taps() }
    let h = (0..6).fold(vec![1.0], |h, _| convolve(&h, &[0.125; 8]));
    let mut taps = vec![0.0; BYTE_STAGE_TAPS];
    let start = BYTE_STAGE_TAPS / 2 - 1 - h.len() / 2;
    taps[start..start + h.len()].copy_from_slice(&h);
    taps
}

/// Low-pass and drop to 1/8 of the bit rate, straight from the packed bits. One channel; clones share the table.
///
/// Each byte's whole contribution to the 30 samples it reaches is looked up as one row and added: no multiplication, no
/// unpacking, 30 additions per byte.
#[derive(Clone)]
pub struct ByteStage {
    rows: Arc<Vec<[f64; COLUMNS]>>,
    taps: Arc<Vec<f64>>,
    sums: Vec<f64>,
}

impl ByteStage {
    pub fn new() -> Self {
        Self::from_taps(byte_stage_taps())
    }

    pub(crate) fn from_taps(taps: Vec<f64>) -> Self {
        let row = |byte: usize| std::array::from_fn(|column| (0..8).map(|bit| if byte >> (7 - bit) & 1 == 1 { taps[8 * column + 7 - bit] } else { -taps[8 * column + 7 - bit] }).sum());
        ByteStage { rows: Arc::new((0..256).map(row).collect()), taps: Arc::new(taps), sums: vec![0.0; CHUNK + COLUMNS] }
    }

    /// Byte number `place` since the last [`emit`](Self::emit), `place` below [`CHUNK`].
    #[inline]
    pub fn add(&mut self, place: usize, byte: u8) {
        let sums: &mut [f64; COLUMNS] = (&mut self.sums[place..place + COLUMNS]).try_into().unwrap();
        sums.iter_mut().zip(&self.rows[byte as usize]).for_each(|(sum, part)| *sum += part);
    }

    /// The same for eight samples of any value: a stream that was turned down, or has gaps, or ends inside a byte.
    pub fn add_samples(&mut self, place: usize, eight: &[f64; 8]) {
        for (sum, taps) in self.sums[place..place + COLUMNS].iter_mut().zip(self.taps.chunks_exact(8)) {
            *sum += eight.iter().zip(taps.iter().rev()).map(|(x, t)| x * t).sum::<f64>();
        }
    }

    /// Hands out the samples of the `out.len()` bytes added, at most [`CHUNK`].
    pub fn emit(&mut self, out: &mut [f64]) {
        let count = out.len();
        out.copy_from_slice(&self.sums[..count]);
        self.sums.copy_within(count..count + COLUMNS, 0);
        self.sums[COLUMNS..COLUMNS + count].fill(0.0);
    }

    pub fn reset(&mut self) {
        self.sums.fill(0.0)
    }
}

impl Default for ByteStage {
    fn default() -> Self {
        Self::new()
    }
}

/// One bit to one sample of +1 or -1. `out` is 8 times as long as `dsd`.
pub fn unpack(dsd: &[u8], out: &mut [f64]) {
    for (&byte, eight) in dsd.iter().zip(out.chunks_exact_mut(8)) {
        for (bit, o) in eight.iter_mut().enumerate() { *o = if byte >> (7 - bit) & 1 == 1 { 1.0 } else { -1.0 } }
    }
}
