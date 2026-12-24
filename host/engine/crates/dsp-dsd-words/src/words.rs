// SPDX-License-Identifier: MIT
//! The words: which pattern of bits stands for a level.
//!
//! A word of N bits with k ones has the level (2k - N) / N, so a one-bit stream read word by word is a stream of N + 1 levels. The loop asks for a level; a `Words` answers with bits.
//! Real output stages make a small error at every edge (0 to 1 or back). So most of these writers hold the number of edges per word constant: the errors then add up to a constant, which is no sound.
// SOURCE: public | M. O. J. Hawksford, "Multi-level to 1-bit transformations for applications in digital-to-analogue converters using oversampling and noise shaping", Proc. Institute of Acoustics 10(7), 1988, section 2 (a multi-level noise shaper followed by a table of bit patterns)
// SOURCE: public | A. J. Magrath, "Algorithms and architectures for high resolution Sigma-Delta converters", PhD thesis, King's College London, 1996, section 2.6 and appendix E.2.2 (a constant rate of pulses removes the error of unequal rise and fall)
// SOURCE: public | docs/research/dsp/07-delta-sigma-dsd/dsd-dacs.md section 2 (a constant count of edges per word, found worth 31 dB in a model at 1024 x 44.1 kHz)

/// Turns wanted levels into words.
pub trait Words: Clone + Send {
    /// Bits per word: 2, 4 or 8.
    const BITS: usize;
    /// The word for the level `want` (full scale is -1 to 1), first bit in the highest place.
    /// `free`: the loop is overloaded and needs the whole range, even if the edge count suffers.
    fn choose(&mut self, want: f64, free: bool) -> usize;
}

/// Number of ones, `least` to `most`, that comes nearest to a level.
#[inline(always)]
fn ones(want: f64, bits: usize, least: usize, most: usize) -> usize {
    let half = bits as f64 / 2.0;
    // Adding 0.5 and cutting off rounds, since the value is never negative after the clamp.
    ((want * half + half).clamp(least as f64, most as f64) + 0.5) as usize
}

/// Two bits, three levels. The middle level can be written 01 or 10, which decides how many edges there are.
#[derive(Clone)]
pub struct Double {
    /// Hold the count at one edge per word; else take the fewest.
    pub hold_edges: bool,
    last: usize,
    /// Edges so far, less one per word.
    surplus: i32,
}

/// Most edges owed.
// SOURCE: own | docs/dsp/dsd-words-notes.md "The writers": enough to keep the count exact at full level, and paid back within a few words
const DEBT: i32 = 32;

impl Double {
    pub fn new(hold_edges: bool) -> Self {
        Double { hold_edges, last: 0, surplus: 0 }
    }
}

impl Words for Double {
    const BITS: usize = 2;
    #[inline(always)]
    fn choose(&mut self, want: f64, _free: bool) -> usize {
        let word = match ones(want, 2, 0, 2) {
            0 => 0b00,
            2 => 0b11,
            // Starting with the bit that was last makes one edge, starting with the other makes two.
            // SOURCE: own | docs/dsp/dsd-words-notes.md "The writers": one edge per word is the count that both silence and full level can keep
            _ if self.hold_edges && self.surplus < 0 => 2 - self.last,
            _ => 1 + self.last,
        };
        let (first, second) = (word >> 1, word & 1);
        let edges = (first ^ self.last) + (first ^ second);
        // Above full level there are not enough edges to be had. The bound keeps that debt from being paid back for long afterwards.
        self.surplus = (self.surplus + edges as i32 - 1).clamp(-DEBT, DEBT);
        self.last = second;
        word
    }
}

/// Four bits, five levels, one edge in every word: rising and falling words take turns, so two words make one pulse, and each of its edges is placed on its own.
// SOURCE: common | double-edge pulse-width modulation with both edges sampled separately
#[derive(Clone)]
pub struct Swing {
    rising: bool,
    last: usize,
}

impl Swing {
    pub fn new() -> Self {
        Swing { rising: false, last: 2 }
    }
}

impl Default for Swing {
    fn default() -> Self {
        Self::new()
    }
}

impl Words for Swing {
    const BITS: usize = 4;
    #[inline(always)]
    fn choose(&mut self, want: f64, free: bool) -> usize {
        // Two empty words, or two full ones, in a row would leave out a pulse and its edges.
        let (least, most) = if free { (0, 4) } else { ((self.last == 0) as usize, 4 - (self.last == 4) as usize) };
        let k = ones(want, 4, least, most);
        self.last = k;
        self.rising = !self.rising;
        if self.rising { 0b1111 >> (4 - k) } else { 0b1111 << (4 - k) & 0b1111 }
    }
}

/// Eight bits, nine levels, one pulse in the middle of every word: two edges.
// SOURCE: common | uniformly sampled, centred pulse-width modulation
#[derive(Clone, Default)]
pub struct Pulse {
    later: bool,
}

impl Words for Pulse {
    const BITS: usize = 8;
    #[inline(always)]
    fn choose(&mut self, want: f64, free: bool) -> usize {
        // An empty or a full word has no pulse.
        let (least, most) = if free { (0, 8) } else { (1, 7) };
        let k = ones(want, 8, least, most);
        let zeros = 8 - k;
        let after = match zeros {
            // Seven ones start at the first bit, so that they never touch the next word's pulse.
            0 | 1 => zeros,
            // An odd pulse cannot sit in the middle: half a bit early and half a bit late take turns.
            // SOURCE: own | docs/dsp/dsd-words-notes.md "The writers": keeps the pulses centred on average
            _ if zeros % 2 == 1 => {
                self.later = !self.later;
                zeros / 2 + self.later as usize
            }
            _ => zeros / 2,
        };
        ((1 << k) - 1) << after
    }
}

/// Eight bits, levels of one to seven ones, and a single edge in every word: rising and falling words take turns. An edge always has a neighbour of the same level on both sides,
/// so no pulse is shorter than two bits.
// SOURCE: common | double-edge pulse-width modulation with both edges sampled separately
// SOURCE: own | docs/dsp/dsd-words-notes.md "The writers": eight bits for one edge, half the edges of `Pulse`
#[derive(Clone, Default)]
pub struct Edge {
    rising: bool,
}

impl Words for Edge {
    const BITS: usize = 8;
    #[inline(always)]
    fn choose(&mut self, want: f64, free: bool) -> usize {
        let (least, most) = if free { (0, 8) } else { (1, 7) };
        let k = ones(want, 8, least, most);
        self.rising = !self.rising;
        if self.rising { 0xff >> (8 - k) } else { 0xff << (8 - k) & 0xff }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream<W: Words>(mut w: W, wants: &[f64]) -> Vec<usize> {
        wants.iter().flat_map(|&v| { let c = w.choose(v, false); (0..W::BITS).rev().map(move |k| c >> k & 1) }).collect()
    }
    /// Levels that jump all over the range, also beyond it.
    fn wild(n: usize, span: f64) -> Vec<f64> {
        let mut d = crate::dither::Dither::new(5);
        (0..n).map(|_| 2.0 * span * d.uniform()).collect()
    }
    fn edges(bits: &[usize]) -> usize {
        bits.windows(2).filter(|w| w[0] != w[1]).count()
    }

    #[test]
    fn every_level_has_its_number_of_ones() {
        fn check<W: Words>(mut w: W) {
            for k in 0..=W::BITS {
                let level = 2.0 * k as f64 / W::BITS as f64 - 1.0;
                for _ in 0..4 {
                    let c = w.choose(level, true);
                    assert!(c >> W::BITS == 0 && c.count_ones() as usize == k);
                }
            }
        }
        check(Double::new(true));
        check(Double::new(false));
        check(Swing::new());
        check(Pulse::default());
        check(Edge::default());
    }

    #[test]
    fn no_writer_loses_an_edge() {
        let n = 20_000;
        let s = edges(&stream(Swing::new(), &wild(n, 1.6))) as i64 - n as i64;
        let p = edges(&stream(Pulse::default(), &wild(n, 1.6))) as i64 - 2 * n as i64;
        let single = stream(Edge::default(), &wild(n, 1.6));
        let e = edges(&single) as i64 - n as i64;
        assert!(s.abs() <= 1 && p.abs() <= 1 && e.abs() <= 1, "{s} {p} {e}");
        // and `Edge` never makes a pulse of one bit
        assert!(single.windows(3).all(|b| b[0] == b[1] || b[1] == b[2]));
    }

    #[test]
    fn pair_holds_one_edge_per_word() {
        let n = 20_000;
        let e = edges(&stream(Double::new(true), &wild(n, 0.9))) as i64 - n as i64;
        assert!(e.abs() <= DEBT as i64 + 1, "{e}");
        let fewest = edges(&stream(Double::new(false), &wild(n, 0.9)));
        assert!((fewest as i64) < n as i64);
    }
}
