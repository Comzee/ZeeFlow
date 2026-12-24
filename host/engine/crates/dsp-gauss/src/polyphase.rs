// SPDX-License-Identifier: MIT
//! A plain polyphase rate converter in the time domain.
//!
//! [`crate::Follow`] is built on it, because its taps change while it runs. The fixed filters run on the engine's shared
//! convolver; [`Polyphase`] serves them in the tests, as the second stage of `Follow`, and where a short delay counts.

use dsp_api::{Fir, Resampler};

/// Samples outside this range, infinities and NaN are taken as silence, so that no sum can overflow.
// SOURCE: own | docs/dsp/gauss-notes.md "Extreme inputs"
// SOURCE: own | match dsp-convolver/src/kernels.rs, docs/dsp/resampling.md "Garbage in"
const LARGEST: f64 = 1e12;
const SMALLEST: f64 = 1e-100;

/// Longer inputs are taken in pieces of this many samples. The output does not depend on it.
pub(crate) const BLOCK: usize = 1024;

pub(crate) fn finite(x: f64) -> f64 {
    if x.abs() >= SMALLEST && x.abs() <= LARGEST { x } else { 0.0 }
}

// SOURCE: common | dot product with eight running sums, which the compiler turns into vector code
pub fn dot(a: &[f64], b: &[f64]) -> f64 {
    let mut sums = [0.0; 8];
    let (a8, b8) = (a.chunks_exact(8), b.chunks_exact(8));
    let rest: f64 = a8.remainder().iter().zip(b8.remainder()).map(|(x, y)| x * y).sum();
    for (x, y) in a8.zip(b8) {
        for i in 0..8 {
            sums[i] += x[i] * y[i];
        }
    }
    sums.iter().sum::<f64>() + rest
}

/// Taps sorted by phase and turned round, ready for [`dot`].
pub struct Table {
    pub rows: usize,
    pub width: usize,
    taps: Vec<f64>,
}

impl Table {
    pub fn new(taps: &[f64], up: usize) -> Table {
        let width = taps.len().div_ceil(up);
        let mut sorted = vec![0.0; width * up];
        for (i, &h) in taps.iter().enumerate() {
            sorted[i % up * width + width - 1 - i / up] = h;
        }
        Table { rows: up, width, taps: sorted }
    }

    pub fn row(&self, phase: usize) -> &[f64] {
        &self.taps[phase * self.width..][..self.width]
    }
}

/// The recent input, and where the next output lies in it.
// SOURCE: common | polyphase resampler: output m uses phase (m down) mod up and input floor(m down / up) (Crochiere & Rabiner)
pub struct Clock {
    up: usize,
    down: usize,
    width: usize,
    taps: usize,
    held: Vec<f64>,
    ahead: usize,
    phase: usize,
    fed: u64,
    made: u64,
}

impl Clock {
    pub fn new(up: usize, down: usize, taps: usize) -> Clock {
        let width = taps.div_ceil(up);
        Clock { up, down, width, taps, held: vec![0.0; width - 1 + BLOCK], ahead: 0, phase: 0, fed: 0, made: 0 }
    }

    /// Takes the input and calls `sum(phase, window, index)` once per output, `index` being the newest sample's place in
    /// `input`.
    pub fn run(&mut self, input: &[f64], output: &mut Vec<f64>, mut sum: impl FnMut(usize, &[f64], usize) -> f64) {
        for (b, block) in input.chunks(BLOCK).enumerate() {
            let old = self.width - 1;
            for (slot, &x) in self.held[old..].iter_mut().zip(block) {
                *slot = finite(x);
            }
            while self.ahead < block.len() {
                output.push(sum(self.phase, &self.held[self.ahead..][..self.width], b * BLOCK + self.ahead));
                self.made += 1;
                self.phase += self.down;
                self.ahead += self.phase / self.up;
                self.phase %= self.up;
            }
            self.ahead -= block.len();
            self.fed += block.len() as u64;
            self.held.copy_within(block.len()..block.len() + old, 0);
        }
    }

    /// The most outputs that [`Clock::finish`] can add.
    pub fn most_owed(&self) -> usize {
        // SOURCE: own | docs/dsp/gauss-notes.md "Ends and timing". The final
        // zero can emit a whole group before finish truncates to the exact count.
        self.taps.div_ceil(self.down) + self.up.div_ceil(self.down)
    }

    /// Outputs still to come once the input has ended: all that the last sample's taps can reach.
    pub fn owed(&self) -> usize {
        if self.fed == 0 {
            return 0;
        }
        let reach = (self.fed - 1) as u128 * self.up as u128 + self.taps as u128 - 1;
        (reach / self.down as u128 + 1).saturating_sub(self.made as u128) as usize
    }

    /// Runs silence in until nothing is owed.
    pub fn finish(&mut self, output: &mut Vec<f64>, mut sum: impl FnMut(usize, &[f64], usize) -> f64) {
        let end = output.len() + self.owed();
        while output.len() < end {
            self.run(&[0.0], output, &mut sum);
        }
        output.truncate(end);
        self.reset();
    }

    pub fn max_output(&self, input: usize) -> usize {
        ((input as u128 * self.up as u128) / self.down as u128) as usize + 1
    }

    pub fn reset(&mut self) {
        self.held.fill(0.0);
        (self.ahead, self.phase, self.fed, self.made) = (0, 0, 0, 0);
    }
}

/// One channel through one fixed filter.
pub struct Polyphase {
    table: Table,
    clock: Clock,
    delay: f64,
}

impl Polyphase {
    pub fn new(fir: &Fir) -> Polyphase {
        Polyphase {
            table: Table::new(&fir.taps, fir.up as usize),
            clock: Clock::new(fir.up as usize, fir.down as usize, fir.taps.len()),
            delay: fir.centre / fir.down as f64,
        }
    }
}

impl Resampler for Polyphase {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        let table = &self.table;
        self.clock.run(input, output, |phase, window, _| dot(table.row(phase), window));
    }

    fn flush(&mut self, output: &mut Vec<f64>) {
        let table = &self.table;
        self.clock.finish(output, |phase, window, _| dot(table.row(phase), window));
    }

    fn reset(&mut self) {
        self.clock.reset();
    }

    fn max_output(&self, input_len: usize) -> usize {
        self.clock.max_output(input_len)
    }

    fn delay(&self) -> f64 {
        self.delay
    }
}
