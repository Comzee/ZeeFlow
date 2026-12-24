// SPDX-License-Identifier: MIT
//! One channel of music through a filter: collects blocks, has them computed, and changes between card and processor
//! without a trace in the sound.
//!
//! Why the change is not heard: a cycle's output depends on the input alone, never on earlier output, and the input is
//! kept here. So card and processor can take turns cycle by cycle. Their results differ by rounding only, some 300 dB
//! below full scale.

use crate::{
    host::{replay_cycles, HostChain, Stage},
    worker::{Lane, Worker, DONE, SLOTS},
};
use dsp_api::{Process, Resampler};
use std::{sync::{atomic::Ordering::*, Arc}, thread, time::{Duration, Instant}};

/// Punctual results in a row after which a card that was late is waited for again.
// SOURCE: own | docs/dsp/graphics-card-notes.md "The audio side"
const TRUST_AFTER: u32 = 8;

/// Larger input values are cut to this (+120 dB re full scale), so that one broken sample cannot drown its block.
// SOURCE: own | docs/dsp/graphics-card-notes.md "Bad input and bad results"
const LARGEST_INPUT: f64 = (1u32 << 20) as f64;

/// A result is refused if a sample is above what this input and this filter can give, times this.
const ROUNDING: f64 = 1.0 + 1e-9;

/// Whether every sample is a number no larger than `limit`. In pieces, so that the compiler can take several at a time.
fn plausible(y: &[f64], limit: f64) -> bool {
    y.chunks(256).all(|c| c.iter().fold(true, |ok, v| ok & (v.abs() <= limit)))
}

/// Who computed how much.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Cycles taken from the card.
    pub card: u64,
    /// Cycles computed by the processor.
    pub processor: u64,
    /// Cycles for which the card's result was expected and did not come in time.
    pub late: u64,
    /// Input samples that were not a number, infinite or far too large, and were replaced.
    pub repaired: u64,
    /// Cycles from the card that held impossible values and were computed again. After the first one the channel keeps
    /// to the processor.
    pub refused: u64,
}

/// One channel of a filter. [`Resampler`] for any ratio, [`Process`] when the rates are equal.
pub struct Channel {
    host: HostChain,
    card: Option<CardSide>,
    /// One old block, then the cycle being filled.
    input: Vec<f64>,
    old: usize,
    filled: usize,
    output: Vec<f64>,
    /// Cycles taken in.
    cycle: i64,
    counts: Counts,
    /// For `flush`: stages as (taps, up, down), samples in, samples out.
    lengths: Vec<(u64, u64, u64)>,
    taken: u64,
    given: u64,
    /// Group delay of the filter in output samples.
    centre: f64,
    /// Cycles until the filter has seen all the input it remembers.
    memory: i64,
    /// The largest input so far, and the most the filter can make of an input of 1.
    peak: f64,
    gain: f64,
    /// For `Process`: output waiting to be fetched, a ring.
    ready: Vec<f64>,
    read: usize,
}

/// The audio side of the card.
struct CardSide {
    lane: Arc<Lane>,
    worker: Worker,
    next_slot: usize,
    /// Slot and cycle handed over last, and when.
    last: Option<(usize, i64, Instant)>,
    /// First cycle since when the card has seen all input; `i64::MAX` if none.
    unbroken_since: i64,
    /// Cycles after a gap until its state is complete.
    warm_up: i64,
    trusted: bool,
    punctual: u32,
    period: Duration,
    patience: Duration,
}

pub(crate) struct Setup<'a> {
    pub stages: &'a [Arc<Stage>],
    pub centre: f64,
    pub card: Option<(Arc<Lane>, Worker)>,
    /// Time one cycle of music lasts; zero if the rate is not known.
    pub period: Duration,
    pub patience: Duration,
}

impl CardSide {
    fn reset(&mut self) { self.last = None; self.unbroken_since = i64::MAX; }

    /// Whether the card's result for `cycle` is right.
    fn complete(&self, cycle: i64) -> bool {
        self.unbroken_since == 0 || (self.unbroken_since != i64::MAX && cycle - self.unbroken_since >= self.warm_up)
    }

    fn note_time(&mut self, slot: usize) {
        self.punctual = if self.lane.slots[slot].took.load(Relaxed) <= self.period.max(self.patience).as_nanos() as u64 { self.punctual + 1 } else { 0 };
        if self.punctual >= TRUST_AFTER { self.trusted = true; }
    }

    fn submit(&mut self, cycle: i64, input: &[f64]) {
        // Results nobody waited for any more: they still tell how the card is doing.
        let expected = self.last.map(|l| l.0);
        for s in 0..SLOTS {
            if Some(s) != expected && self.lane.slots[s].state.load(Acquire) == DONE { self.note_time(s); self.lane.free(s); }
        }
        let unbroken = self.last.is_some_and(|(_, c, _)| c == cycle - 1);
        let since = if unbroken { self.unbroken_since } else { cycle };
        let wanted = since == 0 || cycle - since >= self.warm_up;
        let now = Instant::now();
        if self.lane.submit(self.next_slot, input, cycle == 0, wanted, now) {
            self.last = Some((self.next_slot, cycle, now));
            self.unbroken_since = since;
            self.next_slot = (self.next_slot + 1) % SLOTS;
        }
    }

    /// Waits for a slot, if waiting is worth it. Sleeping here is the only system call on the audio side, and it happens
    /// only when the caller is ahead of the card.
    fn wait(&mut self, slot: usize, since: Instant) -> bool {
        let done = |lane: &Lane| lane.slots[slot].state.load(Acquire) == DONE;
        if done(&self.lane) { return true; }
        if !self.trusted { return false; }
        let mut looks = 0u32;
        while !self.lane.lost.load(Acquire) && since.elapsed() < self.period + self.patience {
            if done(&self.lane) { return true; }
            looks += 1;
            if looks < 200 { std::hint::spin_loop() } else { thread::sleep(Duration::from_micros(20)) }
        }
        done(&self.lane)
    }
}

impl Channel {
    pub(crate) fn new(setup: Setup) -> Channel {
        let (first, last) = (setup.stages[0].layout, setup.stages[setup.stages.len() - 1].layout);
        let old = first.block * first.down;
        let warm_first = (first.memory_blocks() - 1).div_ceil(first.blocks_per_cycle);
        let warm_second = setup.stages.get(1).map_or(0, |s| replay_cycles(&s.layout));
        let mut channel = Channel {
            host: HostChain::new(setup.stages),
            card: setup.card.map(|(lane, worker)| CardSide {
                lane, worker, next_slot: 0, last: None, unbroken_since: i64::MAX, warm_up: (warm_first + warm_second) as i64,
                trusted: true, punctual: 0, period: setup.period, patience: setup.patience,
            }),
            input: vec![0.0; old + first.cycle_in()],
            old,
            filled: 0,
            output: vec![0.0; last.cycle_out()],
            cycle: 0,
            counts: Counts::default(),
            lengths: setup.stages.iter().map(|s| (s.layout.taps as u64, s.layout.up as u64, s.layout.down as u64)).collect(),
            taken: 0,
            given: 0,
            centre: setup.centre,
            memory: (warm_first + warm_second) as i64,
            peak: 0.0,
            gain: setup.stages.iter().map(|s| s.gain).product(),
            ready: Vec::new(),
            read: 0,
        };
        if first.up == first.down && channel.lengths.len() == 1 { channel.ready = vec![0.0; 2 * first.cycle_out()]; }
        channel
    }

    /// Source samples taken in per cycle.
    pub fn cycle_in(&self) -> usize { self.input.len() - self.old }
    /// Output samples per cycle.
    pub fn cycle_out(&self) -> usize { self.output.len() }

    /// The most source samples that are held back at any time: one cycle that is filling, and, with a card, one that
    /// the card is working on. The filter's own delay comes on top.
    pub fn lag(&self) -> usize { self.cycle_in() * if self.card.is_some() { 2 } else { 1 } - 1 }

    pub fn counts(&self) -> Counts { self.counts }

    /// Whether the last cycle came from the card, or will.
    pub fn on_card(&self) -> bool {
        self.card.as_ref().is_some_and(|c| c.trusted && self.counts.refused == 0 && !c.lane.lost.load(Acquire) && c.complete(self.cycle.max(1) - 1))
    }

    /// Computes one cycle on the processor in the middle of made-up music, with every old block transformed anew, and returns
    /// the time: what a sudden change to the processor costs. Also brings all memory it needs into place. Call it before the
    /// music starts; it resets the channel.
    pub fn rehearse(&mut self) -> Duration {
        for (i, x) in self.input.iter_mut().enumerate() { *x = (i % 7) as f64 * 1e-3; }
        // Once with little behind it, to touch the memory, then after as many cycles as the filter remembers.
        let mut time = Duration::ZERO;
        for cycle in 0..=self.memory + 1 {
            self.host.push(&self.input[self.old..]);
            if cycle != 0 && cycle != self.memory + 1 { continue; }
            let start = Instant::now();
            self.host.run(cycle, &mut self.output);
            time = start.elapsed();
        }
        self.reset_state();
        time
    }

    /// Takes in samples until a cycle is full. Returns how many it took.
    fn fill(&mut self, input: &[f64]) -> usize {
        let n = input.len().min(self.cycle_in() - self.filled);
        for (to, &x) in self.input[self.old + self.filled..][..n].iter_mut().zip(input) {
            // Written so that a value that is not a number fails the comparison.
            *to = if x.abs() <= LARGEST_INPUT { x } else {
                self.counts.repaired += 1;
                if x.is_finite() { LARGEST_INPUT.copysign(x) } else { 0.0 }
            };
            self.peak = self.peak.max(to.abs());
        }
        self.filled += n;
        n
    }

    /// A cycle is full: has it computed and gives out the cycle that is due.
    fn turn(&mut self, mut emit: impl FnMut(&[f64])) {
        let cycle = self.cycle;
        self.cycle += 1;
        self.filled = 0;
        self.host.push(&self.input[self.old..]);
        let Some(card) = &mut self.card else {
            self.host.run(cycle, &mut self.output);
            self.counts.processor += 1;
            return emit(&self.output);
        };
        // The cycle before is due. It is fetched after the new one is handed over, so the card never runs dry.
        let due = card.last.filter(|l| l.1 == cycle - 1 && card.complete(cycle - 1) && self.counts.refused == 0);
        if !card.lane.lost.load(Acquire) { card.submit(cycle, &self.input); }
        let len = self.input.len();
        self.input.copy_within(len - self.old.., 0);
        if cycle == 0 { return; }
        if let Some((slot, _, since)) = due {
            if card.wait(slot, since) {
                card.note_time(slot);
                let good = plausible(card.lane.result(slot), self.peak * self.gain * ROUNDING);
                if good { emit(card.lane.result(slot)); self.counts.card += 1; } else { self.counts.refused += 1; }
                card.lane.free(slot);
                if good { return; }
            } else {
                card.trusted = false;
                card.punctual = 0;
                self.counts.late += 1;
            }
        }
        self.host.run(cycle - 1, &mut self.output);
        self.counts.processor += 1;
        emit(&self.output);
    }

    /// All output samples that `taken` input samples lead to: up to the last one a tap reaches.
    fn whole_length(&self) -> u64 {
        self.lengths.iter().fold(self.taken, |n, &(taps, up, down)| if n == 0 { 0 } else { ((n - 1) * up + taps - 1) / down + 1 })
    }

    fn reset_state(&mut self) {
        self.host.reset();
        if let Some(card) = &mut self.card { card.reset(); }
        self.input.fill(0.0);
        self.peak = 0.0;
        self.ready.fill(0.0);
        (self.filled, self.cycle, self.taken, self.given, self.read) = (0, 0, 0, 0, 0);
    }
}

impl Drop for Channel {
    fn drop(&mut self) { if let Some(card) = &self.card { card.worker.close(card.lane.clone()); } }
}

impl Resampler for Channel {
    fn process(&mut self, mut input: &[f64], output: &mut Vec<f64>) {
        self.taken += input.len() as u64;
        let before = output.len();
        while !input.is_empty() {
            input = &input[self.fill(input)..];
            if self.filled == self.cycle_in() { self.turn(|y| output.extend_from_slice(y)); }
        }
        self.given += (output.len() - before) as u64;
    }

    /// Gives out everything up to the last sample that a tap reaches, and resets.
    fn flush(&mut self, output: &mut Vec<f64>) {
        let whole = self.whole_length();
        while self.given < whole {
            let before = output.len();
            self.input[self.old + self.filled..].fill(0.0);
            self.turn(|y| output.extend_from_slice(y));
            let extra = (self.given + (output.len() - before) as u64).saturating_sub(whole);
            output.truncate(output.len() - extra as usize);
            self.given += (output.len() - before) as u64;
        }
        self.reset_state();
    }

    fn reset(&mut self) { self.reset_state() }

    fn max_output(&self, input_len: usize) -> usize { (self.filled + input_len) / self.cycle_in() * self.cycle_out() }

    /// The filter's group delay. The output has no extra silence at its start; how far it runs behind is [`Channel::lag`].
    fn delay(&self) -> f64 { self.centre }
}

impl Process for Channel {
    /// Only for filters with equal rates.
    fn process(&mut self, block: &mut [f64]) {
        assert!(!self.ready.is_empty(), "Process needs a single stage with equal rates; use Resampler");
        // Output k leaves when input k + lag has come in. When a cycle fills up, the first output it brings is due with
        // the very last sample taken in, with and without a card; so that is where the ring is written.
        let (cycle, size) = (self.cycle_in(), self.ready.len());
        let mut rest = block;
        while !rest.is_empty() {
            let n = rest.len().min(cycle - self.filled);
            let (now, later) = rest.split_at_mut(n);
            self.fill(now);
            if self.filled == cycle {
                let mut at = (self.read + n - 1) % size;
                let mut ready = std::mem::take(&mut self.ready);
                self.turn(|y| for v in y { ready[at] = *v; at = (at + 1) % size; });
                self.ready = ready;
            }
            for v in now { *v = std::mem::take(&mut self.ready[self.read]); self.read = (self.read + 1) % size; }
            rest = later;
        }
    }

    fn reset(&mut self) { self.reset_state() }

    /// Lag of the blocks plus the filter's own delay.
    fn delay(&self) -> usize { self.lag() + self.centre.round() as usize }
}
