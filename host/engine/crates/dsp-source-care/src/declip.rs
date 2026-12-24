// SPDX-License-Identifier: MIT
//! Peak recovery. [`Declip`] rebuilds samples that were cut off at a ceiling; [`PeakLift`] gives back part of what a
//! limiter took. Both leave every other sample as it is, bit for bit, and their output needs headroom: it exceeds
//! full scale by design.

use dsp_api::Process;
use crate::clip::{ClipFinder, Limiting};
use crate::blocks::Blocks;
use crate::dsp::{dot, family, from_db, sane};

/// Order of the autoregressive model, frame at the base rate, rounds of model and repair.
/// SOURCE: own | docs/dsp/source-care-notes.md "Declipping", design/declip_study.py
const ORDER: usize = 32;
const FRAME: usize = 2048;
const ROUNDS: usize = 3;
/// A rebuilt peak goes at most 6 dB over the ceiling. SOURCE: own | docs/dsp/source-care-notes.md "Declipping"
const MAX_RISE: f64 = 2.0;

/// One channel of declipping. The missing samples are those that make the frame most predictable by an
/// autoregressive model, under the one thing known of them: they were at least as large as the ceiling.
/// SOURCE: public | Janssen, Veldhuis, Vries, "Adaptive interpolation of discrete-time signals that can be modeled as
/// autoregressive processes", IEEE TASSP 1986, as described in Zaviska et al. 2021, section IV-K, https://arxiv.org/abs/2007.07663
/// SOURCE: own | docs/dsp/source-care-notes.md "Declipping" (the one-sided constraint by an active set; repair of proven ceilings only)
pub struct Declip {
    finder: ClipFinder,
    blocks: Blocks,
    frame: Vec<f64>,
    change: Vec<f64>, // what the overlapping frames so far want to add
    fade: Vec<f64>,
    solver: Solver,
    rebuilt: u64,
}

impl Declip {
    pub fn new(rate: u32) -> Self {
        let n = FRAME * family(rate).1.min(8) as usize;
        let fade = (0..n).map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos()).collect();
        Declip {
            finder: ClipFinder::new(rate),
            blocks: Blocks::new(n / 2),
            frame: vec![0.0; n],
            change: vec![0.0; n],
            fade,
            solver: Solver::new(n),
            rebuilt: 0,
        }
    }

    /// Samples rebuilt so far.
    pub fn rebuilt(&self) -> u64 {
        self.rebuilt
    }
}

impl Process for Declip {
    fn process(&mut self, block: &mut [f64]) {
        let Declip { finder, blocks, frame, change, fade, solver, rebuilt } = self;
        blocks.run(block, |input, out| {
            let hop = input.len();
            finder.push(input, |_| {});
            frame.copy_within(hop.., 0);
            frame[hop..].copy_from_slice(input);
            change.copy_within(hop.., 0);
            change[hop..].fill(0.0);
            solver.missing.clear();
            solver.missing.extend((0..frame.len()).filter(|&i| finder.is_clipped(frame[i])));
            if !solver.missing.is_empty() {
                solver.rebuild(frame);
                for &i in &solver.missing {
                    change[i] += fade[i] * (solver.x[i] - frame[i]);
                }
            }
            for ((o, x), c) in out.iter_mut().zip(frame.iter()).zip(change.iter()) {
                *o = if *c == 0.0 { *x } else { x + c };
                *rebuilt += (*c != 0.0) as u64;
            }
        });
    }

    fn reset(&mut self) {
        self.finder.reset();
        self.blocks.reset();
        self.frame.fill(0.0);
        self.change.fill(0.0);
        self.rebuilt = 0;
    }

    fn delay(&self) -> usize {
        self.frame.len()
    }
}

/// Work space for one frame, allocated once.
struct Solver {
    missing: Vec<usize>,
    free: Vec<usize>,
    x: Vec<f64>,
    windowed: Vec<f64>,
    taper: Vec<f64>,
    band: Vec<f64>, // Cholesky factor of the banded system, ORDER + 1 entries a row
    rhs: Vec<f64>,
}

impl Solver {
    fn new(n: usize) -> Self {
        let taper = (0..n).map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * (i as f64 + 0.5) / n as f64).cos()).collect();
        Solver {
            missing: Vec::with_capacity(n),
            free: Vec::with_capacity(n),
            x: vec![0.0; n],
            windowed: vec![0.0; n],
            taper,
            band: vec![0.0; n * (ORDER + 1)],
            rhs: vec![0.0; n],
        }
    }

    /// Fills `self.x` with the frame, its `missing` samples replaced. SOURCE: own | docs/dsp/source-care-notes.md "Declipping" (active set)
    fn rebuild(&mut self, frame: &[f64]) {
        self.x.copy_from_slice(frame);
        for _ in 0..ROUNDS {
            let b = self.model();
            self.free.clear();
            self.free.extend_from_slice(&self.missing);
            // Active set: samples that come out under the ceiling are put on it, the others are solved again.
            for _ in 0..4 {
                if self.free.is_empty() || !self.solve(&b) {
                    break;
                }
                let before = self.free.len();
                let x = &mut self.x;
                self.free.retain(|&i| {
                    let (level, side) = (frame[i].abs(), frame[i].signum());
                    let ok = x[i] * side >= level;
                    x[i] = side * (x[i] * side).clamp(level, MAX_RISE * level);
                    ok
                });
                if self.free.len() == before {
                    break;
                }
            }
        }
    }

    /// Autocorrelation of the prediction-error filter of an autoregressive model of the current frame.
    /// SOURCE: common | autocorrelation method, Levinson-Durbin recursion
    fn model(&mut self) -> [f64; ORDER + 1] {
        let n = self.x.len();
        for ((v, x), t) in self.windowed.iter_mut().zip(&self.x).zip(&self.taper) {
            *v = x * t;
        }
        let mut r = [0.0; ORDER + 1];
        for (k, r) in r.iter_mut().enumerate() {
            *r = dot(&self.windowed[..n - k], &self.windowed[k..]);
        }
        r[0] = r[0] * (1.0 + 1e-9) + 1e-14; // keeps the recursion stable on pure tones
        let mut a = [0.0; ORDER + 1];
        a[0] = 1.0;
        let mut err = r[0];
        for m in 1..=ORDER {
            let k = -(0..m).map(|i| a[i] * r[m - i]).sum::<f64>() / err;
            let old = a;
            for i in 1..=m {
                a[i] = old[i] + k * old[m - i];
            }
            err *= 1.0 - k * k;
        }
        let mut b = [0.0; ORDER + 1];
        for (k, b) in b.iter_mut().enumerate() {
            *b = (0..=ORDER - k).map(|i| a[i] * a[i + k]).sum();
        }
        b
    }

    /// Least-squares values of the `free` samples given all others. False if the system cannot be solved.
    /// SOURCE: common | Cholesky factorisation of a banded matrix, row by row
    fn solve(&mut self, b: &[f64; ORDER + 1]) -> bool {
        const W: usize = ORDER + 1;
        let Solver { free, x, band, rhs, .. } = self;
        let n = x.len();
        for &i in free.iter() {
            x[i] = 0.0;
        }
        // Row r holds columns r - ORDER to r, so that every inner product runs over two contiguous slices.
        for (r, &i) in free.iter().enumerate() {
            let mut s = b[0] * x[i];
            for d in 1..=ORDER {
                s += b[d] * (if i >= d { x[i - d] } else { 0.0 } + if i + d < n { x[i + d] } else { 0.0 });
            }
            let (done, rest) = band.split_at_mut(r * W);
            let row = &mut rest[..W];
            for (k, v) in row.iter_mut().enumerate() {
                let back = ORDER - k;
                let d = if r >= back { i - free[r - back] } else { W };
                *v = if d < W { b[d] } else { 0.0 };
            }
            row[ORDER] += 1e-12 * b[0];
            let mut y = -s;
            for back in (1..=ORDER.min(r)).rev() {
                let above = &done[(r - back) * W..][..W];
                let k = ORDER - back;
                let v = (row[k] - dot(&row[..k], &above[back..ORDER])) / above[ORDER];
                row[k] = v;
                y -= v * rhs[r - back];
            }
            let v = row[ORDER] - dot(&row[..ORDER], &row[..ORDER]);
            if v <= 0.0 {
                return false;
            }
            row[ORDER] = v.sqrt();
            rhs[r] = y / row[ORDER];
        }
        for r in (0..free.len()).rev() {
            let row = &band[r * W..][..W];
            let v = rhs[r] / row[ORDER];
            rhs[r] = v;
            for back in 1..=ORDER.min(r) {
                rhs[r - back] -= row[ORDER - back] * v;
            }
        }
        for (&i, v) in free.iter().zip(rhs.iter()) {
            x[i] = *v;
        }
        true
    }
}

/// One channel of peak lift for limited files. Raises the surroundings of every peak that touches the limiter's
/// ceiling by the mean excess the scan estimated. An estimate of an average, not a reconstruction: off by default.
/// SOURCE: own | docs/dsp/source-care-notes.md "Limited masters", design/delimit_study.py
pub struct PeakLift {
    what: Limiting,
    touch: f64,
    ring: Vec<f64>,
    lift: Vec<f64>,
    shape: Vec<f64>,
    at: usize,
}

/// Half-width of a lift at the base rate, samples. SOURCE: own | docs/dsp/source-care-notes.md "Limited masters"
const LIFT_REACH: usize = 64;

impl PeakLift {
    pub fn new(rate: u32, what: Limiting) -> Self {
        let half = LIFT_REACH * family(rate).1 as usize;
        let shape = (0..=half).map(|i| 0.5 + 0.5 * (std::f64::consts::PI * i as f64 / half as f64).cos()).collect();
        PeakLift { what, touch: what.ceiling * from_db(-0.1), ring: vec![0.0; 2 * half + 1], lift: vec![0.0; 2 * half + 1], shape, at: 0 }
    }
}

impl Process for PeakLift {
    fn process(&mut self, block: &mut [f64]) {
        let n = self.ring.len();
        let half = self.shape.len() - 1;
        for v in block {
            // write the newest sample, mark the lift around it, play the sample `half` back
            let x = sane(*v);
            self.ring[self.at] = x;
            if x.abs() >= self.touch {
                for (i, s) in self.shape.iter().enumerate() {
                    for at in [(self.at + i) % n, (self.at + n - i) % n] {
                        self.lift[at] = self.lift[at].max(*s);
                    }
                }
            }
            let play = (self.at + n - half) % n;
            let lift = std::mem::take(&mut self.lift[play]);
            *v = if lift > 0.0 { self.ring[play] * from_db(lift * self.what.mean_excess_db) } else { self.ring[play] };
            self.at = (self.at + 1) % n;
        }
    }

    fn reset(&mut self) {
        self.ring.fill(0.0);
        self.lift.fill(0.0);
        self.at = 0;
    }

    fn delay(&self) -> usize {
        self.shape.len() - 1
    }
}
