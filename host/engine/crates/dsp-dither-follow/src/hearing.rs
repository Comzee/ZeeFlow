// SPDX-License-Identifier: MIT
//! The few figures about the ear.

/// The threshold of hearing in a free field, dB SPL.
// SOURCE: research | ISO 389-7:2005 Table 1, as given in docs/research/dsp/05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md
//         section 1; the points between from ISO 226:2003; 20 kHz after Ashihara 2006, section 3 of that page
const THRESHOLD: [(f64, f64); 30] = [
    (20.0, 78.5), (31.5, 59.5), (50.0, 44.0), (80.0, 31.5), (100.0, 26.5), (125.0, 22.1), (160.0, 17.9), (200.0, 14.4), (250.0, 11.4),
    (315.0, 8.6), (400.0, 6.2), (500.0, 4.4), (630.0, 3.0), (800.0, 2.2), (1000.0, 2.4), (1250.0, 3.5), (1600.0, 1.7), (2000.0, -1.3),
    (2500.0, -4.2), (3000.0, -5.8), (4000.0, -5.4), (5000.0, -1.5), (6000.0, 4.3), (8000.0, 12.6), (10_000.0, 13.9), (12_500.0, 12.3),
    (14_000.0, 18.4), (16_000.0, 40.2), (18_000.0, 73.2), (20_000.0, 90.0),
];

/// How much better two ears hear noise that is not where the music is, dB. The noises of the two channels are independent, the music
/// mostly stands in the middle, and a channel does not know the other: so it is always taken off.
// SOURCE: public | binaural masking level difference: I. J. Hirsh, JASA 20, 1948; N. I. Durlach, H. S. Colburn, Handbook of Perception IV, 1978;
//         15 dB at 250 Hz falling to 3 dB from 2 kHz up, as remembered
const UNMASK: [(f64, f64); 4] = [(250.0, 15.0), (500.0, 12.0), (1000.0, 8.0), (2000.0, 3.0)];

/// Straight lines over the logarithm of the frequency, level beyond the ends.
fn on(points: &[(f64, f64)], hz: f64) -> f64 {
    let Some(i) = points.iter().position(|p| p.0 >= hz) else { return points[points.len() - 1].1 };
    if i == 0 {
        return points[0].1;
    }
    let ((f, a), (g, b)) = (points[i - 1], points[i]);
    a + (b - a) * (hz.ln() - f.ln()) / (g.ln() - f.ln())
}

pub fn threshold(hz: f64) -> f64 {
    on(&THRESHOLD, hz)
}

pub fn unmask(hz: f64) -> f64 {
    on(&UNMASK, hz)
}

// SOURCE: public | B. R. Glasberg, B. C. J. Moore, "Derivation of auditory filter shapes from notched-noise data", Hearing Research 47, 1990:
//         the width of the ear's filter, and the scale on which each is one wide
pub fn width(hz: f64) -> f64 {
    24.7 * (4.37e-3 * hz + 1.0)
}

pub fn scale(hz: f64) -> f64 {
    21.4 * (4.37e-3 * hz + 1.0).log10()
}

pub fn hz(scale: f64) -> f64 {
    (10f64.powf(scale / 21.4) - 1.0) / 4.37e-3
}
