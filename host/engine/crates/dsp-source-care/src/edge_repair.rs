// SPDX-License-Identifier: MIT
//! Correction of converter faults at the band edge, only where they happen.
//!
//! Folded ultrasonics cannot be separated from the music they landed on, by any method: the file holds one number
//! where there were two. They can only be removed together with it. This process does that for the few hundredths of a
//! second in which a sudden sound reaches the edge, and leaves everything else as it is, bit for bit. A steep filter
//! that folds nothing also fills the band to its edge, and there the repair would only cost music: ask
//! [`crate::scan::Report::folded_edge`] first.
//! SOURCE: own | docs/dsp/source-care-notes.md "Edge repair", design/repair_study.py

use dsp_api::Process;
use crate::dsp::{kaiser_len, lowpass, sane};
use crate::edge::EdgeCounter;
use dsp_api::{Fir, Phase};
use dsp_convolver::Options;

/// The band taken out at an incident, in fractions of the edge: open to 19 kHz, closed from 21.2 kHz of 22.05.
/// SOURCE: own | docs/dsp/source-care-notes.md "Edge repair"
const PASS: f64 = 0.8617;
const STOP: f64 = 0.9615;
const ATTEN: f64 = 100.0;
/// Taken out from 8 ms before to 8 ms after each look of an incident, with 4 ms slopes: longer than the ringing of
/// the steepest converter studied. Counted in periods of the edge frequency's double (samples at the base rate).
/// SOURCE: own | docs/dsp/source-care-notes.md "Edge repair"
const REACH: f64 = 350.0;
const SLOPE: f64 = 176.0;

pub struct EdgeRepair {
    counter: EdgeCounter,
    closed: Box<dyn Process>, // the music without the top of the band, `lag` late
    lag: usize,
    delay: usize,
    dry: Vec<f64>,  // ring of the untouched input
    wet: Vec<f64>,  // ring of the closed signal, each sample at the place of its input
    shut: Vec<f64>, // ring: how far the top band is closed, 0 to 1
    shape: Vec<f64>,
    work: Vec<f64>,
    clock: u64, // input samples seen
}

/// Samples worked on at once.
const PIECE: usize = 1024;

impl EdgeRepair {
    /// `edge_hz`: half the sample rate, or the lower edge that [`EdgeCounter`] found in an upsampled file. `None` for an edge
    /// that is not in the file.
    pub fn new(rate: u32, edge_hz: f64) -> Option<Self> {
        let e = edge_hz / rate as f64;
        if !(e > 0.01 && e <= 0.5) {
            return None;
        }
        let period = 0.5 / e;
        let taps = lowpass(kaiser_len(ATTEN, (STOP - PASS) * e), (PASS + STOP) / 2.0 * e, ATTEN);
        let centre = (taps.len() - 1) as f64 / 2.0;
        let fir = Fir { name: "edge-repair", up: 1, down: 1, taps, centre, phase: Phase::Linear };
        let closed = dsp_convolver::processes(&fir, 1, &Options { max_block: Some(PIECE), ..Options::default() })?.pop()?;
        let counter = EdgeCounter::with_edges(rate, &[edge_hz]);
        let half = ((REACH + SLOPE) * period) as usize;
        let shape: Vec<f64> = (0..=half).map(|i| {
            let r = ((i as f64 / period - REACH) / SLOPE).clamp(0.0, 1.0);
            0.5 + 0.5 * (std::f64::consts::PI * r).cos()
        }).collect();
        // The verdict on a sample comes `latency` later and reaches `half` back: play that much behind the input.
        let lag = closed.delay();
        let delay = (counter.latency() + half + 1).max(lag);
        // Marks reach from `delay` behind the input to `half` before it.
        let ring = delay + half + 2 * PIECE;
        Some(EdgeRepair { counter, closed, lag, delay, dry: vec![0.0; ring], wet: vec![0.0; ring], shut: vec![0.0; ring], shape, work: vec![0.0; PIECE], clock: 0 })
    }

    /// Incidents repaired so far.
    pub fn repaired(&self) -> u64 {
        self.counter.total()
    }
}

impl Process for EdgeRepair {
    fn process(&mut self, block: &mut [f64]) {
        let EdgeRepair { counter, closed, lag, delay, dry, wet, shut, shape, work, clock } = self;
        let ring = dry.len() as u64;
        // One sample is one number everywhere: its place in the input. Those before the first are silence.
        let place = |n: u64, back: usize| ((n + ring - back as u64) % ring) as usize;
        for piece in block.chunks_mut(PIECE) {
            let work = &mut work[..piece.len()];
            for (i, x) in piece.iter_mut().enumerate() {
                *x = sane(*x);
                dry[place(*clock + i as u64, 0)] = *x;
            }
            counter.push(piece, |s| {
                for (i, w) in shape.iter().enumerate() {
                    for at in [Some(s.sample + i as u64), s.sample.checked_sub(i as u64)].into_iter().flatten() {
                        let cell = &mut shut[(at % ring) as usize];
                        *cell = cell.max(*w);
                    }
                }
            });
            work.copy_from_slice(piece);
            closed.process(work);
            for (i, w) in work.iter().enumerate() {
                wet[place(*clock + i as u64, *lag)] = *w;
            }
            for (i, o) in piece.iter_mut().enumerate() {
                let at = place(*clock + i as u64, *delay);
                let g = std::mem::take(&mut shut[at]);
                *o = if g > 0.0 { dry[at] + g * (wet[at] - dry[at]) } else { dry[at] };
            }
            *clock += piece.len() as u64;
        }
    }

    fn reset(&mut self) {
        self.counter.reset();
        self.closed.reset();
        for ring in [&mut self.dry, &mut self.wet, &mut self.shut] {
            ring.fill(0.0);
        }
        self.clock = 0;
    }

    fn delay(&self) -> usize {
        self.delay
    }
}
