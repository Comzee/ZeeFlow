// SPDX-License-Identifier: MIT
//! STAND-IN for the filter designs, which are another part of the project: a plain windowed sinc,
//! enough to test and time this engine. Do not listen to it for its own sake.

use dsp_api::{Fir, FirDesign, Phase};
use dsp_convolver::route::ratio;
use std::f64::consts::PI;

/// Kaiser-windowed sinc, linear phase.
#[derive(Clone, Copy, Debug)]
pub struct WindowedSinc {
    /// Length, in periods of the lower of the two rates.
    pub periods: f64,
    /// Middle of the roll-off, as a share of the lower rate's Nyquist frequency.
    pub cut: f64,
    /// Kaiser's beta; the stopband lies near -(beta / 0.1102 + 8.7) dB.
    // SOURCE: common | Kaiser window design formulas
    pub beta: f64,
}

impl FirDesign for WindowedSinc {
    fn name(&self) -> &'static str {
        "stand-in windowed sinc"
    }

    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        let (up, down) = ratio(source_hz, output_hz);
        // the taps run at source * up = output * down; one period of the lower rate is this many taps
        let period = up.max(down) as f64;
        let half = (self.periods * period / 2.0).round();
        let taps: Vec<f64> = (0..=2 * half as usize)
            .map(|i| {
                let t = i as f64 - half;
                let x = PI * self.cut * t / period;
                let sinc = if t == 0.0 { 1.0 } else { x.sin() / x };
                sinc * bessel_i0(self.beta * (1.0 - (t / half).powi(2)).max(0.0).sqrt())
            })
            .collect();
        let gain = up as f64 / taps.iter().sum::<f64>();
        Some(Fir { name: self.name(), up, down, taps: taps.iter().map(|t| t * gain).collect(), centre: half, phase: Phase::Linear })
    }
}

/// Modified Bessel function of order 0, by its power series.
// SOURCE: common | power series of I0
fn bessel_i0(x: f64) -> f64 {
    let q = x * x / 4.0;
    let (mut term, mut sum, mut k) = (1.0, 1.0, 1.0);
    while term > sum * 1e-17 {
        term *= q / (k * k);
        sum += term;
        k += 1.0;
    }
    sum
}
