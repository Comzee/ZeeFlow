// SPDX-License-Identifier: MIT
//! The noise filters: what turns one-bit samples into a signal a new modulator can take. All run at the source's rate.
//!
//! Every frequency is stated for DSD64 and is a fixed share of the rate, because the noise in a DSD stream moves with the rate too.

use dsp_from_dsd::design::{Window, centre_of_gravity, convolve, weighted_average, windowed_sinc};
use std::f64::consts::PI;

/// The rate at which frequencies are stated: 64 times 44.1 kHz.
// SOURCE: common | DSD64
pub const DSD64: f64 = 2_822_400.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// The filter of an analogue circuit: all ringing comes after the sound. Butterworth, or with `depth_db` an inverse Chebyshev
    /// filter whose stop band stays that far down. −3 dB at `corner_hz`.
    Early { order: usize, corner_hz: f64, depth_db: Option<f64> },
    /// A sinc of `2 * half + 1` taps under a Kaiser window, half height at `middle_hz`; 0 leaves the bare window, an average that cannot overshoot.
    Sinc { half: usize, middle_hz: f64, beta: f64 },
    /// Flat to `pass_hz`, at least `depth_db` down from `stop_hz` on.
    Edge { pass_hz: f64, stop_hz: f64, depth_db: f64 },
    /// An average weighted with a power of a cosine, `width` samples from zero to zero.
    Cosine { power: i32, width: f64 },
    /// `stages` plain averages of `span` samples, one after the other; `level` lifts the droop in the audio band.
    Comb { stages: usize, span: usize, level: bool },
    /// A noise filter of dsp-from-dsd, by its name there.
    Shared(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoiseFilter {
    pub name: &'static str,
    pub shape: Shape,
}

// SOURCE: public | which kinds to offer (recursive, weighted, band-limited, comb) and the figures 50, 25, 30 kHz, 24 to 45 and 21.5 to 30 kHz: HQPlayer Desktop User Manual 6.3.0, section 4.5
// SOURCE: public | `early-50k`: the filter the SACD standard measures with, 50 kHz, 30 dB per octave: Philips and Sony, Super Audio CD System Description Part 2 v2.0, 2004, D.1 and E.2, https://archive.org/details/super-audio-cd-system-description
// SOURCE: own | orders, depths, lengths and windows: docs/dsp/dsd-to-dsd-notes.md "The filters"
pub const FILTERS: [NoiseFilter; 14] = [
    NoiseFilter { name: "matched", shape: Shape::Shared("matched") },
    NoiseFilter { name: "gentle", shape: Shape::Sinc { half: 80, middle_hz: 58_700.0, beta: 7.857 } },
    NoiseFilter { name: "gentle-deep", shape: Shape::Sinc { half: 160, middle_hz: 55_730.0, beta: 14.0 } },
    NoiseFilter { name: "band", shape: Shape::Edge { pass_hz: 24_000.0, stop_hz: 45_000.0, depth_db: 160.0 } },
    NoiseFilter { name: "wall", shape: Shape::Edge { pass_hz: 21_500.0, stop_hz: 30_000.0, depth_db: 160.0 } },
    NoiseFilter { name: "early-50k", shape: Shape::Early { order: 5, corner_hz: 50_000.0, depth_db: None } },
    NoiseFilter { name: "early-30k", shape: Shape::Early { order: 9, corner_hz: 30_000.0, depth_db: Some(120.0) } },
    NoiseFilter { name: "early-30k-deep", shape: Shape::Early { order: 16, corner_hz: 30_000.0, depth_db: None } },
    NoiseFilter { name: "early-25k", shape: Shape::Early { order: 7, corner_hz: 25_000.0, depth_db: Some(100.0) } },
    NoiseFilter { name: "early-25k-deep", shape: Shape::Early { order: 12, corner_hz: 25_000.0, depth_db: None } },
    NoiseFilter { name: "average", shape: Shape::Sinc { half: 24, middle_hz: 0.0, beta: 10.25 } },
    NoiseFilter { name: "average-long", shape: Shape::Cosine { power: 4, width: 80.0 } },
    NoiseFilter { name: "comb", shape: Shape::Comb { stages: 6, span: 16, level: true } },
    NoiseFilter { name: "comb-plain", shape: Shape::Comb { stages: 5, span: 16, level: false } },
];

pub fn by_name(name: &str) -> Option<&'static NoiseFilter> {
    FILTERS.iter().find(|f| f.name == name)
}

impl NoiseFilter {
    /// The taps, with sum 1, and their centre: the delay at low frequencies.
    pub fn taps(&self) -> (Vec<f64>, f64) {
        let mut taps = match self.shape {
            Shape::Early { order, corner_hz, depth_db } => early(order, corner_hz, depth_db),
            Shape::Sinc { half, middle_hz, beta } => kaiser_sinc(half, middle_hz / DSD64, beta),
            Shape::Edge { pass_hz, stop_hz, depth_db } => edge(pass_hz / DSD64, stop_hz / DSD64, depth_db),
            Shape::Cosine { power, width } => weighted_average(power, width),
            Shape::Comb { stages, span, level } => comb(stages, span, level),
            Shape::Shared(name) => dsp_from_dsd::recipes::noise_filter(name).expect("the name is in that table").taps(1),
        };
        let sum: f64 = taps.iter().sum();
        taps.iter_mut().for_each(|t| *t /= sum);
        let centre = if matches!(self.shape, Shape::Early { .. }) { centre_of_gravity(&taps) } else { (taps.len() - 1) as f64 / 2.0 };
        (taps, centre)
    }
}

/// Flat to `pass`, `depth_db` down from `stop`, in cycles per sample.
pub(crate) fn edge(pass: f64, stop: f64, depth_db: f64) -> Vec<f64> {
    windowed_sinc(pass, stop, depth_db, Window::Kaiser)
}

// SOURCE: common | windowed sinc; Kaiser window with the power series of the Bessel function I0
fn kaiser_sinc(half: usize, middle: f64, beta: f64) -> Vec<f64> {
    let i0 = |x: f64| {
        let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
        while term > sum * 1e-18 {
            term *= (0.5 * x / k) * (0.5 * x / k);
            sum += term;
            k += 1.0;
        }
        sum
    };
    (0..=2 * half)
        .map(|n| {
            let k = n.abs_diff(half) as f64;
            let (x, r) = (2.0 * PI * middle * k, k / (half + 1) as f64);
            (if x == 0.0 { 1.0 } else { x.sin() / x }) * i0(beta * (1.0 - r * r).sqrt())
        })
        .collect()
}

fn comb(stages: usize, span: usize, level: bool) -> Vec<f64> {
    let mut taps = (0..stages).fold(vec![1.0], |t, _| convolve(&t, &vec![1.0; span]));
    if level {
        // SOURCE: own | three taps that make the second derivative at 0 Hz vanish: docs/dsp/dsd-to-dsd-notes.md "The filters"
        // SOURCE: public | the idea of a short compensator: G. Jovanovic Dolecek, M. L. Trejo Torres, "Compensated CIC-Cosine Decimation Filter", ECTI Trans. CIT 4(1), 2010
        let a = stages as f64 / 24.0 * (1.0 - 1.0 / (span * span) as f64);
        let mut lift = vec![0.0; 2 * span + 1];
        (lift[0], lift[span], lift[2 * span]) = (-a, 1.0 + 2.0 * a, -a);
        taps = convolve(&taps, &lift);
    }
    taps
}

/// The impulse response of a recursive filter, run until nothing is left of it. As a list of taps it costs no more than the others and cannot become unstable.
// SOURCE: common | Butterworth and inverse Chebyshev prototypes, bilinear transform with prewarping (Parks and Burrus, Digital Filter Design)
// SOURCE: common | second-order sections as trapezoidal integrators in a loop, exact also at corners far below the rate (Zavalishin, The Art of VA Filter Design; Simper, Cytomic)
fn early(order: usize, corner_hz: f64, depth_db: Option<f64>) -> Vec<f64> {
    let g0 = (PI * corner_hz / DSD64).tan();
    let n = order as f64;
    // inverse Chebyshev: the poles are one over those of a Chebyshev filter; `scale` moves the -3 dB point to 1
    let ripple = depth_db.map(|d| (10f64.powf(d / 10.0) - 1.0).sqrt());
    let (sinh, cosh, scale) = match ripple {
        Some(r) => ((r.asinh() / n).sinh(), (r.asinh() / n).cosh(), (r.acosh() / n).cosh()),
        None => (1.0, 1.0, 1.0),
    };
    // SOURCE: own | all five are over well before this many samples (a test)
    let mut h = vec![0.0; 12_000];
    h[0] = 1.0;
    for i in 0..order.div_ceil(2) {
        let angle = PI * (2 * i + 1) as f64 / (2.0 * n);
        let (mut s1, mut s2) = (0.0, 0.0);
        if 2 * i + 1 == order {
            let g = g0 * scale / sinh;
            for x in &mut h {
                let v = (*x - s1) * g / (1.0 + g);
                *x = v + s1;
                s1 = *x + v;
            }
            continue;
        }
        let (re, im) = (sinh * angle.sin(), cosh * angle.cos());
        let radius = re.hypot(im);
        let (g, k) = (g0 * scale / radius, 2.0 * re / radius);
        let notch = if ripple.is_some() { (angle.cos() / radius).powi(2) } else { 0.0 };
        let a = 1.0 / (1.0 + g * (g + k));
        for x in &mut h {
            let v = *x - s2;
            let band = a * s1 + g * a * v;
            let low = s2 + g * a * s1 + g * g * a * v;
            (s1, s2) = (2.0 * band - s1, 2.0 * low - s2);
            *x = low + notch * (*x - k * band - low);
        }
    }
    let peak = h.iter().fold(0.0, |a: f64, x| a.max(x.abs()));
    h.truncate(h.iter().rposition(|x| x.abs() > 1e-16 * peak).map_or(1, |last| last + 1));
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recursive_responses_have_died_away() {
        for f in FILTERS.iter().filter(|f| matches!(f.shape, Shape::Early { .. })) {
            let length = f.taps().0.len();
            println!("{}: {length}", f.name);
            assert!(length < 8_000, "{}: {length}", f.name);
        }
    }
}
