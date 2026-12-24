// SPDX-License-Identifier: MIT
//! The plain filter: a sinc of ordinary length under a Kaiser window, in three phases with one magnitude.

use dsp_api::{Fir, FirDesign, Phase};
use dsp_fir_tools::exact::{bessel_i0, ratio, sinc, sum};
use dsp_fir_tools::stages;
use rustfft::{FftPlannerScalar, num_complex::Complex64};
use std::f64::consts::TAU;

/// Length in samples of the lower rate.
// SOURCE: own | design/fit_public_curves.py, fitted to the Sautium HQPlayer atlas v1 (2026), https://sautium.net/hqplayer/atlas/ , CC BY 4.0
const SPAN: u64 = 133;
/// The -6 dB point: 0.9535 of the lower rate's Nyquist frequency.
// SOURCE: own | the same fit
const CUT: (u64, u64) = (1907, 2000);
/// Shape of the Kaiser window, for 170 dB.
// SOURCE: own | the same fit; common | Kaiser's formula beta = 0.1102 (depth - 8.7)
const BETA: f64 = 17.775;
/// Longest table: the phase versions need a transform of about 45 times this length.
// SOURCE: own | a limit on memory, 256 MB while designing
const MOST_TAPS: u64 = 1 << 18;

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
}

impl FirDesign for Plain {
    fn name(&self) -> &'static str {
        self.name
    }

    /// The whole conversion in one table. Equal rates give a single tap: nothing to do.
    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        let (up, down) = ratio(source_hz, output_hz)?;
        let phase = match self.share {
            0.0 => Phase::Linear,
            1.0 => Phase::Minimum,
            _ => Phase::Intermediate,
        };
        if up == down {
            return Some(Fir { name: self.name, up, down, taps: vec![1.0], centre: 0.0, phase });
        }
        let step = up.max(down) as u64;
        let half = SPAN * step / 2;
        if 2 * half > MOST_TAPS {
            return None;
        }
        // SOURCE: common | windowed-sinc design
        let tap = |n: u64| {
            let inside = ((half - n) as f64 / half as f64) * ((half + n) as f64 / half as f64);
            sinc(CUT.0 * n, CUT.1 * step) * bessel_i0(BETA * inside.sqrt())
        };
        let right: Vec<f64> = (0..=half).map(tap).collect();
        let mut taps: Vec<f64> = right.iter().skip(1).rev().chain(&right).copied().collect();
        let mut centre = half as f64;
        if self.share > 0.0 {
            taps = lean(&taps, self.share);
        }
        let gain = up as f64 / sum(taps.iter().copied());
        taps.iter_mut().for_each(|h| *h *= gain);
        if self.share > 0.0 {
            // The delay of low frequencies: the first moment.
            centre = sum(taps.iter().enumerate().map(|(n, h)| n as f64 * h)) / up as f64;
        }
        Some(Fir { name: self.name, up, down, taps, centre, phase })
    }
}

/// Transform length / filter length, at least.
// SOURCE: own | design/phase_study.py: 4 costs 0.4 dB of stop band, 64 gains nothing
const OVERSIZE: usize = 16;
/// Magnitudes below this (-200 dB) count as this in the logarithm, which has no limit at the stop band's zeros.
// SOURCE: public | the need: Damera-Venkata, Evans, McCaslin, "Design of Optimal Minimum Phase Digital FIR Filters Using Discrete Hilbert Transforms", IEEE Trans. SP 48(5), 2000, https://users.ece.utexas.edu/~bevans/papers/2000/minPhase/minPhase.pdf
// SOURCE: own | the value: design/phase_study.py: -160 dB costs 11 dB of stop band, -220 gains nothing
const FLOOR: f64 = 1e-10;
/// Room before and after the centre of a leaning filter, in halves of the original length.
// SOURCE: own | design/phase_study.py: with 1.0 and 1.2 the stop band ends at 148 instead of 169 dB
const LEAD: f64 = 1.3;
const TAIL: f64 = 1.5;

/// The same magnitude with `share` of the minimum phase. `taps` is symmetric with an odd length.
fn lean(taps: &[f64], share: f64) -> Vec<f64> {
    let half = taps.len() / 2;
    let halves = |x: f64| (x * half as f64).round() as usize;
    // Minimum phase needs no lead and fits the original length.
    let (lead, len) = if share == 1.0 { (0, taps.len()) } else { (halves(LEAD), halves(LEAD) + halves(TAIL) + 1) };
    let m = (OVERSIZE * len).next_power_of_two();
    // The scalar planner gives the same taps on every processor.
    let mut planner = FftPlannerScalar::new();
    let (forward, inverse) = (planner.plan_fft_forward(m), planner.plan_fft_inverse(m));
    // With its centre at time zero the filter has a real spectrum.
    let mut spectrum = vec![Complex64::ZERO; m];
    let level = sum(taps.iter().copied());
    for (i, h) in taps.iter().enumerate() {
        spectrum[(i + m - half) % m].re = h / level;
    }
    forward.process(&mut spectrum);
    // SOURCE: common | minimum phase from the folded real cepstrum (Oppenheim and Schafer, "Discrete-Time Signal Processing")
    let mut phase: Vec<Complex64> =
        spectrum.iter().map(|a| (0.5 * (a.re * a.re + FLOOR * FLOOR).ln() / m as f64).into()).collect();
    inverse.process(&mut phase);
    for (n, c) in phase.iter_mut().enumerate() {
        let fold = if n == 0 || n == m / 2 { 1.0 } else if n < m / 2 { 2.0 } else { 0.0 };
        *c = (c.re * fold).into();
    }
    forward.process(&mut phase);
    // SOURCE: public | the blend at equal magnitude: SoX rate effect, options -M -I -L -p (manual); as described in docs/research/dsp/04-phase-time-domain-apodizing/phase-and-minimum-phase.md
    for (k, (a, p)) in spectrum.iter_mut().zip(&phase).enumerate() {
        let shift = TAU * ((k * lead) % m) as f64 / m as f64;
        *a = Complex64::from_polar(a.re.abs(), share * p.im - shift);
    }
    // The upper half mirrors the lower.
    for k in 1..m / 2 {
        spectrum[m - k] = spectrum[k].conj();
    }
    spectrum[m / 2] = Complex64::ZERO;
    inverse.process(&mut spectrum);
    spectrum[..len].iter().map(|c| c.re).collect()
}
