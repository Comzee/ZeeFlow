// SPDX-License-Identifier: MIT
//! The one filter shape of this crate: a sinc under a Gaussian window.
//!
//! Its roll-off is the normal distribution function, `H(x) = Phi((cut - x) / width)`, and its ringing dies away as a
//! Gaussian. Two numbers describe it. Frequencies are in Nyquists and times in samples of the *lower* of the two rates.

use dsp_fir_tools::exact::{exp_neg, sin_pi, sum};
use std::f64::consts::PI;

/// Half the length of a finished filter, in `sigma`. Cutting the Gaussian here leaves the stop band below -300 dB.
// SOURCE: own | design/02_phase_and_length.py (a): 7.5 gives -293 dB, 7.75 gives -305 dB, more gains nothing in 64 bits
pub const HALF_LENGTH: f64 = 7.75;

/// Distance from the cut, in edge widths, at which the response has reached -300 dB.
// SOURCE: common | normal distribution: Phi(-7.94) = 1e-15
pub const DEEP: f64 = 7.94;

/// One Nyquist in the unit of [`Bell::cut`].
pub const NYQUIST: u32 = 1_000_000;

/// A Gaussian low-pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bell {
    /// The -6 dB point in millionths of Nyquist (0.02 Hz at 44.1 kHz). A whole number, so that every angle of the sine is a
    /// fraction that can be reduced without rounding.
    pub cut: u32,
    /// The window's standard deviation, in samples. It sets steepness and ringing together.
    pub sigma: f64,
}

impl Bell {
    /// The -6 dB point in Nyquists.
    pub fn cut_nyquists(&self) -> f64 {
        self.cut as f64 / NYQUIST as f64
    }

    /// The edge's standard deviation in Nyquists.
    // SOURCE: common | Fourier transform of a Gaussian: sigma_f = 1 / (2 pi sigma_t); one Nyquist is half the rate
    pub fn width(&self) -> f64 {
        1.0 / (PI * self.sigma)
    }

    /// The filter whose cut lies `z` edge widths below Nyquist, so that it is down to the level `Phi(-z)` there.
    // SOURCE: own | docs/dsp/gauss.md "How it works"
    pub const fn below_nyquist(z: f64, sigma: f64) -> Bell {
        Bell { cut: NYQUIST - (z / (PI * sigma) * NYQUIST as f64 + 0.5) as u32, sigma }
    }

    /// The gentlest filter with this cut that is `z` edge widths down at Nyquist, that is at the level `Phi(-z)`.
    // SOURCE: own | docs/dsp/gauss.md "How it works"
    pub const fn with_cut(cut: u32, z: f64) -> Bell {
        Bell { cut, sigma: z / (PI * ((NYQUIST - cut) as f64 / NYQUIST as f64)) }
    }

    /// The response at `x` Nyquists, from the formula and not from the taps.
    // SOURCE: common | convolution theorem: box * Gaussian = difference of two normal distribution functions
    pub fn response(&self, x: f64) -> f64 {
        normal_tail((x - self.cut_nyquists()) / self.width()) - normal_tail((x + self.cut_nyquists()) / self.width())
    }

    /// Taps on each side of the centre at `density` taps per sample.
    pub fn half_taps(&self, density: u32) -> usize {
        (HALF_LENGTH * self.sigma * density as f64).floor() as usize
    }

    /// The symmetric filter with `half` taps on each side, scaled to the sum `gain`. The same bits on every machine.
    // SOURCE: common | windowed-sinc design with a Gaussian window (F. J. Harris's 1978 survey of windows)
    pub fn taps(&self, density: u32, half: usize, gain: f64) -> Vec<f64> {
        let own = self.half_taps(density);
        let side: Vec<f64> = (0..=half).map(|i| if i > own { 0.0 } else { self.value(i, density) }).collect();
        let scale = gain / (side[0] + 2.0 * sum(side[1..].iter().rev().copied()));
        side[1..].iter().rev().chain(&side).map(|h| h * scale).collect()
    }

    fn value(&self, i: usize, density: u32) -> f64 {
        if i == 0 {
            return self.cut_nyquists();
        }
        let t = i as f64 / density as f64;
        let u = t / self.sigma;
        // Exactly zero at every source sample when the cut is Nyquist, so the half-band filters keep the source samples.
        sin_pi(self.cut as u64 * i as u64, NYQUIST as u64 * density as u64) / (PI * t) * exp_neg(0.5 * u * u)
    }
}

/// The upper tail of the normal distribution, to about 1e-15 of its own value.
// SOURCE: common | erf power series and Laplace's continued fraction for the normal tail (Abramowitz & Stegun ch. 7, 26.2)
pub fn normal_tail(z: f64) -> f64 {
    if z < 0.0 {
        return 1.0 - normal_tail(-z);
    }
    let density = (-0.5 * z * z).exp() / (2.0 * PI).sqrt();
    if z < 2.5 {
        let (mut term, mut sum, mut k) = (z, z, 1.0);
        while term > 1e-18 {
            k += 2.0;
            term *= z * z / k;
            sum += term;
        }
        0.5 - density * sum
    } else {
        density / (1..=120).rev().fold(z, |tail, k| z + k as f64 / tail)
    }
}
