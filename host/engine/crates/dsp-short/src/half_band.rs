// SPDX-License-Identifier: MIT
//! Half-band filters for any pair of rates: a sinc that cuts at the lower Nyquist frequency, times a Kaiser window.

use crate::MOST_TAPS;
use dsp_api::{Fir, FirDesign, Phase};
use dsp_fir_tools::exact::{bessel_i0, ratio, sinc};
use dsp_fir_tools::stages;

/// A half-band design. The kernel spans `2 * half_width` samples of the lower of the two rates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HalfBand {
    pub name: &'static str,
    /// Samples of the lower rate on each side of the centre.
    pub half_width: u32,
    /// Shape of the Kaiser window. More puts the images deeper and makes the edge less steep.
    pub beta: f64,
}

/// The five lengths, named by their length in samples of the lower rate. Their windows are 100, 133, 158, 192 and 203 dB deep.
// SOURCE: own | design/half_band_choice.py: chosen to meet the figures of the Sautium HQPlayer atlas v1 (2026), https://sautium.net/hqplayer/atlas/ , CC BY 4.0; it prints the betas
// SOURCE: public | the 192 dB: J. Laako, 2017-05-23, https://community.roonlabs.com/t/25687/18 ("excess of 32-bit PCM resolution (> -192 dB)")
pub const HALF_BANDS: [HalfBand; 5] = [
    HalfBand { name: "half-band-34", half_width: 17, beta: 10.129 },
    HalfBand { name: "half-band-64", half_width: 32, beta: 13.775 },
    HalfBand { name: "half-band-128", half_width: 64, beta: 16.561 },
    HalfBand { name: "half-band-248", half_width: 124, beta: 20.372 },
    HalfBand { name: "half-band-256", half_width: 128, beta: 21.609 },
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
        let step = up.max(down) as u64;
        let span = self.half_width as u64 * step;
        if span == 0 || 2 * span > MOST_TAPS {
            return None;
        }
        let reach = if step == 1 { 0 } else { span - 1 }; // at equal rates every other tap is zero

        // The right half, centre first.
        // SOURCE: common | windowed-sinc design; sinc zeros at whole samples make it a Nyquist (L-th band) filter (Vaidyanathan, "Multirate Systems and Filter Banks")
        // SOURCE: common | Kaiser window (Oppenheim and Schafer, "Discrete-Time Signal Processing")
        let window = |n: u64| {
            let inside = ((span - n) as f64 / span as f64) * ((span + n) as f64 / span as f64);
            bessel_i0(self.beta * inside.sqrt()) / bessel_i0(self.beta)
        };
        let gain = up as f64 / step as f64;
        let mut half: Vec<f64> = (0..=reach).map(|n| sinc(n, step) * window(n) * gain).collect();

        // Each of the `up` interleaved branches makes one of the output phases. Give each a sum of exactly 1, so that a
        // constant input has no image at all. The branch that returns the source samples already is a single 1.
        // SOURCE: own | docs/dsp/short-notes.md "Half-bands"
        let up_us = up as usize;
        let mut one_side = vec![0.0; up_us];
        for (n, h) in half.iter().enumerate().skip(1).rev() {
            one_side[n % up_us] += h;
        }
        let sums: Vec<f64> = (0..up_us)
            .map(|r| one_side[r] + one_side[(up_us - r) % up_us] + if r == 0 { half[0] } else { 0.0 })
            .collect();
        half.iter_mut().enumerate().for_each(|(n, h)| *h /= sums[n % up_us]);

        let taps = half.iter().skip(1).rev().chain(&half).copied().collect();
        Some(Fir { name: self.name, up, down, taps, centre: reach as f64, phase: Phase::Linear })
    }
}
