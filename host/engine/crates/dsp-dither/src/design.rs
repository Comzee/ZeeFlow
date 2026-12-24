// SPDX-License-Identifier: MIT
//! The error filters. Most shapers come from one routine, [`shelf`]; `fir-4`, `slope-5` and those that follow published curves are a few
//! constants each.

use crate::Mode;
use std::f64::consts::PI;

/// Second-order part of a noise transfer function, (1 + b1/z + b2/z^2) / (1 + a1/z + a2/z^2).
/// The leading ones make it realisable: the present error passes unchanged, only past errors are filtered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    pub b: [f64; 2],
    pub a: [f64; 2],
}

impl Section {
    /// Squared magnitude at `f` cycles per sample.
    // SOURCE: common | frequency response of a second-order section
    pub fn power(&self, f: f64) -> f64 {
        let (s1, c1) = (2.0 * PI * f).sin_cos();
        let (s2, c2) = (4.0 * PI * f).sin_cos();
        let square = |[p, q]: [f64; 2]| (1.0 + p * c1 + q * c2).powi(2) + (p * s1 + q * s2).powi(2);
        square(self.b) / square(self.a)
    }
}

/// Upper edge of the quiet band.
fn band_edge(rate_hz: f64) -> f64 {
    // SOURCE: common | 20 kHz, the usual upper limit of hearing
    // SOURCE: own | below 88.2 kHz there is little or no room above 20 kHz, so the band shrinks with the rate
    20_000f64.min(rate_hz * 20.0 / 88.2)
}

/// The error filter of a mode; empty for the plain dithers.
pub fn error_filter(mode: Mode, rate_hz: u32) -> Vec<Section> {
    let rate = rate_hz as f64;
    let band = band_edge(rate);
    match mode {
        // SOURCE: common | first-order error feedback, 1 - 1/z: a shelf of +6.02 dB is a factor of 2, which puts the pole at 0
        Mode::Shelf1 => shelf(1, band / rate, 2.0),
        // SOURCE: own | (1 - a/z) / (1 + a/z), as much gain at the top as loss at the bottom. a = 0.65 is the strongest in steps of 0.05
        //         with a peak under +14 dB and a total under +6 dB; docs/dsp/dither.md "The shapers"
        Mode::Peak1 => vec![Section { b: [-0.65, 0.0], a: [0.65, 0.0] }],
        // SOURCE: own | design/choices.py part 2: a gentle slope in two steps, a third of the band edge and the band edge
        Mode::Slope4 => [shelf(2, band / 3.0 / rate, from_db(2.5)), shelf(2, band / rate, from_db(5.5))].concat(),
        // SOURCE: own | design/constants.py part 1: least squares, factored into two sections
        Mode::Fir4 => vec![
            Section { b: [-0.4358257209288141, -0.21491847625539434], a: [0.0, 0.0] },
            Section { b: [-0.7798925548510028, 0.6931695981498067], a: [0.0, 0.0] },
        ],
        // SOURCE: own | design/choices.py part 1: why +5 and +8 dB
        Mode::Shelf5 => shelf(5, band / rate, from_db(5.0)),
        Mode::Shelf9 => shelf(9, band / rate, from_db(8.0)),
        // SOURCE: own | design/constants.py part 3: ripple and pull. The edge is 20 kHz at 352.8 and at 176.4 kHz and scales with the rate
        Mode::Deep5 => pulled_shelf(5, 20.0 / 352.8, 40.0, 2.0),
        Mode::Deep9 => pulled_shelf(9, 20.0 / 176.4, 38.0, 1.25),
        // SOURCE: own | design/choices.py part 3: a wide third-order slope times a twelfth-order shelf at 20 kHz
        Mode::Slope15 => [shelf(3, 0.0475f64.max(band / rate), from_db(9.0)), shelf(12, band / rate, from_db(0.75))].concat(),
        // SOURCE: own | design/constants.py part 2: five zeros at 0 Hz, one pole pair and three real poles
        Mode::Slope5 => {
            let (re, im) = (0.2469728204870993f64, 0.8025714112760886f64);
            let (p, q, r) = (0.6186451685032878, 0.9083995577450149, 0.9823580325584017);
            vec![
                Section { b: [-2.0, 1.0], a: [-2.0 * re, re * re + im * im] },
                Section { b: [-2.0, 1.0], a: [-(p + q), p * q] },
                Section { b: [-1.0, 0.0], a: [-r, 0.0] },
            ]
        }
        // SOURCE: own | docs/dsp/dither-notes.md "Fixed shapes", first-order fit with rectangular drive
        Mode::Rise1 => vec![Section { b: [-0.08, 0.0], a: [0.9, 0.0] }],
        // SOURCE: own | design/published.py part 2: least-squares fits to published noise curves (Archimago 2019 and 2022, addresses there)
        Mode::Tilt4 => vec![Section { b: [-1.0618, 0.325], a: [0.0, 0.0] }, Section { b: [0.0697, 0.2346], a: [0.0, 0.0] }],
        Mode::Step5 => vec![
            Section { b: [-2.0, 1.0], a: [-1.5008, 0.5971] },
            Section { b: [-1.9363, 0.9659], a: [-1.5771, 0.7444] },
            Section { b: [-1.0, 0.0], a: [-0.9625, 0.0] },
        ],
        Mode::Step9 => vec![
            Section { b: [-1.8458, 0.9227], a: [-1.4864, 0.8093] },
            Section { b: [0.706, 0.3577], a: [0.0, 0.0] },
            Section { b: [-0.5087, 0.3379], a: [0.0, 0.0] },
            Section { b: [0.4868, -0.1694], a: [0.0, 0.0] },
            Section { b: [-1.0, 0.0], a: [0.0, 0.0] },
        ],
        Mode::Round | Mode::Rect | Mode::Tri | Mode::Tilt | Mode::Bell | Mode::Gaussian
        | Mode::WideRect | Mode::Treble | Mode::NarrowBell => Vec::new(),
    }
}

fn from_db(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// Noise transfer function of the given order: equal ripples, as low as possible, from 0 to `edge` (in cycles per sample),
/// then a rise without a peak to `gain` at half the rate.
///
/// It is a Chebyshev type II high-pass, scaled so that its impulse response starts with 1. Order, edge and gain fix
/// it completely. The more gain above the edge, the less noise below: the average in dB over frequency is always 0.
// SOURCE: common | Chebyshev type II (inverse Chebyshev) high-pass and bilinear transform, any filter-design textbook
// SOURCE: public | R. Schreier, "The Delta-Sigma Toolbox", documentation, function synthesizeChebyshevNTF: this filter type as a noise
//         transfer function. The idea only; its code was not read
// SOURCE: public | M. A. Gerzon, P. G. Craven, "Optimal Noise Shaping and Dither of Digital Signals", AES 87th Convention, 1989,
//         preprint 2822: the average in dB, as restated in docs/research/dsp/06-dither-noise-shaping/noise-shaping-theory-and-limits.md section 3
pub fn shelf(order: usize, edge: f64, gain: f64) -> Vec<Section> {
    // SOURCE: common | bisection. The gain grows with mu; 100 halvings of 0..50 reach the last bit
    let (mut low, mut high) = (0.0, 50.0);
    for _ in 0..100 {
        let mu = 0.5 * (low + high);
        let (_, reached) = chebyshev(order, edge, mu);
        if reached < gain { low = mu } else { high = mu }
    }
    chebyshev(order, edge, low).0
}

/// The high-pass for one value of its ripple parameter `mu`, and its gain at half the rate.
// SOURCE: own | docs/dsp/dither-notes.md "The shelf routine": the coefficients below, from the textbook poles and zeros
fn chebyshev(order: usize, edge: f64, mu: f64) -> (Vec<Section>, f64) {
    let w = (PI * edge).tan();
    let mut gain = 1.0;
    let mut sections = Vec::with_capacity(order.div_ceil(2));
    for k in 0..order / 2 {
        let (sin, cos) = (PI * (2 * k + 1) as f64 / (2 * order) as f64).sin_cos();
        let zero = (w * cos).powi(2);
        let damping = 2.0 * w * mu.sinh() * sin;
        let radius = (w * mu.sinh() * sin).powi(2) + (w * mu.cosh() * cos).powi(2);
        let norm = 1.0 + damping + radius;
        sections.push(Section {
            b: [-2.0 * (1.0 - zero) / (1.0 + zero), 1.0],
            a: [-2.0 * (1.0 - radius) / norm, (1.0 - damping + radius) / norm],
        });
        gain *= norm / (1.0 + zero);
    }
    if order % 2 == 1 {
        let pole = w * mu.sinh();
        sections.push(Section { b: [-1.0, 0.0], a: [-(1.0 - pole) / (1.0 + pole), 0.0] });
        gain *= 1.0 + pole;
    }
    (sections, gain)
}

/// The Chebyshev shelf given by the depth of its ripples, with its zeros drawn towards 0 Hz: deeper below, shallower near the edge.
/// A zero at the angle u * edge moves to u^pull * edge.
// SOURCE: own | design/constants.py part 3 shows what each pull buys
fn pulled_shelf(order: usize, edge: f64, ripple_db: f64, pull: f64) -> Vec<Section> {
    // SOURCE: common | Chebyshev type II: ripple depth against mu
    let mu = (10f64.powf(ripple_db / 10.0) - 1.0).sqrt().asinh() / order as f64;
    let mut sections = chebyshev(order, edge, mu).0;
    let edge = 2.0 * PI * edge;
    for s in sections.iter_mut().filter(|s| s.b[1] == 1.0) {
        let angle = (-0.5 * s.b[0]).acos();
        s.b[0] = -2.0 * (edge * (angle / edge).powf(pull)).cos();
    }
    sections
}

/// The predicted noise of a mode at a rate.
/// For rounding and signal-dependent modes this assumes independent, uniformly distributed fractional inputs.
pub struct Noise {
    mode: Mode,
    rate: f64,
    filter: Vec<Section>,
}

impl Noise {
    pub fn new(mode: Mode, rate_hz: u32) -> Self {
        Noise { mode, rate: rate_hz as f64, filter: error_filter(mode, rate_hz) }
    }

    /// Power density at a frequency, relative to the flat floor of `Tri` (1/4 step^2 spread over the whole band).
    pub fn density(&self, hz: f64) -> f64 {
        let f = hz / self.rate;
        // SOURCE: public | S. P. Lipshitz, R. A. Wannamaker, J. Vanderkooy, "Quantization and Dither: A Theoretical Survey", JAES 40(5),
        //         1992: total error = variance of the dither + step^2/12
        match self.mode {
            Mode::Round => 1.0 / 3.0,
            Mode::Rect => 2.0 / 3.0,
            // SOURCE: own | docs/dsp/dither-notes.md "Dither levels" and "Fixed shapes", mean powers with busy input
            Mode::WideRect => 5.0 / 3.0,
            Mode::NarrowBell => 7.0 / 9.0,
            Mode::Rise1 => self.filter[0].power(f) * (2.0 / 3.0),
            // SOURCE: own | docs/dsp/dither-notes.md "Alternating dither", sum of the geometric autocovariance
            Mode::Treble => {
                let p = 5.0 / 8.0;
                let colour = (1.0 - p * p) / (1.0 + p * p + 2.0 * p * (2.0 * PI * f).cos());
                (1.0 + (1.0 + crate::dither::EXTRA.powi(2)) * colour) / 3.0
            }
            Mode::Tri => 1.0,
            Mode::Bell => 4.0 / 3.0,
            Mode::Gaussian => 4.0 * 0.65 * 0.65 + 1.0 / 3.0,
            // SOURCE: public | Wannamaker 1997 (see lib.rs), Corollary 5.1 and eq. 5.12, for the difference of two rectangular values
            Mode::Tilt => (1.0 + 4.0 * (PI * f).sin().powi(2)) / 3.0,
            _ => self.filter.iter().map(|s| s.power(f)).product(),
        }
    }

    /// Noise in 0 to 20 kHz for words of `bits` bits, in dB relative to a full-scale sine.
    pub fn in_band(&self, bits: u32) -> f64 {
        const POINTS: usize = 2000;
        let nyquist = self.rate / 2.0;
        let top = nyquist.min(20_000.0);
        let mean = (0..POINTS).map(|k| self.density((k as f64 + 0.5) / POINTS as f64 * top)).sum::<f64>() / POINTS as f64;
        let step = 2f64.powi(1 - bits as i32);
        // SOURCE: common | the power of a full-scale sine is 1/2
        let sine = 0.5;
        10.0 * (mean * step * step / 4.0 * top / nyquist / sine).log10()
    }
}
