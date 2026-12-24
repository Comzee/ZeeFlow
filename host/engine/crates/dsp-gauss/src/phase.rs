// SPDX-License-Identifier: MIT
//! Minimum and intermediate phase versions of a [`Bell`], with the magnitude kept.
//!
//! The usual road starts from finished taps: transform, logarithm, cepstrum. Its accuracy suffers from the taps'
//! rounding noise deep in the stop band. Here the magnitude is known as a formula, so the logarithm starts from exact
//! values, and the phase found from it is put on the exact magnitude.

use crate::gaussian::{Bell, DEEP};
use dsp_fir_tools::{exact::{cos_turn, ln, sin_turn}, wide::Fft};
use std::f64::consts::PI;

/// Level added to the magnitude before the logarithm: -326 dB, below everything that is left of the filter. A higher floor
/// rings a little less, but then sound at about that level comes before the filter begins and would have to be kept.
// SOURCE: own | design/12_floor.py: the floor at which ringing and group delay are the published ones, docs/dsp/gauss-notes.md "Phase"
const FLOOR: f64 = 5e-17;

/// The minimum phase is that of a filter at four times the sample rate. The filter is built over a stretch of at least 50
/// `sigma`, twice what is kept, and its cepstrum over four times that.
// SOURCE: own | design/02_phase_and_length.py (b) for the rate; design/05_precision.py: twice the span changes nothing
const OVER: usize = 4;
const SPAN: usize = 4;
fn build_length(bell: &Bell) -> usize {
    ((50.0 * bell.sigma) as usize).next_power_of_two()
}

/// Time kept before and after the arrival of low frequencies, in units of `sigma`. Minimum phase needs next to nothing
/// before it.
// SOURCE: own | design/05_precision.py: what is cut off lies below -270 dB
fn before(q: f64) -> f64 {
    0.5 + 12.5 * (1.0 - q)
}
pub(crate) const AFTER: f64 = 12.0;

/// Taps of `bell` with the share `q` of the minimum phase (0 linear, 1 minimum), and the index of the tap where low
/// frequencies arrive. `density` is taps per sample.
pub fn taps(bell: &Bell, q: f64, density: u32, gain: f64) -> (Vec<f64>, usize) {
    let (build, density) = (build_length(bell), density as usize);
    let spectrum = spectrum(bell, q, build);
    let (before, after) = ((before(q) * bell.sigma) as usize, (AFTER * bell.sigma) as usize);
    let mut taps = vec![0.0; (before + after) * density];
    // One transform per position between two samples: the same band-limited function, read a little later. Its result is
    // real, so a forward transform of the mirrored spectrum serves as the inverse one.
    let fft = Fft::new(2 * build);
    let mut row = vec![(0.0, 0.0); 2 * build];
    for p in 0..density {
        row.fill((0.0, 0.0));
        for (k, &(size, turn)) in spectrum.iter().enumerate() {
            let turn = turn.wrapping_add(fraction((k * p) as f64 / (build * density) as f64));
            let (re, im) = (size * cos_turn(turn), size * sin_turn(turn));
            row[k] = (re, -im);
            if k > 0 {
                row[2 * build - k] = (re, im);
            }
        }
        fft.run(&mut row);
        for n in 0..before + after {
            taps[n * density + p] = row[2 * ((n + build - before) % build)].0;
        }
    }
    let scale = gain / taps.iter().sum::<f64>();
    taps.iter_mut().for_each(|h| *h *= scale);
    (taps, before * density)
}

/// An angle in turns as a fraction of 2^64, for [`cos_turn`].
fn fraction(turns: f64) -> u64 {
    ((turns - turns.floor()) * 2f64.powi(64)) as u64
}

/// Magnitude and phase (as a [`fraction`]) on a grid of `1 / build` of the sample rate, up to where the magnitude has vanished.
// SOURCE: public | Damera-Venkata, Evans, McCaslin, "Design of Optimal Minimum Phase Digital FIR Filters Using Discrete Hilbert Transforms", IEEE Trans. SP 48(5), 2000, eqs. 9, 16-17, https://users.ece.utexas.edu/~bevans/papers/2000/minPhase/minPhase.pdf
// SOURCE: public | the blend q: SoX rate effect, options -M -I -L -p (manual); as described in docs/research/dsp/04-phase-time-domain-apodizing/phase-and-minimum-phase.md section 6
fn spectrum(bell: &Bell, q: f64, build: usize) -> Vec<(f64, u64)> {
    let span = SPAN * build;
    let m = OVER * span;
    let nyquists = |k: usize| k.min(m - k) as f64 * 2.0 / span as f64;
    let fft = Fft::new(m);
    // Real and even, so its forward transform is also the inverse one.
    let mut c: Vec<(f64, f64)> = (0..m).map(|k| (ln(bell.response(nyquists(k)) + FLOOR), 0.0)).collect();
    fft.run(&mut c);
    // Fold the even cepstrum onto positive times. Its first moment is the delay of low frequencies.
    let mut delay = 0.0;
    for (n, v) in c.iter_mut().enumerate() {
        let weight = if n == 0 || n == m / 2 { 1.0 } else if n < m / 2 { 2.0 } else { 0.0 };
        *v = (v.0 * weight / m as f64, 0.0);
        delay += n as f64 * v.0;
    }
    // Its last digits are rounding noise. A millionth of a sample is close enough, and then every tap is well defined.
    let delay = (delay * 1048576.0).round() / 1048576.0;
    fft.run(&mut c);
    let last = ((bell.cut_nyquists() + (DEEP + 1.0) * bell.width()) * build as f64 / 2.0).ceil() as usize;
    (0..=last.min(build - 1))
        .map(|k| {
            let j = k * SPAN;
            // Taking the low-frequency delay out puts it at time zero for every q.
            (bell.response(nyquists(j)), fraction(q * (c[j].1 / (2.0 * PI) + j as f64 / m as f64 * delay)))
        })
        .collect()
}
