// SPDX-License-Identifier: MIT
//! Running an FIR as a polyphase bank in the time domain: one short dot product per output.
//!
//! With the taps h at `up` times the input rate, output m sits at tap time t = m * down, and
//!   y[m] = sum over k of h[t mod up + k * up] * x[t div up - k].
// SOURCE: common | polyphase decomposition of a rational-ratio converter (Crochiere and Rabiner,
// "Multirate Digital Signal Processing", 1983); restated in
// docs/research/dsp/03-multirate-structures-and-src-code/multirate-theory.md, sections 2 and 3

use crate::kernels::{clean, dot, tile, Cpu, Four};
use crate::plan::{Ratio, Stage};
use std::sync::Arc;

/// How the bank is laid out in memory.
// SOURCE: own | docs/dsp/resampling.md "Direct running" (rows in the order of use; tiles)
enum Bank {
    /// One row per output, stored in the order in which the outputs use them. Any ratio.
    Rows(Vec<f64>),
    /// Blocks of 8 or 16 phases side by side, for whole-number upsampling with short rows.
    Tiles8(Vec<[[f64; 4]; 2]>),
    Tiles16(Vec<[[f64; 4]; 4]>),
}

/// The shared tables of one direct stage.
pub struct DirectPlan {
    bank: Bank,
    width: usize,
    ratio: Ratio,
    cpu: Cpu,
}

/// Rows are read four taps at a time.
fn row_width(taps: usize, up: usize) -> usize {
    taps.div_ceil(up).max(1).next_multiple_of(4)
}

/// Widest tile that fits this ratio, if any.
pub fn tile_size(ratio: Ratio) -> Option<usize> {
    [16, 8].into_iter().find(|w| ratio.down == 1 && ratio.up % w == 0)
}

impl DirectPlan {
    pub fn new(taps: &[f64], ratio: Ratio, tiled: bool, cpu: Cpu) -> DirectPlan {
        let width = row_width(taps.len(), ratio.up);
        // the tap that weighs history position j (oldest first) for a given phase
        let tap = |phase: usize, j: usize| taps.get(phase + (width - 1 - j) * ratio.up).copied().unwrap_or(0.0);
        let bank = match tile_size(ratio).filter(|_| tiled) {
            Some(16) => Bank::Tiles16(tiles(ratio.up, width, tap)),
            Some(_) => Bank::Tiles8(tiles(ratio.up, width, tap)),
            None => Bank::Rows(
                (0..ratio.up).flat_map(|i| (0..width).map(move |j| (i * ratio.down % ratio.up, j))).map(|(p, j)| tap(p, j)).collect(),
            ),
        };
        DirectPlan { bank, width, ratio, cpu }
    }
}

fn tiles<const N: usize>(up: usize, width: usize, tap: impl Fn(usize, usize) -> f64) -> Vec<[[f64; 4]; N]> {
    let places = (0..up).step_by(4 * N).flat_map(|p| (0..width).map(move |j| (p, j)));
    places.map(|(p, j)| std::array::from_fn(|v| std::array::from_fn(|i| tap(p + 4 * v + i, j)))).collect()
}

/// One channel running through a [`DirectPlan`].
pub struct Direct {
    plan: Arc<DirectPlan>,
    /// The last inputs, oldest first. Never grows past its first capacity.
    past: Vec<f64>,
    room: usize,
    /// Where in `past` the newest input of the next output is, or will be.
    next: usize,
    /// Tap time of the next output within its input period, 0..up, and the row that belongs to it.
    phase: usize,
    row: usize,
}

impl Direct {
    pub fn new(plan: Arc<DirectPlan>) -> Direct {
        // SOURCE: own | docs/dsp/resampling.md "Direct running": moving the kept inputs costs at most one copy per input
        let room = plan.width + plan.width.max(2048);
        let mut d = Direct { past: Vec::with_capacity(room), room, next: 0, phase: 0, row: 0, plan };
        d.reset();
        d
    }

    /// Forgets the inputs no later output needs.
    fn make_room(&mut self) {
        let spent = (self.next + 1 - self.plan.width).min(self.past.len());
        self.past.copy_within(spent.., 0);
        self.past.truncate(self.past.len() - spent);
        self.next -= spent;
    }

    fn produce(&mut self, output: &mut Vec<f64>) {
        match self.plan.cpu {
            // SAFETY: `Avx2Fma` is only made by `Cpu::detect`, after it found both features.
            #[cfg(target_arch = "x86_64")]
            Cpu::Avx2Fma => unsafe { self.produce_avx2(output) },
            Cpu::Portable => self.produce_with::<[f64; 4]>(output),
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    fn produce_avx2(&mut self, output: &mut Vec<f64>) {
        self.produce_with::<std::arch::x86_64::__m256d>(output)
    }

    /// Every output whose inputs have all arrived.
    #[inline(always)]
    fn produce_with<V: Four>(&mut self, output: &mut Vec<f64>) {
        let DirectPlan { bank, width, ratio, .. } = &*self.plan;
        let (width, up) = (*width, ratio.up);
        match bank {
            Bank::Tiles16(bank) => self.next = run_tiles::<V, 4>(bank, width, &self.past, self.next, output),
            Bank::Tiles8(bank) => self.next = run_tiles::<V, 2>(bank, width, &self.past, self.next, output),
            Bank::Rows(rows) => {
                let (step, step_phase) = (ratio.down / up, ratio.down % up);
                while self.next < self.past.len() {
                    output.push(dot::<V>(&rows[self.row * width..][..width], &self.past[self.next + 1 - width..][..width]));
                    self.row = if self.row + 1 == up { 0 } else { self.row + 1 };
                    // whole numbers only: the position can never drift
                    self.next += step;
                    self.phase += step_phase;
                    if self.phase >= up {
                        self.phase -= up;
                        self.next += 1;
                    }
                }
            }
        }
    }
}

/// Whole-number upsampling: every input gives one output per phase. Returns the new `next`.
#[inline(always)]
fn run_tiles<V: Four, const N: usize>(bank: &[[[f64; 4]; N]], width: usize, past: &[f64], next: usize, output: &mut Vec<f64>) -> usize {
    for x in past[next + 1 - width..].windows(width) {
        for taps in bank.chunks_exact(width) {
            output.extend_from_slice(tile::<V, N>(taps, x).as_flattened());
        }
    }
    past.len()
}

impl Stage for Direct {
    fn push(&mut self, mut input: &[f64], output: &mut Vec<f64>) {
        while !input.is_empty() {
            if self.past.len() == self.room {
                self.make_room();
            }
            let (now, later) = input.split_at(input.len().min(self.room - self.past.len()));
            self.past.extend(now.iter().map(|&x| clean(x)));
            self.produce(output);
            input = later;
        }
    }

    fn reset(&mut self) {
        self.past.clear();
        self.past.resize(self.plan.width - 1, 0.0);
        self.next = self.plan.width - 1;
        self.phase = 0;
        self.row = 0;
    }

    fn max_output(&self, input: usize) -> usize {
        self.plan.ratio.outputs(input as u64) as usize + 1
    }
}
