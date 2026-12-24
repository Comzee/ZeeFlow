// SPDX-License-Identifier: MIT
//! A card made of software, with trouble on request, so that everything around the kernels can be tested anywhere.
use dsp_card::{board::*, host::{HostChain, Stage}, OpenBoard};
use std::{sync::{atomic::{AtomicU64, Ordering::*}, Arc}, thread, time::{Duration, Instant}};

/// Knobs the test turns while the music plays. Times in microseconds.
#[derive(Default)]
pub struct Knobs {
    /// Time a cycle takes on the card.
    pub delay: AtomicU64,
    /// Time every call to the card blocks.
    pub hang: AtomicU64,
    /// Not 0: every call fails.
    pub dead: AtomicU64,
    /// Free memory in bytes; 0 = plenty.
    pub memory: AtomicU64,
    pub started: AtomicU64,
    /// The next result is spoilt: 1 = with something that is not a number, 2 = with a value far too large.
    pub spoil: AtomicU64,
}

pub fn soft_card(knobs: &Arc<Knobs>) -> OpenBoard {
    let k = knobs.clone();
    Box::new(move || Ok(Box::new(Soft(k))))
}

struct Soft(Arc<Knobs>);
struct SoftChain { knobs: Arc<Knobs>, channels: Vec<HostChain>, cycle: Vec<i64>, last: Vec<Vec<f64>>, end: Vec<Vec<Instant>>, input: (usize, usize), output: usize }

fn alive(k: &Knobs) -> Result<(), CardError> {
    thread::sleep(Duration::from_micros(k.hang.load(Relaxed)));
    if k.dead.load(Relaxed) == 0 { Ok(()) } else { Err(CardError("the soft card is dead".into())) }
}

impl Board for Soft {
    fn bytes(&self, stages: &[Arc<Stage>], _: usize) -> u64 { stages.iter().map(|s| s.layout.spectra_bytes() as u64).sum() }
    fn free_bytes(&self) -> Result<u64, CardError> { Ok(match self.0.memory.load(Relaxed) { 0 => u64::MAX, m => m }) }
    fn open(&mut self, stages: &[Arc<Stage>], channels: usize, slots: usize) -> Result<Box<dyn BoardChain>, CardError> {
        let (first, last) = (stages[0].layout, stages[stages.len() - 1].layout);
        Ok(Box::new(SoftChain {
            knobs: self.0.clone(),
            channels: (0..channels).map(|_| HostChain::new(stages)).collect(),
            cycle: vec![0; channels],
            last: vec![vec![0.0; first.block * first.down]; channels],
            end: vec![vec![Instant::now(); slots]; channels],
            input: (first.block * first.down, first.cycle_in()),
            output: last.cycle_out(),
        }))
    }
    fn drill(&mut self, _: Drill) -> Result<(), CardError> { Err(CardError("drill".into())) }
}

impl BoardChain for SoftChain {
    unsafe fn start(&mut self, channel: usize, slot: usize, input: *const f64, output: *mut f64, fresh: bool) -> Result<(), CardError> {
        alive(&self.knobs)?;
        self.knobs.started.fetch_add(1, Relaxed);
        let chain = &mut self.channels[channel];
        // SAFETY: the contract of the trait.
        let (old, new) = unsafe { std::slice::from_raw_parts(input, self.input.0 + self.input.1) }.split_at(self.input.0);
        let last = &mut self.last[channel];
        if fresh { chain.reset(); self.cycle[channel] = 0; }
        // Like the real card, this one gets one old block with every cycle, but knows nothing else about cycles it
        // never got: after a gap its first outputs are wrong.
        else if last != old {
            let mut gap = vec![0.0; self.input.1];
            gap[self.input.1 - old.len()..].copy_from_slice(old);
            chain.push(&gap);
            self.cycle[channel] += 1;
        }
        last.copy_from_slice(&new[new.len() - old.len()..]);
        chain.push(new);
        if !output.is_null() {
            // SAFETY: as above.
            let out = unsafe { std::slice::from_raw_parts_mut(output, self.output) };
            chain.run(self.cycle[channel], out);
            match self.knobs.spoil.swap(0, Relaxed) { 0 => {} 1 => out[self.output / 2] = f64::NAN, _ => out[self.output - 1] = 1e9 }
        }
        self.cycle[channel] += 1;
        self.end[channel][slot] = Instant::now() + Duration::from_micros(self.knobs.delay.load(Relaxed));
        Ok(())
    }
    fn poll(&mut self, channel: usize, slot: usize) -> Result<bool, CardError> {
        alive(&self.knobs)?;
        Ok(Instant::now() >= self.end[channel][slot])
    }
}
