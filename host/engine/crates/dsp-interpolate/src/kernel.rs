// SPDX-License-Identifier: MIT
//! The one interpolation formula behind every filter of this crate:
//!
//! ```text
//! y(t) = sum over n of  x[n] * sinc(t - n) * sinh(beta * sqrt(1 - u^2)) / sinh(beta),   u = (t - n) / half
//! ```
//!
//! Shannon's series made finite by a window. Each tap is an explicit formula. At t = n it gives back x[n] exactly.

use std::f64::consts::PI;

/// sin(pi x) / (pi x), exactly 0 at the other whole numbers.
// SOURCE: common | cardinal series (Whittaker, Kotelnikov, Shannon)
pub fn sinc(x: f64) -> f64 {
    if x == 0.0 {
        return 1.0;
    }
    let whole = x.round();
    let sign = if whole % 2.0 == 0.0 { 1.0 } else { -1.0 };
    sign * (PI * (x - whole)).sin() / (PI * x)
}

/// sinh(beta * sqrt(1 - u^2)) / sinh(beta), zero outside |u| < 1. Written so that it neither overflows nor cancels.
// SOURCE: public | Kircheis, Potts, Tasche, "Some remarks on regularized Shannon sampling formulas", 2024, eq. (1.6), https://arxiv.org/abs/2407.16401
pub fn window(u: f64, beta: f64) -> f64 {
    let square = (1.0 - u) * (1.0 + u);
    if square <= 0.0 {
        return 0.0;
    }
    let root = square.sqrt();
    (-beta * u * u / (1.0 + root)).exp() * (-2.0 * beta * root).exp_m1() / (-2.0 * beta).exp_m1()
}

/// Best window shape for a kernel `taps` long whose signal reaches up to `pass` cycles per sample.
// SOURCE: public | Kircheis, Potts, Tasche 2024, Theorem 4.2: beta = m (pi - delta), here with m = taps/2 and delta = 2 pi pass
pub fn best_beta(taps: usize, pass: f64) -> f64 {
    PI / 2.0 * taps as f64 * (1.0 - 2.0 * pass)
}

/// The formula with its length and shape, for a stage that works on some input stream.
#[derive(Clone, Copy, Debug)]
pub struct Kernel {
    /// Zero crossings covered, both sides together.
    pub length: usize,
    /// Window shape; the depth of the stopband is about e^-beta.
    pub beta: f64,
    /// 1 to interpolate; above 1 the whole kernel is that much wider, to lower a rate.
    pub stretch: f64,
    /// The -6 dB point as a share of Nyquist (of the input's, or of 1/stretch of it). Only with 1 do the input samples
    /// come back unchanged.
    pub cut: f64,
}

impl Kernel {
    /// Value at a distance of `t` input samples.
    pub fn at(&self, t: f64) -> f64 {
        let x = t / self.stretch;
        self.cut * sinc(self.cut * x) * window(2.0 * x / self.length as f64, self.beta) / self.stretch
    }

    /// Input samples a stage must hold to apply the kernel; a multiple of 4, for the vector loops.
    pub fn span(&self) -> usize {
        ((self.length as f64 * self.stretch / 4.0).ceil() as usize) * 4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_samples_pass_exactly() {
        let kernel = Kernel { length: 36, beta: 26.0, stretch: 1.0, cut: 1.0 };
        assert_eq!(kernel.at(0.0), 1.0);
        assert!((1..40).all(|n| kernel.at(n as f64) == 0.0 && kernel.at(-n as f64) == 0.0));
    }

    #[test]
    fn window_matches_its_definition() {
        for beta in [1.0f64, 17.0, 22.5] {
            for u in [0.0f64, 0.1, 0.5, 0.9, 0.999] {
                let direct = (beta * (1.0 - u * u).sqrt()).sinh() / beta.sinh();
                assert!((window(u, beta) / direct - 1.0).abs() < 1e-13);
            }
        }
        assert_eq!(window(1.0, 20.0), 0.0);
    }
}
