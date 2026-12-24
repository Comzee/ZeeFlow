// SPDX-License-Identifier: MIT
//! The block convolver: any `up / down`, any [`Plan`] but the direct one, in either precision.
//!
//! The filter is taken apart into `up * down` branches, one from every input phase to every output phase, each a
//! plain convolution at the rate of frames. Each input phase is transformed once, each output phase is transformed
//! back once, and in between every branch is one multiplication per bin. The inserted zeros of an upsampler and
//! the dropped samples of a downsampler are never computed, and the transforms stay short.
// SOURCE: common | polyphase decomposition (multirate signal processing)
// SOURCE: own | the arrangement by branches, and why it beats one long transform: docs/dsp/convolver-notes.md "Branches"; design/branches.py

use dsp_api::Fir;
use crate::num::{Cx, Dd, Num, Quad, Real, F4};
use crate::plan::{branch_taps, Overlap, Plan, Stage};
use crate::pool::Pool;
use crate::simd::simd_fn;
use crate::transform::{Cell, Transform};
use std::sync::Arc;

/// Output phases worked on together: as many as fill one vector when they are interleaved.
const GROUP: usize = 4;
/// Cells per step of the multiplication, so that the sums stay in registers.
// SOURCE: own | docs/dsp/convolver-notes.md "Memory order"
const STEP: usize = 4;
/// Products added up before the sum is put aside; keeps rounding from growing with the number of partitions.
// SOURCE: public | P. Blanchard, N. J. Higham, T. Mary, "A class of fast and accurate summation algorithms", SIAM J. Sci. Comput. 42(3), 2020, section 2.2 (blocked summation)
const RUN: usize = 32;

/// Frames of input sorted into phases at a time: few enough to stay in the nearest cache while every phase takes
/// its samples from them.
// SOURCE: own | docs/dsp/convolver-notes.md "Tuning values"
const TILE: usize = 32;

/// Spectra beyond this size are refused: 4 GB, eight times what 16 million taps need in double-double with blocks
/// of half a transform. A plan asks for more only when its transforms are far longer than the branches, which
/// happens easily with the 23520 branches of 160 / 147.
// SOURCE: own | docs/dsp/convolver-notes.md "Measuring and choosing"
const LARGEST: usize = 1 << 32;

/// Input samples outside this range count as silence: not a number, infinity, absurdly large, or so small
/// (below -2400 dB) that arithmetic on them would be slow.
// SOURCE: own | docs/dsp/convolver-notes.md "Range of the input"
const LOUDEST: f64 = 18446744073709551616.0; // 2^64
const FAINTEST: f64 = f64::from_bits((1023 - 400) << 52); // 2^-400

#[inline(always)]
pub(crate) fn clean(x: f64) -> f64 {
    let a = x.abs();
    if a >= FAINTEST && a <= LOUDEST { x } else { 0.0 }
}

/// A block of memory that is really there: every page has been written once.
pub(crate) fn touched<T: Copy + Default>(n: usize) -> Vec<T> {
    let mut v = vec![T::default(); n];
    std::hint::black_box(&mut v).fill(T::default());
    v
}

/// One stage of a prepared filter.
struct Bank<T: Real> {
    stage: Stage,
    transform: Transform<T>,
    /// Spectra of the taps, in the order the multiplication reads them: group of output phases, step of bins,
    /// output phase, input phase, partition.
    spectra: Vec<Cell<T>>,
}

/// A filter ready to run; shared by all channels.
pub(crate) struct Prepared<T: Real> {
    pub up: usize,
    pub down: usize,
    pub overlap: Overlap,
    pub blocks: usize,
    banks: Vec<Bank<T>>,
}

impl<T: Real> Prepared<T> {
    pub fn new(fir: &Fir, plan: &Plan, pool: &mut Pool) -> Result<Self, String> {
        let (up, down) = (fir.up as usize, fir.down as usize);
        let stages = plan.stages(branch_taps(fir))?;
        // SOURCE: own | convolver-notes.md "Dimensions". A cycle stores several blocks even for a short FIR.
        let bytes = crate::measure::plan_bytes::<T>(fir, plan)?;
        let blocks = if let Plan::Even { blocks, .. } = *plan { blocks } else { 1 };
        if stages[0].transform as u128 * blocks as u128 * up.max(down) as u128 * std::mem::size_of::<T>() as u128 > LARGEST as u128 {
            return Err("cycle too large".into());
        }
        if bytes > LARGEST {
            return Err(format!("plan {plan}: its filter spectra would take {} MB; use shorter transforms", bytes >> 20));
        }
        let banks = stages.into_iter().map(|s| Bank::new(fir, s, pool)).collect();
        Ok(Prepared { up, down, overlap: plan.overlap(), blocks, banks })
    }

    pub fn bytes(&self) -> usize {
        self.banks.iter().map(|b| b.transform.bytes() + std::mem::size_of_val(&b.spectra[..])).sum()
    }
}

impl<T: Real> Bank<T> {
    fn new(fir: &Fir, stage: Stage, pool: &mut Pool) -> Self {
        let (up, down) = (fir.up as usize, fir.down as usize);
        let cells = stage.transform / 8;
        let segment = stage.segment;
        // The taps are transformed in double-double and rounded once, so that the filter adds no error of its own.
        // SOURCE: own | docs/dsp/convolver-notes.md "Rounding error"
        let fine = Transform::<Dd<f64>>::new(stage.transform);
        let scale = 2.0 / stage.transform as f64;
        let mut spectra = touched::<Cell<T>>(up * down * stage.partitions * cells);
        let size = GROUP * down * stage.partitions * cells;
        let fill = |first: usize, out: &mut [Cell<T>]| {
            let mut d = vec![Cx::default(); cells];
            let phases = GROUP.min(up - first);
            for (r, s, p) in (0..phases).flat_map(|r| (0..down).flat_map(move |s| (0..stage.partitions).map(move |p| (r, s, p)))) {
                // Tap j of branch (r, s) is tap j up down + r down - s up of the filter.
                // SOURCE: own | docs/dsp/convolver-notes.md "Branches"
                let tap = |j: usize| {
                    let at = ((stage.offset + p * segment + j) * up * down + (first + r) * down).checked_sub(s * up);
                    Dd::from_f64(at.and_then(|at| fir.taps.get(at)).map_or(0.0, |h| h * scale))
                };
                crate::transform::load((0..segment).map(tap), &mut d);
                fine.forward(&mut d);
                for (c, step) in d.chunks_exact(STEP).enumerate() {
                    let at = STEP * (((c * phases + r) * down + s) * stage.partitions + p);
                    for (o, x) in out[at..at + STEP].iter_mut().zip(step) {
                        let (re, im) = (x.re.lanes().map(T::from_dd), x.im.lanes().map(T::from_dd));
                        *o = Cx { re: T::Quad::from_lanes(re), im: T::Quad::from_lanes(im) };
                    }
                }
            }
        };
        let (whole, rest) = spectra.split_at_mut(up / GROUP * size);
        pool.each(whole, size, |g, out| fill(GROUP * g, out));
        if !rest.is_empty() {
            fill(up / GROUP * GROUP, rest);
        }
        Bank { stage, transform: Transform::new(stage.transform), spectra }
    }
}

/// Where the spectra of past input lie, as distances in cells.
#[derive(Clone, Copy)]
struct Layout {
    /// From one step of bins to the next.
    step: usize,
    /// From one input phase to the next.
    phase: usize,
    /// From one block to the next.
    slot: usize,
}

/// The state of one stage, one channel.
struct Line<T: Real> {
    /// Spectra of the newest blocks: input phase, block, bins.
    fresh: Vec<Cell<T>>,
    /// Spectra of all blocks still needed, ordered like the filter; empty if the newest are enough.
    past: Vec<Cell<T>>,
    layout: Layout,
    /// Blocks the store holds, and where the oldest block of this cycle is.
    slots: usize,
    head: usize,
}

/// One channel of a running convolver.
pub(crate) struct Blocks<T: Real> {
    filter: Arc<Prepared<T>>,
    lines: Vec<Line<T>>,
    /// Input, one stretch of memory per phase; the first `filled` frames of each are valid.
    input: Vec<f64>,
    room: usize,
    keep: usize,
    filled: usize,
    /// Results, output phase x block x bins, one shelf for each group that is in work at the same time.
    results: Vec<Cell<T>>,
    /// Groups of the first stage in work at the same time.
    at_once: usize,
    /// Output still being added up: a ring for each output phase, in groups of four frames; empty if results go
    /// straight out.
    ring: Vec<T::Quad>,
    /// Frames in and out so far.
    clock: usize,
    /// Slices of work of the larger stages of a graded plan.
    slices: Vec<Vec<Slice>>,
    pool: Pool,
}

/// A piece of the work of one block of one stage.
#[derive(Clone, Copy, Debug)]
enum Slice {
    Forward { phase: usize },
    Multiply { group: usize, from: usize, to: usize },
    Inverse { member: usize },
    Deliver { group: usize },
    /// The next small block takes over.
    Pause,
}

impl<T: Real> Blocks<T> {
    pub fn new(filter: Arc<Prepared<T>>, threads: usize) -> Self {
        let f = &*filter;
        let (groups, n) = (f.up.div_ceil(GROUP), f.blocks);
        let cycle = f.banks[0].stage.block * n;
        let lines: Vec<_> = f.banks.iter().map(|b| Line::new(b, f.down, n)).collect();
        let straight = f.overlap == Overlap::Save && f.banks.len() == 1;
        // Overlap-save reads a transform length of input and writes a block; overlap-add the other way round.
        let read = |s: &Stage| if f.overlap == Overlap::Save { s.transform } else { s.block };
        let written = |s: &Stage| if f.overlap == Overlap::Save { s.block } else { s.transform };
        // The oldest block of the cycle ends `n - 1` blocks back, and the larger stages read up to a block late.
        let late = |i: usize, block: usize| if i == 0 { (n - 1) * block } else { block };
        let reach = f.banks.iter().enumerate().map(|(i, b)| read(&b.stage) + late(i, b.stage.block)).max().unwrap();
        let keep = reach.saturating_sub(cycle);
        // Moving the kept input to the front costs about 8 copies per frame, and never more than 16.
        // SOURCE: own | docs/dsp/convolver-notes.md "Memory order"
        let room = keep + cycle * (keep / (8 * cycle)).max(1);
        // How far ahead of the output results are written.
        let ahead = f.banks.iter().map(|b| b.stage.offset + written(&b.stage) + cycle - cycle.min(b.stage.block)).max().unwrap();
        let at_once = if f.banks.len() > 1 { 1 } else { threads.clamp(1, groups) };
        let cells = f.banks.iter().map(|b| b.stage.transform / 8).max().unwrap();
        // In a graded plan each stage keeps its unfinished group to itself.
        let shelves = if f.banks.len() > 1 { f.banks.len() } else { at_once };
        let mut b = Blocks {
            lines,
            input: touched(f.down * room),
            room,
            keep,
            filled: keep,
            results: touched(shelves * GROUP.min(f.up) * n * cells),
            ring: touched(if straight { 0 } else { ahead / 4 * f.up }),
            clock: 0,
            at_once,
            slices: f.banks.iter().skip(1).map(|b| slices(b, f.up, f.down, cycle)).collect(),
            // As many threads as there are pieces to share out.
            pool: Pool::new(if f.banks.len() > 1 { 1 } else { threads.min(n * f.down.max(f.up)) }),
            filter: filter.clone(),
        };
        b.reset();
        b
    }

    /// Frames per call of [`Blocks::cycle`].
    pub fn frames(&self) -> usize {
        self.filter.banks[0].stage.block * self.filter.blocks
    }

    pub fn bytes(&self) -> usize {
        let cells: usize = self.lines.iter().map(|l| l.fresh.len() + l.past.len()).sum::<usize>() + self.results.len();
        cells * std::mem::size_of::<Cell<T>>() + self.input.len() * 8 + self.ring.len() * std::mem::size_of::<T::Quad>()
    }

    pub fn reset(&mut self) {
        for l in &mut self.lines {
            l.fresh.fill(Cx::default());
            l.past.fill(Cx::default());
            l.head = 0;
        }
        self.input.fill(0.0);
        self.results.fill(Cx::default());
        self.ring.fill(T::Quad::default());
        self.filled = self.keep;
        self.clock = 0;
    }

    /// Takes `frames() * down` input samples and gives `frames() * up` output samples.
    pub fn cycle(&mut self, x: &[f64], out: &mut [f64]) {
        let filter = self.filter.clone();
        let f = &*filter;
        let frames = self.frames();
        self.take(x, frames, f.down);
        self.first_stage(f, out);
        for i in 1..f.banks.len() {
            self.larger_stage(f, i);
        }
        if !self.ring.is_empty() {
            let size = self.ring.len() / f.up;
            let at = self.clock / 4 % size;
            let before_end = (frames / 4).min(size - at);
            let (now, wrapped) = out.split_at_mut(before_end * 4 * f.up);
            for (from, out) in [(at, now), (0, wrapped)] {
                for first in (0..f.up).step_by(GROUP) {
                    interleave::<T, Ring<T>>(&Ring { ring: &self.ring, size, first }, from, out, f.up, first);
                }
                let quads = out.len() / 4 / f.up;
                self.ring.chunks_exact_mut(size).for_each(|r| r[from..from + quads].fill(T::Quad::default()));
            }
        }
        self.clock = self.clock.wrapping_add(frames);
    }

    fn take(&mut self, x: &[f64], frames: usize, down: usize) {
        if self.filled + frames > self.room {
            for phase in self.input.chunks_exact_mut(self.room) {
                phase.copy_within(self.filled - self.keep..self.filled, 0);
            }
            self.filled = self.keep;
        }
        for (i, x) in x.chunks(TILE * down).enumerate() {
            for (s, phase) in self.input.chunks_exact_mut(self.room).enumerate() {
                for (o, x) in phase[self.filled + i * TILE..].iter_mut().zip(x[s..].iter().step_by(down)) {
                    *o = clean(*x);
                }
            }
        }
        self.filled += frames;
    }

    /// All work of the only, or the smallest, stage.
    fn first_stage(&mut self, f: &Prepared<T>, out: &mut [f64]) {
        let (bank, line, n) = (&f.banks[0], &mut self.lines[0], f.blocks);
        let Stage { transform, block, .. } = bank.stage;
        let cells = transform / 8;
        let (input, room, filled) = (&self.input, self.room, self.filled);
        self.pool.each(&mut line.fresh, cells, |i, d| {
            let end = i / n * room + filled - (n - 1 - i % n) * block;
            forward(bank, f.overlap, &input[..end], d);
        });
        line.store();

        let group_cells = GROUP.min(f.up) * n * cells;
        let line = &self.lines[0];
        for first in (0..f.up.div_ceil(GROUP)).step_by(self.at_once) {
            let busy = self.at_once.min(f.up.div_ceil(GROUP) - first);
            self.pool.each(&mut self.results[..busy * group_cells], group_cells, |i, y| {
                let phases = GROUP.min(f.up - (first + i) * GROUP);
                multiply::<T>(&Work::new(bank, line, f.down, n), first + i, phases, 0..cells / STEP, y);
            });
            let phases = (busy * GROUP).min(f.up - first * GROUP);
            self.pool.each(&mut self.results[..phases * n * cells], cells, |_, d| bank.transform.inverse(d));
            for (i, y) in self.results[..busy * group_cells].chunks_exact(group_cells).enumerate() {
                let first = (first + i) * GROUP;
                let phases = GROUP.min(f.up - first);
                for (b, out) in out.chunks_exact_mut(block * f.up).enumerate() {
                    if self.ring.is_empty() {
                        interleave::<T, Shelf<T>>(&Shelf { y, blocks: n, block: b, cells }, (transform - block) / 4, out, f.up, first);
                    } else {
                        let from = if f.overlap == Overlap::Save { transform - block } else { 0 };
                        let size = self.ring.len() / f.up;
                        for r in 0..phases {
                            let y = &y[(r * n + b) * cells..][..cells];
                            add_to_ring::<T>(&mut self.ring[(first + r) * size..][..size], self.clock + b * block, y, from);
                        }
                    }
                }
            }
        }
    }

    /// This cycle's share of the work of a larger stage.
    fn larger_stage(&mut self, f: &Prepared<T>, i: usize) {
        let bank = &f.banks[i];
        let Stage { transform, block, offset, .. } = bank.stage;
        let (cells, cycle) = (transform / 8, f.banks[0].stage.block);
        // Cycles since the last block of this stage was complete.
        let now = self.clock.wrapping_add(cycle);
        let since = now % block / cycle;
        if now < block {
            return;
        }
        let line = &mut self.lines[i];
        let shelf = self.results.len() / f.banks.len();
        let y = &mut self.results[i * shelf..][..GROUP.min(f.up) * cells];
        let work = self.slices[i - 1].split(|s| matches!(s, Slice::Pause)).nth(since).unwrap();
        for slice in work {
            match *slice {
                Slice::Forward { phase } => {
                    let end = phase * self.room + self.filled - since * cycle;
                    forward(bank, f.overlap, &self.input[..end], &mut line.fresh[phase * cells..(phase + 1) * cells]);
                    if phase + 1 == f.down {
                        line.store();
                    }
                }
                Slice::Multiply { group, from, to } => {
                    let phases = GROUP.min(f.up - group * GROUP);
                    multiply::<T>(&Work::new(bank, line, f.down, 1), group, phases, from..to, y);
                }
                Slice::Inverse { member } => bank.transform.inverse(&mut y[member * cells..(member + 1) * cells]),
                Slice::Deliver { group } => {
                    let first = group * GROUP;
                    let phases = GROUP.min(f.up - first);
                    let from = if f.overlap == Overlap::Save { transform - block } else { 0 };
                    let start = now.wrapping_sub(since * cycle + block).wrapping_add(offset);
                    let size = self.ring.len() / f.up;
                    for r in 0..phases {
                        add_to_ring::<T>(&mut self.ring[(first + r) * size..][..size], start, &y[r * cells..][..cells], from);
                    }
                }
                Slice::Pause => {}
            }
        }
    }
}

/// Cuts the work of one block of a larger stage into as many slices as there are small blocks in the time it has.
fn slices<T: Real>(bank: &Bank<T>, up: usize, down: usize, cycle: usize) -> Vec<Slice> {
    let Stage { transform, block, partitions, .. } = bank.stage;
    let (count, steps) = (block / cycle, transform / 8 / STEP);
    // Rough costs in floating-point operations; they only decide where to pause.
    // SOURCE: own | docs/dsp/convolver-notes.md "Graded plans"
    let whole = 2.1 * transform as f64 * (transform as f64).log2();
    let mut work = vec![];
    work.extend((0..down).map(|phase| (Slice::Forward { phase }, whole)));
    for group in 0..up.div_ceil(GROUP) {
        let phases = GROUP.min(up - group * GROUP);
        let step = (8 * 4 * STEP * phases * down * partitions) as f64;
        let cuts = count.min(steps);
        work.extend((0..cuts).map(|i| {
            let (from, to) = (i * steps / cuts, (i + 1) * steps / cuts);
            (Slice::Multiply { group, from, to }, step * (to - from) as f64)
        }));
        work.extend((0..phases).map(|member| (Slice::Inverse { member }, whole)));
        work.push((Slice::Deliver { group }, (4 * phases * block) as f64));
    }
    let total: f64 = work.iter().map(|w| w.1).sum();
    let (mut list, mut done, mut pauses) = (vec![], 0.0, 0);
    for (slice, cost) in work {
        // A piece belongs to the slice in which its middle falls.
        while pauses + 1 < count && done + cost / 2.0 > total * (pauses + 1) as f64 / count as f64 {
            list.push(Slice::Pause);
            pauses += 1;
        }
        list.push(slice);
        done += cost;
    }
    list.extend((pauses + 1..count).map(|_| Slice::Pause));
    list
}

impl<T: Real> Line<T> {
    fn new(bank: &Bank<T>, down: usize, n: usize) -> Self {
        let Stage { transform, block, partitions, segment, .. } = bank.stage;
        let cells = transform / 8;
        let slots = (partitions - 1) * (segment / block) + n;
        let (past, layout) = if partitions == 1 {
            (0, Layout { step: STEP, phase: n * cells, slot: cells })
        } else {
            (down * slots * cells, Layout { step: down * slots * STEP, phase: slots * STEP, slot: STEP })
        };
        Line { fresh: touched(down * n * cells), past: touched(past), layout, slots, head: 0 }
    }

    /// Files the newest spectra in the long store.
    fn store(&mut self) {
        if self.past.is_empty() {
            return;
        }
        let Layout { step, phase, slot } = self.layout;
        let down = step / phase;
        let cells = self.past.len() / (down * self.slots);
        let n = self.fresh.len() / (down * cells);
        // `head` moves on first: the blocks of this cycle are head, head + 1, ...
        self.head = (self.head + n) % self.slots;
        for (i, d) in self.fresh.chunks_exact(cells).enumerate() {
            let at = i / n * phase + (self.head + i % n) % self.slots * slot;
            for (c, x) in d.chunks_exact(STEP).enumerate() {
                let at = at + c * step;
                self.past[at..at + STEP].copy_from_slice(x);
            }
        }
    }
}

/// Transforms the newest block of one input phase; `input` ends with it.
fn forward<T: Real>(bank: &Bank<T>, overlap: Overlap, input: &[f64], d: &mut [Cell<T>]) {
    let Stage { transform, block, .. } = bank.stage;
    let taken = if overlap == Overlap::Save { transform } else { block };
    let x = &input[input.len() - taken..];
    let (lower, upper) = x.split_at(taken.min(transform / 2));
    load_half::<T>(d, lower, false);
    load_half::<T>(d, upper, true);
    bank.transform.forward(d);
}

simd_fn! {
/// Writes samples, and zeros after them, into the real or the imaginary parts.
fn load_half<T: Real>(d: &mut [Cell<T>], x: &[f64], imaginary: bool) {
    let (full, empty) = d.split_at_mut(x.len() / 4);
    for (c, x) in full.iter_mut().zip(x.chunks_exact(4)) {
        let q = T::Quad::from_lanes([T::from_f64(x[0]), T::from_f64(x[1]), T::from_f64(x[2]), T::from_f64(x[3])]);
        if imaginary { c.im = q } else { c.re = q }
    }
    for c in empty {
        if imaginary { c.im = T::Quad::default() } else { c.re = T::Quad::default() }
    }
}
}

/// What [`multiply`] reads.
struct Work<'a, T: Real> {
    spectra: &'a [Cell<T>],
    line: &'a Line<T>,
    partitions: usize,
    span: usize,
    down: usize,
    blocks: usize,
    cells: usize,
}

impl<'a, T: Real> Work<'a, T> {
    fn new(bank: &'a Bank<T>, line: &'a Line<T>, down: usize, blocks: usize) -> Self {
        let Stage { transform, block, partitions, segment, .. } = bank.stage;
        Work { spectra: &bank.spectra, line, partitions, span: segment / block, down, blocks, cells: transform / 8 }
    }
}

simd_fn! {
/// Multiplies input spectra by the filter and adds up over partitions and input phases, for one group of output
/// phases and a range of steps. Results go to `y`: output phase, block, bins.
// SOURCE: public | uniformly partitioned convolution with a line of past spectra: A. Torger, A. Farina, "Real-time partitioned convolution for Ambiophonics surround sound", 2001
fn multiply<T: Real>(w: &Work<T>, group: usize, phases: usize, steps: std::ops::Range<usize>, y: &mut [Cell<T>]) {
    let line = w.line;
    let store = if line.past.is_empty() { &line.fresh[..] } else { &line.past[..] };
    let one = STEP * w.partitions;
    let base = group * GROUP * w.down * w.partitions * w.cells;
    // One partition further into the filter is `span` blocks back in time, on a ring.
    let back = line.slots - w.span % line.slots;
    for c in steps {
        for r in 0..phases {
            let h = &w.spectra[base + (c * phases + r) * w.down * one..][..w.down * one];
            for b in 0..w.blocks {
                let newest = (line.head + b) % line.slots;
                let mut total = [Cell::<T>::default(); STEP];
                for (s, h) in h.chunks_exact(one).enumerate() {
                    let x = &store[c * line.layout.step + s * line.layout.phase..];
                    let mut slot = newest;
                    for h in h.chunks(STEP * RUN) {
                        let mut sum = [Cell::<T>::default(); STEP];
                        for h in h.chunks_exact(STEP) {
                            let x = &x[slot * line.layout.slot..][..STEP];
                            for i in 0..STEP {
                                let (h, x) = (h[i], x[i]);
                                sum[i].re = h.re.mul_add(x.re, sum[i].re);
                                sum[i].im = h.re.mul_add(x.im, sum[i].im);
                                sum[i].re = (-h.im).mul_add(x.im, sum[i].re);
                                sum[i].im = h.im.mul_add(x.re, sum[i].im);
                            }
                            slot += back;
                            if slot >= line.slots { slot -= line.slots }
                        }
                        for i in 0..STEP {
                            total[i] = total[i] + sum[i];
                        }
                    }
                }
                let at = (r * w.blocks + b) * w.cells + c * STEP;
                y[at..at + STEP].copy_from_slice(&total);
            }
        }
    }
}
}

/// Something that holds finished samples, four in a row at a time.
trait Source<T: Real> {
    /// Samples `4 q .. 4 q + 4` of member `r` of the group.
    fn quad(&self, r: usize, q: usize) -> T::Quad;
}

/// Results as the inverse transform leaves them.
struct Shelf<'a, T: Real> {
    y: &'a [Cell<T>],
    blocks: usize,
    block: usize,
    cells: usize,
}

impl<T: Real> Source<T> for Shelf<'_, T> {
    #[inline(always)]
    fn quad(&self, r: usize, q: usize) -> T::Quad {
        let at = (r * self.blocks + self.block) * self.cells;
        if q < self.cells { self.y[at + q].re } else { self.y[at + q - self.cells].im }
    }
}

struct Ring<'a, T: Real> {
    ring: &'a [T::Quad],
    size: usize,
    first: usize,
}

impl<T: Real> Source<T> for Ring<'_, T> {
    #[inline(always)]
    fn quad(&self, r: usize, q: usize) -> T::Quad {
        self.ring[(self.first + r) * self.size + q]
    }
}

simd_fn! {
/// Writes the samples of one group, from quad `from` on, to the output; the group starts at output phase `first`.
fn interleave<T: Real, S: Source<T>>(source: &S, from: usize, out: &mut [f64], up: usize, first: usize) {
    if up == 1 {
        for (i, o) in out.chunks_exact_mut(4).enumerate() {
            o.copy_from_slice(&T::round(source.quad(0, from + i)).0);
        }
    } else if up - first >= GROUP {
        for (i, o) in out.chunks_exact_mut(4 * up).enumerate() {
            let q = from + i;
            let m = [T::round(source.quad(0, q)), T::round(source.quad(1, q)), T::round(source.quad(2, q)), T::round(source.quad(3, q))];
            let m = F4::transpose(m);
            for k in 0..4 {
                o[k * up + first..][..4].copy_from_slice(&m[k].0);
            }
        }
    } else {
        for r in 0..up - first {
            for (i, o) in out.chunks_exact_mut(4 * up).enumerate() {
                let v = T::round(source.quad(r, from + i)).0;
                for k in 0..4 {
                    o[k * up + first + r] = v[k];
                }
            }
        }
    }
}
}

/// Adds the samples of one result, from number `from` on, to the ring of its output phase, starting at frame `start`.
fn add_to_ring<T: Real>(ring: &mut [T::Quad], start: usize, y: &[Cell<T>], from: usize) {
    let (cells, size) = (y.len(), ring.len());
    let (mut q, mut at) = (from / 4, start / 4 % size);
    while q < 2 * cells {
        let i = q % cells;
        let run = (cells - i).min(size - at);
        add::<T>(&mut ring[at..at + run], &y[i..i + run], q >= cells);
        q += run;
        at = (at + run) % size;
    }
}

simd_fn! {
fn add<T: Real>(ring: &mut [T::Quad], y: &[Cell<T>], imaginary: bool) {
    for (o, c) in ring.iter_mut().zip(y) {
        *o = *o + if imaginary { c.im } else { c.re };
    }
}
}

/// Seconds for one product of four bins when the spectra of the filter take `bytes`.
pub(crate) fn time_products<T: Real>(bytes: usize) -> f64 {
    let cells = 64;
    let partitions = (bytes / (GROUP * cells * std::mem::size_of::<Cell<T>>())).max(1);
    let stage = Stage { transform: 8 * cells, block: 4 * cells, partitions, segment: 4 * cells, offset: 0 };
    let bank = Bank { stage, transform: Transform::<T>::new(stage.transform), spectra: touched(GROUP * partitions * cells) };
    let line = Line::new(&bank, 1, 1);
    let work = Work::new(&bank, &line, 1, 1);
    let mut y = touched::<Cell<T>>(GROUP * cells);
    crate::measure::time(|| multiply::<T>(&work, 0, GROUP, 0..cells / STEP, &mut y)) / (GROUP * partitions * cells) as f64
}

/// Seconds to bring one output sample to its place.
pub(crate) fn time_delivery<T: Real>() -> f64 {
    let (up, cells) = (16, 1024);
    let y = touched::<Cell<T>>(GROUP * cells);
    let mut out = touched::<f64>(4 * cells * up);
    let time = crate::measure::time(|| {
        for first in (0..up).step_by(GROUP) {
            interleave::<T, Shelf<T>>(&Shelf { y: &y, blocks: 1, block: 0, cells }, cells, &mut out, up, first);
        }
    });
    time / out.len() as f64
}
