// SPDX-License-Identifier: MIT
//! Interpolation between the nearest samples: no filter in the usual sense, and no ringing to speak of.

use crate::whole_ratio;
use dsp_api::{Fir, FirDesign, Phase};
use dsp_fir_tools::exact::sin_pi;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Interpolator {
    /// Blends the two samples around each output instant along half a cosine.
    Crossfade2,
    /// Draws a cubic curve through the four samples around each output instant (Catmull-Rom).
    Cubic4,
}

impl FirDesign for Interpolator {
    fn name(&self) -> &'static str {
        match self {
            Self::Crossfade2 => "crossfade-2",
            Self::Cubic4 => "cubic-4",
        }
    }

    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        // The curve ends, at zero, one or two source samples from its centre.
        let width = if *self == Self::Crossfade2 { 1 } else { 2 };
        let up = whole_ratio(source_hz, output_hz, width)?;
        let (n_up, u) = (up as u64, up as f64);
        let curve = |n: u64| match self {
            // (1 + cos(pi t)) / 2, written as a square so that it is accurate near zero as well.
            // SOURCE: common | raised cosine
            // SOURCE: public | that this curve is of use: it has the figures printed at https://sautium.net/hqplayer/filters/polynomial-1/ (design/polynomial_choice.py)
            Self::Crossfade2 => sin_pi(n_up - n, 2 * n_up).powi(2),
            // Cubic convolution with a = -1/2, in factors.
            // SOURCE: common | R. G. Keys, cubic convolution interpolation, 1981; the same curve as the Catmull-Rom spline
            Self::Cubic4 if n < n_up => {
                let t = n as f64 / u;
                (n_up - n) as f64 / u * (1.0 + t - 1.5 * t * t)
            }
            Self::Cubic4 => -0.5 * ((n - n_up) as f64 / u) * ((2 * n_up - n) as f64 / u).powi(2),
        };
        let reach = width as i64 * up as i64 - 1;
        let taps = (-reach..=reach).map(|n| curve(n.unsigned_abs())).collect();
        Some(Fir { name: self.name(), up, down: 1, taps, centre: reach as f64, phase: Phase::Linear })
    }
}
