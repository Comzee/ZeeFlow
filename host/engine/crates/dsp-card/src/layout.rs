// SPDX-License-Identifier: MIT
//! How a filter is cut into blocks. The processor and the card use the same cut, so either can compute any cycle.
//!
//! For a conversion by `up / down`, output sample `m = up·j + p` is
//!
//! ```text
//! y[m] = Σ_i h[m·down − i·up] · x[i]
//!      = Σ_q Σ_l h[(up·down)·l + p·down − q·up] · x[down·(j − l) + q]      (i = down·(j − l) + q)
//! ```
//!
//! so the filter is a table of `up × down` short branches, and every branch runs at the rate source / down. A plain
//! upsampler has `up × 1` branches, a same-rate convolution one. Each branch is convolved by uniformly partitioned
//! overlap-save: blocks of `block` samples, transforms of `2·block` real samples, `parts` partitions.
//! The transform length is a power of two whatever the ratio is.
// SOURCE: common | polyphase decomposition of a rational rate changer (Crochiere and Rabiner, "Multirate Digital Signal Processing")
// SOURCE: common | uniformly partitioned overlap-save; costs and names as in docs/research/dsp/10-numerics-realtime-implementation/partitioned-convolution-engineering.md §3
// SOURCE: own | the branch table for down > 1 is derived in docs/dsp/graphics-card-notes.md "One table of short branches"

use dsp_api::Fir;

/// Smallest and largest block. The card's kernels are written for this range (card/card.cu).
// SOURCE: own | docs/dsp/graphics-card-notes.md "The kernels" (what fits the card's on-chip memory in one and in two passes)
pub const MIN_BLOCK: usize = 64;
pub const MAX_BLOCK: usize = 1 << 20;

/// The cut of one filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub up: usize,
    pub down: usize,
    /// Outputs per branch and block; a power of two. The transform has `2·block` real points.
    pub block: usize,
    /// Partitions per branch.
    pub parts: usize,
    /// Blocks computed together.
    pub blocks_per_cycle: usize,
    /// Length of the filter this layout is for.
    pub taps: usize,
}

impl Layout {
    pub fn new(taps: usize, up: usize, down: usize, block: usize, blocks_per_cycle: usize) -> Layout {
        assert!(taps > 0 && up > 0 && down > 0 && blocks_per_cycle > 0, "empty filter or ratio");
        assert!(block.is_power_of_two() && (MIN_BLOCK..=MAX_BLOCK).contains(&block), "block must be a power of two from 64 to 2^20");
        // Longest branch: largest l with (up·down)·l + p·down − q·up <= taps − 1 for some p, q.
        let longest = (taps - 1 + (down - 1) * up) / (up * down) + 1;
        // A window of 2·block holds `block` good outputs for up to block + 1 taps, so the last partition may be one
        // tap longer: an odd-length filter of 2^k + 1 taps then needs no extra partition.
        // SOURCE: common | overlap-save length condition, transform >= outputs + taps − 1
        let parts = (longest - 1).div_ceil(block).max(1);
        Layout { up, down, block, parts, blocks_per_cycle, taps }
    }

    /// Source samples taken in per cycle.
    pub fn cycle_in(&self) -> usize { self.block * self.down * self.blocks_per_cycle }
    /// Samples given out per cycle.
    pub fn cycle_out(&self) -> usize { self.block * self.up * self.blocks_per_cycle }
    /// Input spectra that one output spectrum is summed from.
    pub fn sources(&self) -> usize { self.parts * self.down }
    /// Blocks of input that must have been seen before the state is complete.
    pub fn memory_blocks(&self) -> usize { self.parts }
    /// Bytes of the filter's spectra: 16 per tap, rounded up to whole partitions.
    pub fn spectra_bytes(&self) -> usize { self.up * self.sources() * self.block * 16 }

    /// Index into the taps of tap `l` of branch (p, q); negative or too large means zero.
    fn tap_index(&self, p: usize, q: usize, l: usize) -> isize {
        (self.up * self.down * l + p * self.down) as isize - (q * self.up) as isize
    }

    /// Writes partition `part` of branch (p, q) into `window` (`2·block` samples), zero-padded.
    pub fn branch(&self, taps: &[f64], p: usize, q: usize, part: usize, window: &mut [f64]) {
        let n = self.block;
        let len = if part + 1 == self.parts { n + 1 } else { n };
        window.fill(0.0);
        for (i, w) in window[..len].iter_mut().enumerate() {
            let t = self.tap_index(p, q, part * n + i);
            if t >= 0 && (t as usize) < taps.len() { *w = taps[t as usize]; }
        }
    }
}

/// What the caller may choose. `None` lets the crate choose.
#[derive(Clone, Copy, Debug)]
pub struct Cut {
    /// Block length (power of two).
    pub block: Option<usize>,
    /// Blocks computed together ("blocks per cycle"): more means less overhead and more delay.
    pub blocks_per_cycle: usize,
    /// Upper limit for the time one cycle spans, in source samples. Only used when `block` is `None`.
    pub longest_cycle: usize,
}

impl Default for Cut {
    // SOURCE: own | docs/dsp/graphics-card-notes.md "Block length": 2^15 source samples (0.74 s at 44.1 kHz) beat 2^14; 2^16 gained nothing at ratio 16
    fn default() -> Cut { Cut { block: None, blocks_per_cycle: 1, longest_cycle: 1 << 15 } }
}

impl Cut {
    /// The layout for `fir`: the given block, or the cheapest one inside `longest_cycle`.
    pub fn layout(&self, fir: &Fir) -> Layout {
        let (up, down) = (fir.up as usize, fir.down as usize);
        let make = |block| Layout::new(fir.taps.len(), up, down, block, self.blocks_per_cycle.max(1));
        if let Some(block) = self.block { return make(block); }
        let mut best = make(MIN_BLOCK);
        let mut block = MIN_BLOCK * 2;
        while block <= MAX_BLOCK {
            let next = make(block);
            // One cycle's output must stay a buffer of reasonable size even at ratio 2048.
            // SOURCE: own | docs/dsp/graphics-card-notes.md "The kernels" (32 MB per buffer keeps 8 channels inside the memory limit)
            if next.cycle_in() > self.longest_cycle || next.cycle_out() > 1 << 22 { break; }
            if next.cost() < best.cost() { best = next; }
            block *= 2;
        }
        best
    }
}

impl Layout {
    /// Rough 64-bit operations per output sample, to compare blocks with each other.
    // SOURCE: own | docs/dsp/graphics-card-notes.md "The kernels": 3·log2(block) per transform and point, 4 per spectral product
    pub(crate) fn cost(&self) -> f64 {
        let transform = 3.0 * (self.block as f64).log2() + 8.0;
        transform * (1.0 + self.down as f64 / self.up as f64) + 4.0 * self.sources() as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tap_is_used_once() {
        for (taps, up, down, block) in [(1000, 1, 1, 64), (4097, 16, 1, 64), (5000, 7, 3, 64), (9001, 3, 7, 128), (30_011, 160, 147, 64), (65, 1, 1, 64), (1, 5, 1, 64)] {
            let l = Layout::new(taps, up, down, block, 1);
            let h: Vec<f64> = (1..=taps).map(|i| i as f64).collect();
            let mut seen = vec![0u32; taps + 1];
            let mut w = vec![0.0; 2 * block];
            for p in 0..up { for q in 0..down { for part in 0..l.parts {
                l.branch(&h, p, q, part, &mut w);
                for &v in &w { if v != 0.0 { seen[v as usize] += 1; } }
            } } }
            // Every tap appears in as many (p, q, l) as solve up·down·l + p·down − q·up = t: once when up and down are coprime.
            assert!(seen[1..].iter().all(|&n| n == 1), "{taps} {up} {down}");
        }
    }

    #[test]
    fn odd_length_needs_no_extra_partition() {
        assert_eq!(Layout::new((1 << 20) + 1, 16, 1, 16384, 1).parts, 4);
        assert_eq!(Layout::new(1 << 20, 16, 1, 16384, 1).parts, 4);
        assert_eq!(Layout::new((1 << 20) + 17, 16, 1, 16384, 1).parts, 5);
    }
}
