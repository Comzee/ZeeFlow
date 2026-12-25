// SPDX-License-Identifier: MIT
//! Peak recovery. [`Declip`] rebuilds samples that were cut off at a ceiling; [`PeakLift`] gives back part of what a
//! limiter took. Both leave every other sample as it is, bit for bit, and their output needs headroom: it exceeds
//! full scale by design.

use dsp_api::Process;
use crate::clip::{ClipFinder, Limiting, MAX_LIFT_DB, SAME};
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
            if !solver.resonance(frame) {
                solver.missing.clear();
                solver.missing.extend((0..frame.len()).filter(|&i| finder.is_clipped(frame[i])));
                if !solver.missing.is_empty() {
                    solver.rebuild(frame);
                }
            }
            if !solver.missing.is_empty() {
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
pub(crate) struct Solver {
    pub(crate) missing: Vec<usize>,
    free: Vec<usize>,
    pub(crate) x: Vec<f64>,
    windowed: Vec<f64>,
    taper: Vec<f64>,
    band: Vec<f64>, // Cholesky factor of the banded system, ORDER + 1 entries a row
    rhs: Vec<f64>,
}

impl Solver {
    pub(crate) fn new(n: usize) -> Self {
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

    /// A single sustained partial has a second-order model that can be identified even when
    /// there are no reliable triples. Accept it only if it predicts the entire observed frame.
    // SOURCE: own | docs/dsp/source-care-notes.md "Reliable pairs", identity, checks and tolerances
    pub(crate) fn resonance(&mut self, frame: &[f64]) -> bool {
        let peak = frame.iter().map(|v| v.abs()).fold(0.0, f64::max);
        if peak <= SAME { return false; }
        self.missing.clear();
        self.missing.extend((0..frame.len()).filter(|&i| frame[i].abs() == peak));
        if self.missing.len() < 3 { return false; }

        // Ignore only leading and trailing silence, including the overlap padding.
        let begin = frame.iter().position(|&x| x != 0.0).unwrap_or(0);
        let end = frame.iter().rposition(|&x| x != 0.0).unwrap_or(0) + 1;
        let mut seed = None;
        let (mut count, mut p, mut q, mut pq, mut pp) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (i, pair) in frame[begin..end].windows(2).enumerate() {
            let (x, y) = (pair[0], pair[1]);
            if x.abs() < peak && y.abs() < peak {
                seed.get_or_insert(begin + i);
                let (u, v) = (x * y, (x - y).powi(2));
                count += 1.0;
                p += u;
                q += v;
                pq += u * v;
                pp += u * u;
            }
        }
        let variance = count * pp - p * p;
        if count < ORDER as f64 || variance <= 0.0 { return false; }
        let a = 2.0 + (count * pq - p * q) / variance;
        if !(a.abs() < 2.0) { return false; }
        let Some(i) = seed else { return false };
        self.x[i..i + 2].copy_from_slice(&frame[i..i + 2]);
        for j in (begin..i).rev() { self.x[j] = a * self.x[j + 1] - self.x[j + 2]; }
        for j in i + 2..end { self.x[j] = a * self.x[j - 1] - self.x[j - 2]; }
        let mut restored = false;
        for (&v, y) in frame[begin..end].iter().zip(&mut self.x[begin..end]) {
            if !y.is_finite() || (y.clamp(-peak, peak) - v).abs() > SAME { return false; }
            if v.abs() == peak {
                let height = *y * v.signum();
                restored |= height > peak + SAME;
                *y = height.clamp(peak, MAX_RISE * peak) * v.signum();
            }
        }
        restored
    }

    /// Fills `self.x` with the frame, its `missing` samples replaced. SOURCE: own | docs/dsp/source-care-notes.md "Declipping" (active set)
    pub(crate) fn rebuild(&mut self, frame: &[f64]) {
        self.x.copy_from_slice(frame);
        for _ in 0..ROUNDS {
            let b = self.model();
            self.free.clear();
            self.free.extend_from_slice(&self.missing);
            // Active set: samples that come out under the ceiling are put on it, the others are solved again.
            for _ in 0..4 {
                if self.free.is_empty() { break; }
                // SOURCE: own | docs/dsp/source-care-notes.md "Reliable pairs". A failed solve has already zeroed its unknowns.
                if !self.solve(&b) {
                    self.x.copy_from_slice(frame);
                    return;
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
    pub(crate) fn model(&mut self) -> [f64; ORDER + 1] {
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
            if !v.is_finite() || v <= 0.0 {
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
    touch: f64,
    ring: Vec<f64>,
    future: std::collections::VecDeque<usize>,
    since: usize,
    gains: Vec<f64>,
    at: usize,
}

/// Half-width of a lift at the base rate, samples. SOURCE: own | docs/dsp/source-care-notes.md "Limited masters"
const LIFT_REACH: usize = 64;

impl PeakLift {
    pub fn new(rate: u32, what: Limiting) -> Self {
        let half = LIFT_REACH * family(rate).1 as usize;
        // SOURCE: own | docs/dsp/source-care-notes.md "Nearest peak". Bad scans leave the delayed signal alone.
        let valid = what.ceiling.is_finite() && what.ceiling > 0.0 && what.mean_excess_db.is_finite();
        let rise = if valid { what.mean_excess_db.clamp(0.0, MAX_LIFT_DB) } else { 0.0 };
        let gains = (0..=half).map(|i| {
            let lift = 0.5 + 0.5 * (std::f64::consts::PI * i as f64 / half as f64).cos();
            from_db(lift * rise)
        }).collect();
        PeakLift {
            touch: if rise > 0.0 { what.ceiling * from_db(-0.1) } else { f64::INFINITY },
            ring: vec![0.0; half + 1], future: std::collections::VecDeque::with_capacity(half + 1),
            since: half, gains, at: 0,
        }
    }
}

impl Process for PeakLift {
    fn process(&mut self, block: &mut [f64]) {
        // SOURCE: own | docs/dsp/source-care-notes.md "Nearest peak". The maximum of decreasing lobes is the nearest one.
        let n = self.ring.len();
        for v in block {
            let x = sane(*v);
            self.ring[self.at] = x;
            if x.abs() >= self.touch { self.future.push_back(self.at); }
            self.at = (self.at + 1) % n;
            if self.future.front() == Some(&self.at) {
                self.future.pop_front();
                self.since = 0;
            } else {
                self.since = (self.since + 1).min(n - 1);
            }
            let distance = self.future.front().map_or(self.since, |&i| self.since.min((i + n - self.at) % n));
            *v = self.ring[self.at] * self.gains[distance];
        }
    }

    fn reset(&mut self) {
        self.ring.fill(0.0);
        self.future.clear();
        self.since = self.delay();
        self.at = 0;
    }

    fn delay(&self) -> usize {
        self.ring.len() - 1
    }
}
