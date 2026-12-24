// SPDX-License-Identifier: MIT
//! The plain filter: a low-pass of ordinary length that doubles the rate, run again at every doubling, in three phases with
//! one magnitude. The repeats are worked out beforehand, so that one table does the whole conversion.

use dsp_api::{Fir, FirDesign, Phase};
use dsp_classic_sinc::{BITS_24, low_pass};
use dsp_fir_tools::exact::{ratio, sum};
use dsp_fir_tools::stages;

/// Taps of the filter of one doubling, at its higher rate.
// SOURCE: own | docs/dsp/cascade-notes.md "The plain filter": it gives every bin of the decay and the bands of the stopband published by the
// Sautium HQPlayer atlas v1 (2026), https://sautium.net/hqplayer/atlas/ , CC BY 4.0
const TAPS: u64 = 255;
/// The -6 dB point, as a share of the lower rate's Nyquist frequency.
// SOURCE: own | the same place
const CUT: f64 = 0.95352;
/// Longest table.
// SOURCE: own | a limit on memory and on the time of the design
const MOST_TAPS: u64 = 1 << 16;
/// A leaning filter begins and ends where its taps stay under this share of the largest: -200 dB.
// SOURCE: own | docs/dsp/cascade-notes.md "Leaning phase"
const ENDS: f64 = 1e-10;

/// `share` of the minimum-phase response: 0 rings evenly before and after, 1 only after.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plain {
    pub name: &'static str,
    pub share: f64,
}

pub const PLAIN: [Plain; 3] = [
    Plain { name: "plain-even", share: 0.0 },
    // SOURCE: own | docs/dsp/cascade-notes.md "Leaning phase"
    Plain { name: "plain-leaning", share: 0.2 },
    Plain { name: "plain-minimum", share: 1.0 },
];

impl Plain {
    /// The one or two filters, in the order they run, that make `source_hz` into `output_hz`: this one up to 16x, and a short
    /// second one for what is left.
    pub fn stages(&self, source_hz: u32, output_hz: u32) -> Option<Vec<Fir>> {
        stages::stages(self, source_hz, output_hz)
    }

    /// The filter of one doubling.
    fn doubling(&self) -> Option<Fir> {
        if self.share == 0.0 {
            return Some(low_pass::linear(self.name, 2, 1, &low_pass::sampled(BITS_24.values(TAPS), CUT, TAPS, 2)));
        }
        low_pass::converted(self.name, 2, 1, &low_pass::sampled(BITS_24.values(TAPS), CUT, TAPS, 2), 1.0 - self.share)
    }
}

impl FirDesign for Plain {
    fn name(&self) -> &'static str {
        self.name
    }

    /// The whole conversion in one table, for ratios that are powers of two; [`Plain::stages`] has the others. Equal rates give
    /// a single tap: nothing to do.
    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        let (up, down) = ratio(source_hz, output_hz)?;
        let step = up.max(down);
        if !step.is_power_of_two() || up.min(down) != 1 || step as u64 * TAPS > MOST_TAPS {
            return None;
        }
        let once = self.doubling()?;
        // SOURCE: common | filters one after the other are one filter, the convolution of the two; at the end rate the taps of an
        // earlier doubling lie further apart (the noble identities, Vaidyanathan, "Multirate Systems and Filter Banks")
        let mut taps = vec![1.0];
        for _ in 0..step.trailing_zeros() {
            let mut next = vec![0.0; 2 * (taps.len() - 1) + once.taps.len()];
            for (n, a) in taps.iter().enumerate() {
                next[2 * n..].iter_mut().zip(&once.taps).for_each(|(y, b)| *y += a * b);
            }
            taps = next;
        }
        let mut centre = once.centre * (step - 1) as f64;
        if once.phase == Phase::Intermediate {
            // Such a filter does not end by itself. SOURCE: own | docs/dsp/cascade-notes.md "Leaning phase"
            let least = taps.iter().fold(0.0f64, |a, h| a.max(h.abs())) * ENDS;
            taps.truncate(taps.iter().rposition(|h| h.abs() > least).map_or(0, |i| i + 1));
            let early = taps.iter().position(|h| h.abs() > least).unwrap_or(0);
            taps.drain(..early);
            centre -= early as f64;
        }
        let gain = up as f64 / sum(taps.iter().copied());
        taps.iter_mut().for_each(|h| *h *= gain);
        Some(Fir { name: self.name, up, down, taps, centre, phase: once.phase })
    }
}
