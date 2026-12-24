// SPDX-License-Identifier: MIT
//! A sinc under the main lobe of a wider sinc, for any pair of rates.

use crate::MOST_TAPS;
use dsp_api::{Fir, FirDesign, Phase};
use dsp_classic_sinc::low_pass::{self, Taper};
use dsp_fir_tools::exact::ratio;
use dsp_fir_tools::stages;

/// Samples of the lower rate from one end of the window, where it is zero, to the other.
// SOURCE: own | docs/dsp/short-notes.md "A Lanczos window": length, cut and window give every printed figure and the decay of the
// published minimum-ringing filters, Sautium, HQPlayer atlas v1 (2026), CC BY 4.0, https://sautium.net/hqplayer/atlas/
const LENGTH: u32 = 47;
/// The -6 dB point, as a share of the lower rate's Nyquist frequency.
// SOURCE: own | the same place; the fit gives 0.978716, and 46/47 is 0.978723
const CUT: f64 = 46.0 / 47.0;

/// Linear or minimum phase.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lanczos {
    pub name: &'static str,
    pub phase: Phase,
}

pub const LANCZOS: [Lanczos; 2] = [Lanczos { name: "lanczos-47", phase: Phase::Linear }, Lanczos { name: "lanczos-47-min", phase: Phase::Minimum }];

impl Lanczos {
    /// The one or two filters, in the order they run, that make `source_hz` into `output_hz`: this one up to 16x, and a short
    /// second one for what is left. Also the way to the rates of DSD.
    pub fn stages(&self, source_hz: u32, output_hz: u32) -> Option<Vec<Fir>> {
        stages::stages(self, source_hz, output_hz)
    }
}

impl FirDesign for Lanczos {
    fn name(&self) -> &'static str {
        self.name
    }

    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        let (up, down) = ratio(source_hz, output_hz)?;
        let step = up.max(down);
        if step == 1 {
            return Some(Fir { name: self.name, up, down, taps: vec![1.0], centre: 0.0, phase: self.phase });
        }
        let count = LENGTH as u64 * step as u64 + 1; // one in the middle
        if count > MOST_TAPS {
            return None;
        }
        match self.phase {
            Phase::Linear => Some(low_pass::linear(self.name, up, down, &low_pass::sampled(Taper::Lobe.values(count), CUT, count, step))),
            _ => low_pass::converted(self.name, up, down, &low_pass::sampled(Taper::Lobe.values(count), CUT, count, step), 0.0),
        }
    }
}
