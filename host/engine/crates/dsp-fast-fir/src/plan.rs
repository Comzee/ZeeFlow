// SPDX-License-Identifier: MIT
//! How a filter is cut into transforms.

use dsp_api::Fir;
use std::fmt;

/// Which side of the transform carries the overlap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Overlap {
    /// Each transform takes old samples along with the new ones, and the spoiled part of its result is dropped.
    Save,
    /// Each transform takes only new samples and zeros, and results that overlap are added.
    Add,
}

/// A way to run a filter. All of them give the same samples, apart from rounding.
///
/// Lengths are in *frames*. A frame is `down` input samples and `up` output samples; at equal rates it is one sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plan {
    /// The plain sum, sample by sample. No waiting at all; the load grows with the taps.
    Direct,
    /// Equal blocks. `transform` is the transform length, a power of two from 32 up. Every `block` new frames
    /// (a multiple of 4, less than `transform`) one transform is made; it covers `transform - block` taps of each
    /// branch, and as many partitions are used as the filter needs. With more than one partition, `block` is at most
    /// half of `transform`. `blocks` of them are worked off together, which waits longer but reads the filter from
    /// memory only once for all of them.
    Even { overlap: Overlap, transform: usize, block: usize, blocks: usize },
    /// Small blocks for the first taps, then blocks `growth` times larger, and so on, so that a long filter waits
    /// only for the smallest one. The large blocks are worked off in slices, a few with every small block.
    /// `block` and `growth` are powers of two; `block` at least 16.
    Graded { overlap: Overlap, block: usize, growth: usize },
}

/// One size of block and the taps it is used for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    pub transform: usize,
    pub block: usize,
    pub partitions: usize,
    /// Taps (of each branch) in one partition; a multiple of `block` if there are several.
    pub segment: usize,
    /// First tap (of each branch) this stage handles.
    pub offset: usize,
}

/// Taps of each branch: branch (r, s) joins input phase `s` of `down` to output phase `r` of `up`, and holds every
/// `up * down`-th tap.
// SOURCE: own | docs/dsp/convolver-notes.md "Branches"
pub(crate) fn branch_taps(fir: &Fir) -> usize {
    let (up, down) = (fir.up as usize, fir.down as usize);
    if up == 0 || down == 0 || fir.taps.is_empty() { return 0; }
    // SOURCE: own | convolver-notes.md "Dimensions". Widen before multiplying the two phase counts.
    ((fir.taps.len() as u128 - 1 + (down - 1) as u128 * up as u128) / (up as u128 * down as u128) + 1) as usize
}

impl Plan {
    /// The stages for branches of `taps` taps, or what is wrong with the plan.
    pub fn stages(&self, taps: usize) -> Result<Vec<Stage>, String> {
        if taps == 0 { return Err("a branch needs at least one tap".into()); }
        match *self {
            Plan::Direct => Ok(vec![]),
            Plan::Even { transform, block, blocks, .. } => {
                if !transform.is_power_of_two() || !(32..=1 << 28).contains(&transform) {
                    return Err(format!("transform length {transform}: must be a power of two, 32 to 2^28"));
                }
                if block == 0 || block % 4 != 0 || block >= transform {
                    return Err(format!("block length {block}: must be a multiple of 4 below the transform length {transform}"));
                }
                // SOURCE: own | convolver-notes.md "Dimensions". Even a single phase has to store one cycle.
                if blocks > (1 << 28) / transform {
                    return Err("blocks per cycle exceed transform storage limit".into());
                }
                if blocks == 0 {
                    return Err("blocks per cycle: must be at least 1".into());
                }
                // `block + segment - 1` results must fit into the transform.
                // SOURCE: common | condition for linear convolution by cyclic convolution
                let fits = transform - block + 1;
                let segment = if taps <= fits { fits } else { fits / block * block };
                if segment == 0 {
                    return Err(format!("block length {block}: above half the transform length {transform} the filter must fit in one partition of {fits} taps, but has {taps}"));
                }
                Ok(vec![Stage { transform, block, partitions: taps.div_ceil(segment), segment, offset: 0 }])
            }
            Plan::Graded { block, growth, .. } => {
                // SOURCE: own | convolver-notes.md "Dimensions". Validate before doubling or multiplying lengths.
                if block > 1 << 27 || growth > 1 << 26 {
                    return Err("graded block or growth above the transform range".into());
                }
                if !block.is_power_of_two() || block < 16 || !growth.is_power_of_two() || growth < 2 {
                    return Err(format!("first block {block}, growth {growth}: must be powers of two, block at least 16"));
                }
                let mut stages = vec![];
                let (mut size, mut offset) = (block, 0);
                loop {
                    // A block of `b` frames may take `b` frames of time to compute, so its first tap must be at
                    // least 2 b - 2 * (smallest block) samples into the filter.
                    // SOURCE: public | W. G. Gardner, "Efficient convolution without input-output delay", JAES 43(3), 1995, section 3.2 (uniform demand solution); the exact offset derived in docs/dsp/convolver-notes.md "Graded plans"
                    let next = size * growth;
                    let start = 2 * next - 2 * block;
                    let grow = taps > start + next / 2 && next <= 1 << 26;
                    let until = if grow { start } else { taps };
                    let partitions = (until - offset).div_ceil(size).max(1);
                    stages.push(Stage { transform: 2 * size, block: size, partitions, segment: size, offset });
                    if !grow {
                        return Ok(stages);
                    }
                    offset += partitions * size;
                    size = next;
                }
            }
        }
    }

    pub fn overlap(&self) -> Overlap {
        match *self {
            Plan::Direct => Overlap::Save,
            Plan::Even { overlap, .. } | Plan::Graded { overlap, .. } => overlap,
        }
    }

    /// Frames collected before anything comes out.
    pub fn wait(&self) -> usize {
        match *self {
            Plan::Direct => 0,
            Plan::Even { block, blocks, .. } => block.saturating_mul(blocks),
            Plan::Graded { block, .. } => block,
        }
    }
}

impl fmt::Display for Plan {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let name = |o| if o == Overlap::Save { "save" } else { "add" };
        match *self {
            Plan::Direct => write!(f, "direct"),
            Plan::Even { overlap, transform, block, blocks } => write!(f, "{}:{transform}:{block}:{blocks}", name(overlap)),
            Plan::Graded { overlap, block, growth } => write!(f, "graded-{}:{block}:{growth}", name(overlap)),
        }
    }
}

impl std::str::FromStr for Plan {
    type Err = String;
    /// Reads what `Display` writes: `direct`, `save:131072:65536:1`, `add:...`, `graded-save:256:8`.
    fn from_str(s: &str) -> Result<Self, String> {
        let bad = || format!("plan '{s}': expected direct, save:TRANSFORM:BLOCK:BLOCKS, add:... or graded-save:BLOCK:GROWTH");
        let mut words = s.split(':');
        let name = words.next().unwrap_or("");
        let n: Vec<usize> = words.map(|w| w.parse().map_err(|_| bad())).collect::<Result<_, _>>()?;
        let overlap = if name.ends_with("add") { Overlap::Add } else { Overlap::Save };
        match (name, &n[..]) {
            ("direct", []) => Ok(Plan::Direct),
            ("save" | "add", &[transform, block, blocks]) => Ok(Plan::Even { overlap, transform, block, blocks }),
            ("graded-save" | "graded-add", &[block, growth]) => Ok(Plan::Graded { overlap, block, growth }),
            _ => Err(bad()),
        }
    }
}
