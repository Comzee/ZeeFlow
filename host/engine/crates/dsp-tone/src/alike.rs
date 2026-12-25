// SPDX-License-Identifier: MIT
//! How much louder music gets through a filter, by a model of loudness for two ears: so that "with" and "without" can be compared fairly.
//!
//! A shortened form of the standard model: no spread between bands, because the curves here are smooth over a band, and steady sound only.

use crate::headphone::erb;
use num_complex::Complex64 as C;

/// What the left ear gets from the left and the right channel, and the right ear from the same two, at a frequency in Hz.
pub type AtEars<'a> = &'a dyn Fn(f64) -> [[C; 2]; 2];

/// Music on the average: Hz, level in a third of an octave, and how far the side lies under the middle, dB.
// SOURCE: own | a rounded curve of the kind published for popular music (flat to 100 Hz, then falling faster and faster), from memory; what other
// music does to the result: design/stage_compare.py
const MUSIC: [(f64, f64, f64); 9] = [
    (20.0, -14.0, 16.0), (40.0, -4.0, 16.0), (60.0, 0.0, 16.0), (100.0, -1.0, 14.0), (200.0, -4.0, 10.0), (1000.0, -9.0, 8.0), (4000.0, -14.0, 7.0), (10_000.0, -22.0, 6.0), (16_000.0, -30.0, 6.0),
];
/// Level of the loudest third of an octave at the ear, dB SPL: music at about 75 dB.
const LOUDEST: f64 = 68.0;

/// Threshold in quiet as excitation, dB, below 500 Hz.
// SOURCE: public | B. C. J. Moore, B. R. Glasberg, T. Baer, "A model for the prediction of thresholds, loudness, and partial loudness", JAES 45, 1997, and
// ANSI S3.4-2007: threshold, gain, exponent and constant, from memory; that two ears are 1.5 times as loud as one is checked in tests/stage.rs
const THRESHOLD: [(f64, f64); 11] =
    [(50.0, 28.18), (63.0, 23.9), (80.0, 19.2), (100.0, 15.68), (125.0, 12.67), (160.0, 10.09), (200.0, 8.08), (250.0, 6.3), (315.0, 5.3), (400.0, 4.5), (500.0, 3.63)];
const EXPONENT: [(f64, f64); 6] = [(-25.0, 0.26692), (-20.0, 0.25016), (-15.0, 0.23679), (-10.0, 0.22228), (-5.0, 0.21055), (0.0, 0.2)];
const CONSTANT: [(f64, f64); 6] = [(-25.0, 8.8), (-20.0, 7.6), (-15.0, 6.6), (-10.0, 5.8), (-5.0, 5.2), (0.0, 4.62)];

fn line(points: &[(f64, f64)], x: f64) -> f64 {
    let i = points.partition_point(|p| p.0 < x).clamp(1, points.len() - 1);
    let ((a, u), (b, v)) = (points[i - 1], points[i]);
    u + (v - u) * ((x - a) / (b - a)).clamp(0.0, 1.0)
}

struct Band {
    /// Power at each ear, re 0 dB SPL.
    ears: [f64; 2],
    gain: f64,
    exponent: f64,
    constant: f64,
}

/// Loudness of one ear in one band, without its constant factor.
fn specific(b: &Band, power: f64) -> f64 {
    ((b.gain * power + b.constant).powf(b.exponent) - b.constant.powf(b.exponent)).max(0.0)
}

/// Both ears: each is held back by the other, so that the same sound at both is 1.5 times as loud as at one.
// SOURCE: public | B. C. J. Moore, B. R. Glasberg, "Modeling binaural loudness", JASA 121(3), 2007: 2 / (1 + sech(ratio)^1.5978), without the smoothing between bands
fn loudness(bands: &[Band], factor: f64) -> f64 {
    let held = |own: f64, other: f64| if own > 0.0 { own * 0.5 * (1.0 + (other / own).min(300.0).cosh().recip().powf(1.5978)) } else { 0.0 };
    bands.iter().map(|b| b.ears.map(|p| specific(b, factor * p))).map(|[l, r]| held(l, r) + held(r, l)).sum()
}

fn bands(ears: AtEars) -> Vec<Band> {
    const FINE: usize = 9;
    // Steps of half an auditory band from 40 Hz to 16 kHz.
    let hz = |number: f64| (10f64.powf(number / 21.4) - 1.0) / 4.37e-3;
    (0..73)
        .map(|i| {
            let centre = hz(1.55 + 0.5 * i as f64);
            let i = MUSIC.partition_point(|m| m.0 < centre).clamp(1, MUSIC.len() - 1);
            let (a, b) = (MUSIC[i - 1], MUSIC[i]);
            let t = ((centre / a.0).ln() / (b.0 / a.0).ln()).clamp(0.0, 1.0);
            let level = LOUDEST + a.1 + t * (b.1 - a.1) + 10.0 * (erb(centre) / (0.2316 * centre)).log10();
            let side = a.2 + t * (b.2 - a.2);
            let (side, all) = (10f64.powf(-side / 10.0), 10f64.powf(level / 10.0));
            let mut power = [0.0; 2];
            for k in 0..FINE {
                let h = ears(centre + erb(centre) * ((k as f64 + 0.5) / FINE as f64 - 0.5));
                for (p, [l, r]) in power.iter_mut().zip(h) {
                    *p += all / FINE as f64 * ((l + r).norm_sqr() + side * (l - r).norm_sqr()) / (1.0 + side);
                }
            }
            let gain = 3.63 - line(&THRESHOLD, centre);
            Band { ears: power, gain: 10f64.powf(gain / 10.0), exponent: line(&EXPONENT, gain), constant: line(&CONSTANT, gain) }
        })
        .collect()
}

/// By how many dB `without` has to be turned up so that music is as loud as `with`. Below 0: turned down.
// SOURCE: common | bisection; loudness rises with the level
pub fn louder_db(with: AtEars, without: AtEars) -> f64 {
    let (with, without) = (loudness(&bands(with), 1.0), bands(without));
    let (mut a, mut b) = (-130.0, 130.0);
    for _ in 0..60 {
        let m = 0.5 * (a + b);
        if loudness(&without, 10f64.powf(m / 10.0)) < with { a = m } else { b = m }
    }
    0.5 * (a + b)
}
