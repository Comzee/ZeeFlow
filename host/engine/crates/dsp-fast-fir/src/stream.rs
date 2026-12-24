// SPDX-License-Identifier: MIT
//! The parts a player uses: a prepared filter, and one running object per channel.

use dsp_api::{Fir, Process, Resampler};
use crate::direct::{Direct, Taps};
use crate::engine::{touched, Blocks, Prepared};
use crate::num::Real;
use crate::plan::Plan;
use crate::pool::Pool;
use std::sync::Arc;

/// A FIR filter made ready to run by one [`Plan`], in precision `T`: `f64`, or [`Dd<f64>`](crate::num::Dd) for
/// results that are correct to the last bit. Prepare it once and share it between channels.
pub struct FastFir<T: Real = f64> {
    kind: Kind<T>,
    plan: Plan,
    taps: usize,
    centre: f64,
    threads: usize,
}

enum Kind<T: Real> {
    Direct(Arc<Taps<T>>),
    Blocks(Arc<Prepared<T>>),
}

impl<T: Real> FastFir<T> {
    /// `threads` is how many threads each channel may use for one cycle; 1 is right unless a single channel is too
    /// much for one core. They share out the transforms and the groups of output phases, so a filter with equal
    /// rates and one block per cycle has nothing to share out, and a graded plan always runs on one thread.
    pub fn new(fir: &Fir, plan: Plan, threads: usize) -> Result<Self, String> {
        if fir.up == 0 || fir.down == 0 || fir.taps.is_empty() {
            return Err(format!("filter '{}': needs taps, and rates above zero", fir.name));
        }
        // SOURCE: own | convolver-notes.md "Dimensions". Bound padded rows and validate delay before making a channel.
        if !(0.0..fir.taps.len() as f64).contains(&fir.centre) || fir.up > 1 << 24 {
            return Err("invalid centre or too many phases".into());
        }
        if !fir.taps.iter().all(|h| h.abs() < 1e100) {
            return Err(format!("filter '{}': a tap is not a usable number", fir.name));
        }
        let kind = match plan {
            Plan::Direct => Kind::Direct(Arc::new(Taps::new(fir))),
            _ => Kind::Blocks(Arc::new(Prepared::new(fir, &plan, &mut Pool::new(threads))?)),
        };
        Ok(FastFir { kind, plan, taps: fir.taps.len(), centre: fir.centre, threads })
    }

    pub fn plan(&self) -> Plan {
        self.plan
    }

    /// Memory shared by all channels, in bytes.
    pub fn bytes(&self) -> usize {
        match &self.kind {
            Kind::Direct(t) => t.bytes(),
            Kind::Blocks(p) => p.bytes(),
        }
    }

    fn rates(&self) -> (usize, usize) {
        match &self.kind {
            Kind::Direct(t) => (t.up, t.down),
            Kind::Blocks(p) => (p.up, p.down),
        }
    }

    fn core(&self) -> Core<T> {
        match &self.kind {
            Kind::Direct(t) => Core::Direct(Direct::new(t.clone())),
            Kind::Blocks(p) => Core::Blocks(Box::new(Blocks::new(p.clone(), self.threads))),
        }
    }

    /// One channel, as a rate converter. Output sample `n` is the sum over the zero-stuffed input at `n * down`.
    pub fn converter(&self) -> Converter<T> {
        let (up, down) = self.rates();
        let core = self.core();
        let pending = touched(core.input_len(down));
        Converter { core, up, down, taps: self.taps, centre: self.centre, pending, have: 0, taken: 0, given: 0 }
    }

    /// One channel, in place at one rate. Fails if the filter changes the rate.
    pub fn same_rate(&self) -> Result<SameRate<T>, String> {
        if self.rates() != (1, 1) {
            return Err("this filter changes the sample rate".into());
        }
        let core = self.core();
        let wait = core.input_len(1);
        Ok(SameRate { core, centre: self.centre, pending: touched(wait), ready: touched(wait), at: 0 })
    }
}

enum Core<T: Real> {
    Direct(Direct<T>),
    Blocks(Box<Blocks<T>>),
}

impl<T: Real> Core<T> {
    /// Input samples of one cycle; 0 if there are no cycles.
    fn input_len(&self, down: usize) -> usize {
        match self {
            Core::Direct(_) => 0,
            Core::Blocks(b) => b.frames() * down,
        }
    }

    fn reset(&mut self) {
        match self {
            Core::Direct(d) => d.reset(),
            Core::Blocks(b) => b.reset(),
        }
    }

    fn bytes(&self) -> usize {
        match self {
            Core::Direct(d) => d.bytes(),
            Core::Blocks(b) => b.bytes(),
        }
    }
}

/// One channel of a rate converter. Never allocates in `process` if the output has room.
pub struct Converter<T: Real = f64> {
    core: Core<T>,
    up: usize,
    down: usize,
    taps: usize,
    centre: f64,
    /// Input waiting for a cycle to fill.
    pending: Vec<f64>,
    have: usize,
    taken: u64,
    given: u64,
}

impl<T: Real> Converter<T> {
    /// Input samples collected before output appears. This is waiting time, not a shift of the signal.
    pub fn wait(&self) -> usize {
        self.pending.len()
    }

    /// Memory of this channel, in bytes.
    pub fn bytes(&self) -> usize {
        self.core.bytes() + 8 * self.pending.len()
    }

    /// Output samples of the whole stream so far, tail included.
    fn total(&self) -> u64 {
        match self.taken {
            0 => 0,
            n => (((n - 1) as u128 * self.up as u128 + self.taps as u128).div_ceil(self.down as u128)) as u64,
        }
    }

    fn run_pending(&mut self, output: &mut Vec<f64>) {
        let Core::Blocks(b) = &mut self.core else { return };
        let n = b.frames() * self.up;
        output.resize(output.len() + n, 0.0);
        let at = output.len() - n;
        b.cycle(&self.pending, &mut output[at..]);
        self.given += n as u64;
        self.have = 0;
    }
}

impl<T: Real> Resampler for Converter<T> {
    fn process(&mut self, mut input: &[f64], output: &mut Vec<f64>) {
        self.taken += input.len() as u64;
        if let Core::Direct(d) = &mut self.core {
            let before = output.len();
            input.iter().for_each(|&x| d.push(x, |y| output.push(y)));
            self.given += (output.len() - before) as u64;
            return;
        }
        while !input.is_empty() {
            let n = input.len().min(self.pending.len() - self.have);
            self.pending[self.have..self.have + n].copy_from_slice(&input[..n]);
            self.have += n;
            input = &input[n..];
            if self.have == self.pending.len() {
                self.run_pending(output);
            }
        }
    }

    /// Gives everything that is left, so that the stream is the complete convolution, and starts afresh. A filter with
    /// fewer taps than `up` ends in the zeros between two inputs; those that were given out already are not taken back.
    fn flush(&mut self, output: &mut Vec<f64>) {
        let total = self.total().max(self.given);
        while self.given < total {
            if let Core::Direct(d) = &mut self.core {
                let before = output.len();
                d.push(0.0, |y| output.push(y));
                self.given += (output.len() - before) as u64;
            } else {
                self.pending[self.have..].fill(0.0);
                self.run_pending(output);
            }
        }
        output.truncate(output.len() - (self.given - total) as usize);
        self.reset();
    }

    fn reset(&mut self) {
        self.core.reset();
        (self.have, self.taken, self.given) = (0, 0, 0);
    }

    fn max_output(&self, input_len: usize) -> usize {
        match self.pending.len() {
            0 => (input_len * self.up).div_ceil(self.down),
            n => (n - 1 + input_len) / n * (n / self.down * self.up),
        }
    }

    /// Where the centre of the filter lies.
    fn delay(&self) -> f64 {
        self.centre / self.down as f64
    }
}

/// One channel of a filter at one rate, in place.
pub struct SameRate<T: Real = f64> {
    core: Core<T>,
    centre: f64,
    pending: Vec<f64>,
    ready: Vec<f64>,
    at: usize,
}

impl<T: Real> SameRate<T> {
    /// Samples by which the block processing alone delays the signal.
    pub fn wait(&self) -> usize {
        self.pending.len()
    }

    /// Memory of this channel, in bytes.
    pub fn bytes(&self) -> usize {
        self.core.bytes() + 16 * self.pending.len()
    }
}

impl<T: Real> Process for SameRate<T> {
    fn process(&mut self, block: &mut [f64]) {
        let b = match &mut self.core {
            Core::Direct(d) => return block.iter_mut().for_each(|v| d.push(*v, |y| *v = y)),
            Core::Blocks(b) => b,
        };
        let mut rest = block;
        while !rest.is_empty() {
            let n = rest.len().min(self.pending.len() - self.at);
            let (now, later) = rest.split_at_mut(n);
            self.pending[self.at..self.at + n].copy_from_slice(now);
            now.copy_from_slice(&self.ready[self.at..self.at + n]);
            self.at += n;
            rest = later;
            if self.at == self.pending.len() {
                b.cycle(&self.pending, &mut self.ready);
                self.at = 0;
            }
        }
    }

    fn reset(&mut self) {
        self.core.reset();
        self.ready.fill(0.0);
        self.at = 0;
    }

    /// The whole delay: the waiting time and the centre of the filter.
    fn delay(&self) -> usize {
        self.pending.len() + self.centre.round() as usize
    }
}
