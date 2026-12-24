// SPDX-License-Identifier: MIT
//! Half-band filters for any pair of rates: a sinc that cuts at the lower Nyquist frequency, under a taper.

use crate::MOST_TAPS;
use dsp_api::{Fir, FirDesign, Phase};
use dsp_classic_sinc::low_pass::{self, Taper};
use dsp_classic_sinc::{BITS_16, BITS_20, BITS_24, BITS_32};
use dsp_fir_tools::exact::{ratio, sum};
use dsp_fir_tools::stages;

/// A half-band design.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HalfBand {
    pub name: &'static str,
    /// Length in samples of the lower of the two rates.
    pub length: u32,
    pub taper: Taper,
}

/// Five lengths. Four of them are as deep as words of 16, 20, 24 and 32 bits; the names keep the numbers they had before the
/// lengths were settled to one sample.
// SOURCE: own | docs/dsp/short-notes.md "Half-bands": length and depth give the edges, the decay and the stopband published by
// Sautium, HQPlayer atlas v1 (2026), CC BY 4.0, https://sautium.net/hqplayer/atlas/
pub const HALF_BANDS: [HalfBand; 5] = [
    HalfBand { name: "half-band-34", length: 35, taper: BITS_16 },
    HalfBand { name: "half-band-64", length: 63, taper: BITS_20 },
    HalfBand { name: "half-band-128", length: 127, taper: BITS_24 },
    HalfBand { name: "half-band-248", length: 255, taper: Taper::Kaiser(21.98) },
    HalfBand { name: "half-band-256", length: 255, taper: BITS_32 },
];

impl HalfBand {
    /// The one or two filters, in the order they run, that make `source_hz` into `output_hz`: this one up to 16x, and a short
    /// second one for what is left. Also the way to the rates of DSD.
    pub fn stages(&self, source_hz: u32, output_hz: u32) -> Option<Vec<Fir>> {
        stages::stages(self, source_hz, output_hz)
    }
}

impl FirDesign for HalfBand {
    fn name(&self) -> &'static str {
        self.name
    }

    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        let (up, down) = ratio(source_hz, output_hz)?;
        // Taps per sample of the lower rate. Upsampling and downsampling differ only in the gain.
        let step = up.max(down);
        if step == 1 {
            return Some(Fir { name: self.name, up, down, taps: vec![1.0], centre: 0.0, phase: Phase::Linear }); // every other tap is zero
        }
        let count = self.length as u64 * step as u64;
        if count > MOST_TAPS {
            return None;
        }
        // SOURCE: common | sinc zeros at whole samples make it a Nyquist (L-th band) filter (Vaidyanathan, "Multirate Systems and Filter Banks")
        let mut fir = low_pass::linear(self.name, up, down, &low_pass::sampled(self.taper.values(count), 1.0, count, step));

        // Every step-th tap from the middle one returns the source samples: a single 1 (upwards). The others share one gain, so
        // that the level is exact and the images stay where the taper puts them; a gain for each output phase, which would take
        // away the images of a constant input, raises all other images by up to 5 dB.
        // SOURCE: own | docs/dsp/short-notes.md "Half-bands"
        let (middle, step) = (fir.centre as usize, step as usize);
        let kept = |n: usize| n % step == middle % step;
        let share = up as f64 / step as f64;
        let gain = (up as f64 - share) / sum(fir.taps.iter().enumerate().filter(|t| !kept(t.0)).map(|t| *t.1));
        for (n, h) in fir.taps.iter_mut().enumerate() {
            *h = if n == middle { share } else if kept(n) { 0.0 } else { *h * gain };
        }
        Some(fir)
    }
}
