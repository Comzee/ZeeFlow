// SPDX-License-Identifier: MIT
//! The two short stages. Both slide a window over their input and weigh it with taps from the kernel formula:
//! `FixedRatio` has a table row for every phase that occurs, `MovingRatio` can take any position in time.

use crate::kernel::Kernel;
use crate::vector::{filter_poly, filter_rows};
use std::sync::Arc;

/// Most samples a stage takes into its window at once.
// SOURCE: own | only bounds memory
const GULP: usize = 1024;

/// The samples a stage still needs: a flat buffer, moved to the front before each gulp.
#[derive(Clone)]
struct Window {
    samples: Vec<f64>,
    len: usize,
    taps: usize,
}

impl Window {
    fn new(taps: usize) -> Self {
        let mut window = Window { samples: vec![0.0; taps + GULP], len: 0, taps };
        window.reset();
        window
    }
    /// All but the newest place hold silence, so the first input sample gives the first output.
    fn reset(&mut self) {
        self.len = self.taps - 1;
        self.samples[..self.len].fill(0.0);
    }
    fn append(&mut self, input: &[f64]) {
        self.samples[self.len..self.len + input.len()].copy_from_slice(input);
        self.len += input.len();
    }
    /// Forgets the samples before `first`; returns how many went.
    fn drop_before(&mut self, first: usize) -> usize {
        let gone = first.min(self.len);
        self.samples.copy_within(gone..self.len, 0);
        self.len -= gone;
        gone
    }
}

// ---------------------------------------------------------------------------------------------------------------

struct Rows {
    taps: usize,
    up: usize,
    down: usize,
    rows: Vec<f64>,
}

/// Rate change by exactly up / down.
// SOURCE: common | polyphase FIR for a rational ratio (Crochiere and Rabiner, Multirate Digital Signal Processing)
#[derive(Clone)]
pub struct FixedRatio {
    table: Arc<Rows>,
    window: Window,
    first: usize,
    phase: usize,
}

impl FixedRatio {
    pub fn new(kernel: Kernel, up: usize, down: usize) -> Self {
        Self::from_fn(kernel.span(), up, down, |t| kernel.at(t))
    }

    // SOURCE: common | polyphase FIR with unit DC gain per phase
    pub fn from_fn(taps: usize, up: usize, down: usize, at: impl Fn(f64) -> f64) -> Self {
        let mut rows = Vec::with_capacity(up * taps);
        for phase in 0..up {
            let centre = (taps / 2 - 1) as f64 + phase as f64 / up as f64;
            let row: Vec<f64> = (0..taps).map(|j| at(centre - j as f64)).collect();
            let sum: f64 = row.iter().sum();
            rows.extend(row.iter().map(|h| h / sum));
        }
        FixedRatio { window: Window::new(taps), table: Arc::new(Rows { taps, up, down, rows }), first: 0, phase: 0 }
    }

    pub fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        let Rows { taps, up, down, rows } = &*self.table;
        for gulp in input.chunks(GULP) {
            self.window.append(gulp);
            // Positions in 1/up of a sample: `next` is due, `end` is the first one that needs more input.
            let next = self.first * up + self.phase;
            let end = (self.window.len + 1).saturating_sub(*taps) * up;
            let count = end.saturating_sub(next).div_ceil(*down);
            let old = output.len();
            output.resize(old + count, 0.0);
            filter_rows(&self.window.samples, rows, *taps, *up, *down, self.first, self.phase, &mut output[old..]);
            let next = next + count * down;
            self.first = next / up;
            self.phase = next % up;
            self.first -= self.window.drop_before(self.first);
        }
    }

    pub fn reset(&mut self) {
        self.window.reset();
        self.first = 0;
        self.phase = 0;
    }

    pub fn max_output(&self, n: usize) -> usize {
        (n * self.table.up).div_ceil(self.table.down) + 1
    }
}

// ---------------------------------------------------------------------------------------------------------------

/// Between two input samples every tap is given by this many polynomials of degree 5.
// SOURCE: own | design/parameters.py, last table: the pieces miss the formula by -244 dB, summed over all taps
const PIECES: usize = 32;
const TERMS: usize = 6;
const PIECE_BITS: u32 = PIECES.trailing_zeros();

/// One whole input sample, in the 64.64 fixed-point numbers that hold positions.
// SOURCE: own | docs/dsp/interpolate-notes.md "Exact time"
pub const ONE: u128 = 1 << 64;

/// Largest relative change of the ratio, either way.
// SOURCE: own | docs/dsp/interpolate-notes.md "A moving ratio": the images stay below the sharp stage's depth up to here
pub const MOST_DRIFT: f64 = 0.05;

/// Rate change by any ratio, which may move while the music plays.
#[derive(Clone)]
pub struct MovingRatio {
    /// PIECES x TERMS x taps
    pieces: Arc<Vec<f64>>,
    window: Window,
    /// Exact place of the next output, in input samples since the start; and of the window's first sample.
    position: u128,
    window_at: u64,
    start: u128,
    /// Input samples per output: when nothing drifts, now, and at the end of the running glide.
    nominal: u128,
    step: u128,
    target: u128,
    slope: i128,
    gliding: u32,
}

impl MovingRatio {
    pub fn new(kernel: Kernel, nominal: u128, start: u128) -> Self {
        let taps = kernel.span();
        // SOURCE: common | polynomial interpolation at Chebyshev points
        let nodes: [f64; TERMS] =
            std::array::from_fn(|i| ((i as f64 + 0.5) * std::f64::consts::PI / TERMS as f64).cos());
        let mut pieces = vec![0.0; PIECES * TERMS * taps];
        for (p, piece) in pieces.chunks_mut(TERMS * taps).enumerate() {
            for j in 0..taps {
                let centre = (taps / 2 - 1) as f64 - j as f64;
                let value = |v: f64| kernel.at(centre + (p as f64 + (v + 1.0) / 2.0) / PIECES as f64);
                for (d, c) in fit(&nodes, nodes.map(value)).into_iter().enumerate() {
                    piece[d * taps + j] = c;
                }
            }
        }
        MovingRatio {
            pieces: Arc::new(pieces),
            window: Window::new(taps),
            position: start,
            window_at: 0,
            start,
            nominal,
            step: nominal,
            target: nominal,
            slope: 0,
            gliding: 0,
        }
    }

    /// Makes the source clock run `drift` (relative, such as 20e-6) faster than nominal; the change is spread
    /// evenly over `glide` outputs. Time never jumps, only its speed changes.
    pub fn set_drift(&mut self, drift: f64, glide: u32) {
        let drift = if drift.is_finite() { drift.clamp(-MOST_DRIFT, MOST_DRIFT) } else { 0.0 };
        // SOURCE: own | nominal * drift in 64.64; the correction is rounded to 1e-16 of itself
        let part = (drift.abs() * 2f64.powi(64)) as u128;
        let (high, low) = (self.nominal >> 64, self.nominal & (ONE - 1));
        let change = high * part + ((low * part) >> 64);
        self.target = if drift < 0.0 { self.nominal - change } else { self.nominal + change };
        self.gliding = glide;
        if glide == 0 {
            self.step = self.target;
        } else {
            self.slope = (self.target as i128 - self.step as i128) / glide as i128;
        }
    }

    pub fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        let taps = self.window.taps;
        for gulp in input.chunks(GULP) {
            self.window.append(gulp);
            loop {
                let first = ((self.position >> 64) as u64 - self.window_at) as usize;
                if first + taps > self.window.len {
                    self.window_at += self.window.drop_before(first) as u64;
                    break;
                }
                let fraction = self.position as u64;
                let piece = (fraction >> (64 - PIECE_BITS)) as usize;
                let v = (fraction << PIECE_BITS) as f64 * 2f64.powi(-63) - 1.0;
                let piece = &self.pieces[piece * TERMS * taps..][..TERMS * taps];
                output.push(filter_poly(&self.window.samples[first..first + taps], piece, v));
                self.position += self.step;
                if self.gliding > 0 {
                    self.gliding -= 1;
                    self.step =
                        if self.gliding == 0 { self.target } else { self.step.wrapping_add_signed(self.slope) };
                }
            }
        }
    }

    /// Back to the start of a stream. The drift stays: it belongs to the clocks, not to the music.
    pub fn reset(&mut self) {
        self.window.reset();
        self.position = self.start;
        self.window_at = 0;
        self.step = self.target;
        self.gliding = 0;
    }

    pub fn max_output(&self, n: usize) -> usize {
        let fastest = self.nominal as f64 * 2f64.powi(-64) * (1.0 - MOST_DRIFT);
        (n as f64 / fastest).ceil() as usize + 2
    }

    /// Place of the next output in input samples (64.64 fixed point).
    pub fn position(&self) -> u128 {
        self.position
    }
}

// SOURCE: common | Newton's divided differences
/// Coefficients, constant term first, of the polynomial through the points (x, y).
fn fit(x: &[f64; TERMS], mut y: [f64; TERMS]) -> [f64; TERMS] {
    for i in 1..TERMS {
        for j in (i..TERMS).rev() {
            y[j] = (y[j] - y[j - 1]) / (x[j] - x[j - i]);
        }
    }
    let mut c = [0.0; TERMS];
    for i in (0..TERMS).rev() {
        for d in (1..TERMS).rev() {
            c[d] = c[d - 1] - x[i] * c[d];
        }
        c[0] = y[i] - x[i] * c[0];
    }
    c
}
