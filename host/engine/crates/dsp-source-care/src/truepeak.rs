// SPDX-License-Identifier: MIT
//! True peak: the highest point of the curve through the samples, not of the samples.

use crate::dsp::{dot, kaiser, kaiser_beta, sane, sinc};
use std::sync::OnceLock;

/// Interpolation filter: 64 samples wide, 64 steps between two samples. It passes the samples themselves unchanged,
/// is flat to 0.4535 and closed from 0.5465 of the sample rate (90 dB). SOURCE: own | docs/dsp/source-care-notes.md "Levels and displays"
const WIDE: usize = 64;
const FINE: usize = 64;
/// Four points per sample find the candidates. SOURCE: public | ITU-R BS.1770-5, Annex 2 (4x at 48 kHz)
const COARSE: usize = 4;

struct Table {
    taps: Vec<[f64; WIDE]>,
    /// No curve point can exceed the largest of the 64 samples around it by more than this factor.
    reach: f64,
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let beta = kaiser_beta(90.0);
        let taps: Vec<[f64; WIDE]> = (0..FINE).map(|p| {
            // point p/FINE after sample number WIDE/2 - 1 of the window
            std::array::from_fn(|i| {
                let t = (WIDE / 2 - 1) as f64 + p as f64 / FINE as f64 - i as f64;
                sinc(t) * kaiser((t / (WIDE / 2) as f64).clamp(-1.0, 1.0), beta)
            })
        }).collect();
        let reach = taps.iter().map(|t| t.iter().map(|v| v.abs()).sum::<f64>()).fold(0.0, f64::max);
        Table { taps, reach }
    })
}

/// One channel. Reads the exact peak of the interpolated curve to 0.003 dB, not that of a 4x grid.
pub struct TruePeak {
    ring: [f64; 2 * WIDE],
    at: usize,
    peak: f64,
    sample_peak: f64,
    loud_for: usize, // samples for which the window still holds one that could make a new peak
}

impl Default for TruePeak {
    fn default() -> Self {
        Self::new()
    }
}

impl TruePeak {
    pub fn new() -> Self {
        table();
        TruePeak { ring: [0.0; 2 * WIDE], at: 0, peak: 0.0, sample_peak: 0.0, loud_for: 0 }
    }

    pub fn push(&mut self, x: &[f64]) {
        for &v in x {
            self.step(sane(v));
        }
    }

    /// The end of the music: lets the last samples reach the middle of the window.
    pub fn finish(&mut self) {
        for _ in 0..WIDE {
            self.step(0.0);
        }
    }

    fn step(&mut self, v: f64) {
        let t = table();
        self.ring[self.at] = v;
        self.ring[self.at + WIDE] = v;
        self.at = (self.at + 1) % WIDE;
        self.sample_peak = self.sample_peak.max(v.abs());
        self.peak = self.peak.max(v.abs());
        // Where no sample in the window could lead to a new peak, there is nothing to compute.
        self.loud_for = if v.abs() * t.reach > self.peak { WIDE } else { self.loud_for.saturating_sub(1) };
        if self.loud_for == 0 {
            return;
        }
        let window = &self.ring[self.at..self.at + WIDE];
        let point = |p: usize| dot(&t.taps[p], window).abs();
        for c in 0..COARSE {
            // between two coarse points there may be a hidden peak on either side of the sample itself
            let p = (c * FINE / COARSE).max(1);
            let here = point(p);
            // Between points a quarter sample apart a band-limited curve rises by at most 1/cos(pi/8).
            // SOURCE: public | ITU-R BS.1770-5, Annex 2, Attachment 1 (under-read of a peak meter)
            if here > self.peak * 0.9239 {
                self.peak = self.peak.max(climb(p, here, point));
            }
        }
    }

    /// Highest point so far, linear.
    pub fn peak(&self) -> f64 {
        self.peak
    }

    pub fn sample_peak(&self) -> f64 {
        self.sample_peak
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

/// Walk uphill on the fine grid from point `p`, within one sample interval, and return the height reached.
fn climb(mut p: usize, mut here: f64, point: impl Fn(usize) -> f64) -> f64 {
    let up = p + 1 < FINE && point(p + 1) > here;
    loop {
        let next = if up { p + 1 } else { p.wrapping_sub(1) };
        if next >= FINE {
            return here;
        }
        let there = point(next);
        if there <= here {
            return here;
        }
        (p, here) = (next, there);
    }
}
