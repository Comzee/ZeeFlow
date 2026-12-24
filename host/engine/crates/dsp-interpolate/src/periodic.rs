// SPDX-License-Identifier: MIT
//! Finite trigonometric series on overlapping records. See interpolate-notes.md "Periodic interpolation".
use crate::kernel::{Kernel, best_beta};
use crate::vector::filter_rows;
use dsp_api::{About, Cost, Group, Kind, Registry, Resampler};
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex, num_complex::Complex64};
use std::sync::Arc;

// SOURCE: own | interpolate-notes.md "Periodic interpolation". Beyond 16x evaluate the same smooth polynomial on a finer grid.
const GRID: usize = 16;
const WIDTH: usize = 16;

#[derive(Clone, Copy)]
enum Size {
    Light,
    Normal,
    Million,
    Large,
}

impl Size {
    // SOURCE: public | J. Laako, 2015, https://community.roonlabs.com/t/6210/34 and Signalyst Desktop manual 6.3.0 (2026), §4.6 https://signalyst.com/hqplayer-desktop/
    // SOURCE: own | interpolate-notes.md "Periodic interpolation", lengths, powers of two and memory limits
    fn dimensions(self, source: u32, output: u32) -> Option<(usize, usize)> {
        if source == 0 || !output.is_multiple_of(source) {
            return None;
        }
        let r = (output / source) as usize;
        if !r.is_power_of_two() || r > 1 << 14 {
            return None;
        }
        let n = match self {
            Size::Light | Size::Normal => 1 << 14,
            Size::Million => (1 << 20) / r,
            Size::Large if r >= 64 => (1 << 24) / r,
            Size::Large => return None,
        };
        Some((n, r))
    }
}

type Entry = (&'static str, Size, &'static str, &'static str);

pub(super) fn register(registry: &mut Registry) {
    // SOURCE: own | interpolate-notes.md "Periodic interpolation", design/periodic.py
    add(registry, &[
        ("periodic-light", Size::Light, "Periodic, light", "One sum per point. Less work, more variation near the top of the band."),
        ("periodic-16k", Size::Normal, "Periodic, 16 thousand taps", "Two sums per point. Sharp edge, long ringing and stronger images than the fixed sinc."),
        ("periodic-1m", Size::Million, "Periodic, 1 million taps", "A fixed length at the output. About 1.1 s of music ahead at 705.6 kHz."),
    ]);
}

/// Adds `periodic-16m`, which begins at 64 times the source rate: for a program whose filter goes up to a DSD rate by itself.
/// A host that filters up to 768 kHz has no use for it, so [`crate::register`] leaves it out.
pub fn register_high_rate(registry: &mut Registry) {
    add(registry, &[
        ("periodic-16m", Size::Large, "Periodic, 16 million taps", "For 64 times the source rate and up. About 1.1 s of music ahead at 11.3 MHz."),
    ]);
}

fn add(registry: &mut Registry, entries: &[Entry]) {
    for &(name, size, title, summary) in entries {
        let make = move |source, output, channels: usize| {
            let (n, r) = size.dimensions(source, output)?;
            let table = Arc::new(Table::new(n, r, matches!(size, Size::Light)));
            Some((0..channels).map(|_| Box::new(Channel::new(table.clone())) as Box<dyn Resampler>).collect())
        };
        registry.add_filter(name, Arc::new(make));
        registry.describe(Kind::Filter, name, About::new(title, summary, Cost::High)
            .group(Group::Long).offers(move |s, o| size.dimensions(s, o).is_some()));
    }
}

/// N = 4B input samples, the middle 2B used. Hop B for two views, 2B for one.
struct Table {
    forward: Arc<dyn RealToComplex<f64>>,
    inverse: Arc<dyn ComplexToReal<f64>>,
    window: Vec<f64>,
    rows: Vec<f64>,
    grid: usize,
    ratio: usize,
    hop: usize,
}

impl Table {
    // SOURCE: own | interpolate-notes.md "Periodic interpolation", cosine shoulders, unity centre and guard for the final stage
    fn new(n: usize, ratio: usize, light: bool) -> Self {
        let b = n / 4;
        let mut planner = RealFftPlanner::new();
        let grid = ratio.min(GRID);
        let window = (0..n).map(|i| {
            let d = i.min(n - i).min(b) as f64 / b as f64;
            (std::f64::consts::FRAC_PI_2 * d).sin().powi(2) / n as f64
        }).collect();
        let mut rows = Vec::new();
        if grid < ratio {
            // SOURCE: public | Kircheis, Potts, Tasche, 2024, Theorem 4.2, https://arxiv.org/abs/2407.16401
            let kernel = Kernel { length: WIDTH, beta: best_beta(WIDTH, 0.5 / grid as f64), stretch: 1.0, cut: 1.0 };
            let up = ratio / grid;
            for phase in 0..up {
                let centre = (WIDTH / 2 - 1) as f64 + phase as f64 / up as f64;
                let row: [f64; WIDTH] = std::array::from_fn(|j| kernel.at(centre - j as f64));
                let gain: f64 = row.iter().sum();
                rows.extend(row.map(|v| v / gain));
            }
        }
        Self { forward: planner.plan_fft_forward(n), inverse: planner.plan_fft_inverse(n * grid),
               window, rows, grid, ratio, hop: if light { 2 * b } else { b } }
    }
}

struct Channel {
    table: Arc<Table>,
    input: Vec<f64>,
    filled: usize,
    time: Vec<f64>,
    spectrum: Vec<Complex64>,
    scratch: Vec<Complex64>,
    previous: Vec<f64>,
    ready: usize,
    primed: bool,
    pending: usize,
}

impl Channel {
    fn new(table: Arc<Table>) -> Self {
        let n = table.window.len();
        let scratch = table.forward.get_scratch_len().max(table.inverse.get_scratch_len());
        let mut channel = Self {
            input: vec![0.0; n], filled: 0, time: table.inverse.make_output_vec(), spectrum: table.inverse.make_input_vec(),
            scratch: vec![Complex64::default(); scratch],
            previous: if table.hop == n / 4 { vec![0.0; table.hop * table.grid + WIDTH] } else { vec![] },
            table, ready: 0, primed: false, pending: 0,
        };
        channel.reset();
        channel
    }

    // SOURCE: own | interpolate-notes.md "Periodic interpolation". Keep both endpoints of the finite Fourier series.
    fn block(&mut self) {
        let t = &self.table;
        let n = self.input.len();
        for ((v, x), w) in self.time.iter_mut().zip(&self.input).zip(&t.window) {
            *v = x * w;
        }
        let (low, high) = self.spectrum.split_at_mut(n / 2 + 1);
        let _ = t.forward.process_with_scratch(&mut self.time[..n], low, &mut self.scratch);
        high.fill(Complex64::default());
        let _ = t.inverse.process_with_scratch(&mut self.spectrum, &mut self.time, &mut self.scratch);
        let q = n / 4 * t.grid;
        if !self.previous.is_empty() {
            // The halos overlap: read the new third quarter before overwriting the end of the second.
            // SOURCE: own | interpolate-notes.md "Periodic interpolation", two views
            for (j, prev) in self.previous.iter_mut().enumerate() {
                let i = q - WIDTH / 2 + j;
                let next = self.time[i + q];
                self.time[i] = (self.time[i] + *prev) * 0.5;
                *prev = next;
            }
        }
        self.input.copy_within(t.hop.., 0);
        self.filled = n - t.hop;
        self.ready = if self.primed { t.hop } else { 0 };
        self.primed = true;
    }

    // SOURCE: own | interpolate-notes.md "Periodic interpolation". Read out the last hop while the next fills.
    fn give(&mut self, count: usize, output: &mut Vec<f64>) {
        let t = &self.table;
        let first = (self.input.len() / 4 + t.hop - self.ready) * t.grid;
        let len = count * t.ratio;
        if t.rows.is_empty() {
            output.extend_from_slice(&self.time[first..first + len]);
        } else {
            let start = output.len();
            output.resize(start + len, 0.0);
            filter_rows(&self.time, &t.rows, WIDTH, t.ratio / t.grid, 1, first + 1 - WIDTH / 2, 0, &mut output[start..]);
        }
        self.ready -= count;
        self.pending -= count;
    }
}

impl Resampler for Channel {
    fn process(&mut self, mut input: &[f64], output: &mut Vec<f64>) {
        if self.table.ratio == 1 {
            output.extend(input.iter().copied().map(crate::long::clean));
            return;
        }
        while !input.is_empty() {
            let len = input.len().min(self.input.len() - self.filled);
            if self.ready > 0 {
                self.give(len, output);
            }
            self.pending += len;
            for (v, &x) in self.input[self.filled..].iter_mut().zip(input) {
                *v = crate::long::clean(x);
            }
            self.filled += len;
            input = &input[len..];
            if self.filled == self.input.len() {
                self.block();
            }
        }
    }

    fn flush(&mut self, output: &mut Vec<f64>) {
        while self.pending > 0 {
            if self.ready == 0 {
                self.input[self.filled..].fill(0.0);
                self.block();
            } else {
                self.give(self.ready.min(self.pending), output);
            }
        }
        self.reset();
    }

    fn reset(&mut self) {
        self.input.fill(0.0);
        self.previous.fill(0.0);
        self.primed = self.previous.is_empty();
        self.filled = self.input.len() / if self.primed { 4 } else { 2 };
        self.pending = 0;
        self.ready = 0;
    }
    fn delay(&self) -> f64 { 0.0 }
    fn max_output(&self, input_len: usize) -> usize { input_len.saturating_mul(self.table.ratio) }
}
