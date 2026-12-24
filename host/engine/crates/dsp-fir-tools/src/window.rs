// SPDX-License-Identifier: MIT
//! The Kaiser window, and a low-pass made with it.

use crate::wide::{Real, bessel_i0_of_square, sin_pi, sinc};

/// I0(beta sqrt(1 - u^2)) / I0(beta), which gives the steepest fall for its length and depth; or the same times
/// cos(pi spread u / 2), which makes a low-pass the mean of two whose cuts lie 2 spread / length of Nyquist apart; or the
/// same times 1 - c u^2, with c such that a low-pass falls evenly around its cut.
// SOURCE: common | Kaiser window (J. F. Kaiser, I0-sinh window); 2 sin a cos b = sin(a + b) + sin(a - b)
#[derive(Clone, Copy, Debug)]
pub struct Window {
    beta: f64,
    spread: f64,
    curve: f64,
    scale: f64,
}

impl Window {
    pub fn kaiser(beta: f64) -> Self {
        Window { beta, spread: 0.0, curve: 0.0, scale: 1.0 / bessel_i0_of_square(beta * beta) }
    }

    pub fn with_spread(self, spread: f64) -> Self {
        Window { spread, ..self }
    }

    /// The Kaiser window times 1 - c u^2 that makes the slope of a low-pass's fall stationary at its middle.
    // SOURCE: own | c = M2 / M4, from the window's moments M_k (the mean of u^k over it): the second derivative of its
    // transform is then zero at its centre; docs/dsp/plateau-notes.md "The two windows". For a Kaiser window M2 / M4 is
    // beta i1 / (3 i2), i1 and i2 the modified spherical Bessel functions over i0, with coth(beta) = 1: beta > 20.
    pub fn with_even_slope(self) -> Self {
        let i1 = 1.0 - 1.0 / self.beta;
        let i2 = 1.0 - 3.0 * i1 / self.beta;
        Window { curve: self.beta * i1 / (3.0 * i2), ..self }
    }

    /// The width of a low-pass's fall from its cut to full depth, as a share of Nyquist, times its length.
    // SOURCE: common | the Kaiser window's transform has its first zero at sqrt(1 + (beta/pi)^2) bins
    pub fn reach(&self) -> f64 {
        self.spread + 2.0 * (1.0 + (self.beta / std::f64::consts::PI).powi(2)).sqrt()
    }

    /// The window at u, which runs from -1 to 1 over its length; zero outside.
    pub fn at<T: Real>(&self, u: T) -> T {
        let u2 = u * u;
        let inside = T::from(1.0) - u2;
        if inside.value() < 0.0 {
            return 0.0.into();
        }
        let beta: T = self.beta.into();
        let kaiser = bessel_i0_of_square(beta * beta * inside) * self.scale.into();
        let kaiser = if self.curve == 0.0 { kaiser } else { kaiser * (T::from(1.0) - u2 * self.curve.into()) };
        if self.spread == 0.0 { kaiser } else { kaiser * sin_pi(T::from(0.5) - u * (0.5 * self.spread).into()) }
    }

    /// A low-pass at time t: `length` samples long in all, 6 dB down at `cut` (1 = the Nyquist frequency of these samples).
    /// Not normalised.
    // SOURCE: common | window method for a low-pass FIR
    pub fn low_pass<T: Real>(&self, cut: f64, length: f64, t: T) -> T {
        let cut: T = cut.into();
        cut * sinc(cut * t) * self.at(t * (2.0).into() / length.into())
    }
}
