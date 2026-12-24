// SPDX-License-Identifier: MIT
//! Hears a recording, or a part of it, before it plays and sets the edge of `bell-clean` once for all of it.
//!
//! It asks one question: does the noise near the top of the source's band rise persistently? If so, the edge moves down by
//! up to one edge width. The filter then stays fixed, so nothing changes during the music and all channels are treated
//! alike. The argument is in docs/dsp/gauss-notes.md, "What adaptive can mean".

use crate::family::{CLEAN, Filter, Shape};
use crate::gaussian::NYQUIST;
use realfft::{RealFftPlanner, RealToComplex, num_complex::Complex};
use std::f64::consts::PI;
use std::sync::Arc;

/// Samples per spectrum: 46 ms at 44.1 kHz.
// SOURCE: own | docs/dsp/gauss-notes.md "The survey", also for every limit in `score` and `strength`
const FRAME: usize = 2048;

pub struct Survey {
    frames: u64,
    evidence: f64,
    filled: usize,
    window: Vec<f64>,
    heard: Vec<f64>,
    work: Vec<f64>,
    lines: Vec<Complex<f64>>,
    scratch: Vec<Complex<f64>>,
    fft: Arc<dyn RealToComplex<f64>>,
}

impl Default for Survey {
    fn default() -> Self {
        let fft = RealFftPlanner::new().plan_fft_forward(FRAME);
        Survey {
            frames: 0,
            evidence: 0.0,
            filled: 0,
            // SOURCE: common | periodic Hann window
            window: (0..FRAME).map(|i| (PI * i as f64 / FRAME as f64).sin().powi(2)).collect(),
            heard: vec![0.0; FRAME],
            work: vec![0.0; FRAME],
            lines: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            fft,
        }
    }
}

impl Survey {
    /// The next samples of one channel, as many as you like.
    pub fn observe(&mut self, samples: &[f64]) {
        for &x in samples {
            self.heard[self.filled] = crate::polyphase::finite(x).clamp(-4.0, 4.0);
            self.filled += 1;
            if self.filled == FRAME {
                self.filled = 0;
                self.score();
            }
        }
    }

    /// Call it between channels: a frame must not hold parts of two.
    pub fn end_channel(&mut self) {
        self.filled = 0;
    }

    // SOURCE: common | Hann-windowed periodogram; the number of occupied lines as (sum of powers)^2 / sum of squares
    fn score(&mut self) {
        for ((w, x), g) in self.work.iter_mut().zip(&self.heard).zip(&self.window) {
            *w = x * g;
        }
        // The lengths are right by construction, the only thing that can fail here.
        let _ = self.fft.process_with_scratch(&mut self.work, &mut self.lines, &mut self.scratch);
        // Two eighths of the band: the last one, and one below it with a gap between them.
        let powers = |from: usize| self.lines[from..from + 128].iter().map(|c| c.norm_sqr());
        let (below, top) = (powers(704).sum::<f64>(), powers(896).sum::<f64>());
        // Silence, below -120 dB in the two bands, says nothing.
        let floor = (FRAME * FRAME) as f64 * (3.0 / 16.0) * 1e-12;
        if below + top <= floor {
            return;
        }
        self.frames += 1;
        // Few lines are notes and not noise.
        if top * top > 32.0 * powers(896).map(|p| p * p).sum::<f64>() {
            // Starts at a rise of 6 dB, full at 18 dB.
            self.evidence += (((top / below.max(floor)).log2() - 2.0) / 4.0).clamp(0.0, 1.0);
        }
    }

    /// 0 leaves the edge where it is, 1 moves it down by one edge width.
    pub fn strength(&self) -> f64 {
        if self.frames < 8 {
            return 0.0;
        }
        ((self.evidence / self.frames as f64 - 0.25) / 0.5).clamp(0.0, 1.0)
    }

    /// `bell-clean` for this recording.
    pub fn filter(&self) -> Filter {
        let lower = |s: Shape| Shape { cut: s.cut - (self.strength() * s.bell(16).width() * NYQUIST as f64).round() as u32, ..s };
        Filter { base: lower(CLEAN.base), hires: lower(CLEAN.hires), ..CLEAN }
    }
}
