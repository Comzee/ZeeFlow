// SPDX-License-Identifier: MIT
//! The resonances of the room from all measurements at once. Wherever the microphone stands and whichever loudspeaker plays, a room
//! rings at the same frequencies and dies away as fast; only the strengths differ. So one set of poles is looked for in all of them
//! together, which finds it far better than any single curve shows it.

use crate::algebra::{eigenvalues, hermitian, least_squares};
use crate::spectrum::{BINS, STEP, hz};
use num_complex::Complex64 as C;
use std::f64::consts::{PI, TAU};

/// One resonance: where it is, how fast it dies away, and how loud it is in the steady sound of a tone at its own frequency,
/// for each response it was looked for in.
#[derive(Clone, Debug)]
pub struct Mode {
    pub hz: f64,
    /// Amplitude falls as e^(-damping t); 60 dB take 6.91 / damping seconds.
    pub damping: f64,
    pub strength: Vec<f64>,
}
impl Mode {
    pub fn t60(&self) -> f64 {
        1000f64.ln() / self.damping
    }
    pub fn q(&self) -> f64 {
        PI * self.hz / self.damping
    }
}

// Pieces of 24 Hz for one second: 24 complex samples hold up to six resonances, more than there are in a room below 100 Hz.
// SOURCE: own | docs/dsp/room-notes.md "Finding the resonances"
const WIDTH: f64 = 24.0;
const COUNT: usize = 24;
const START: f64 = 0.02;

/// One response around `f0`, moved to 0 Hz and thinned out to `WIDTH` samples a second.
fn zoom(x: &[C], f0: f64) -> Vec<C> {
    let first = ((f0 - WIDTH / 2.0) / STEP).ceil().max(0.0) as usize;
    let last = (((f0 + WIDTH / 2.0) / STEP).floor() as usize).min(BINS - 1);
    (0..COUNT)
        .map(|i| {
            let t = START + i as f64 / WIDTH;
            (first..=last)
                .map(|k| {
                    let d = hz(k) - f0;
                    let w = ((WIDTH / 2.0 - d.abs()) / (WIDTH / 4.0)).clamp(0.0, 1.0);
                    x[k] * (w * w * (3.0 - 2.0 * w)) * C::from_polar(STEP, TAU * d * t)
                })
                .sum()
        })
        .collect()
}

/// Poles in one piece, as damping and hertz.
// SOURCE: public | ESPRIT: R. Roy, T. Kailath, IEEE Trans. ASSP 37(7), 984-995, 1989
// SOURCE: public | one set of poles for many places: Y. Haneda, S. Makino, Y. Kaneda, "Common acoustical pole and zero modeling of
// room transfer functions", IEEE Trans. SAP 2(2), 320-328, 1994
fn piece(responses: &[&[C]], f0: f64) -> Vec<(f64, f64)> {
    const L: usize = COUNT / 2;
    let mut r = vec![C::default(); L * L];
    for x in responses {
        let y = zoom(x, f0);
        let size = y[..4].iter().map(|c| c.norm_sqr()).sum::<f64>() / 4.0 + 1e-300; // every place counts the same
        for s in y.windows(L) {
            for i in 0..L {
                (0..L).for_each(|j| r[i * L + j] += s[i] * s[j].conj() / size);
            }
        }
    }
    let (values, vectors) = hermitian(r, L);
    let middle = 0.5 * (values[L / 2 - 1] + values[L / 2]);
    let floor = (values[0] * 1e-5).max(12.0 * middle);
    let order = values.iter().filter(|v| **v > floor).count().clamp(1, L / 2);
    // The signals' space, once without its last and once without its first sample: one is the other, moved on by one sample.
    let part = |from: usize| (from..from + L - 1).flat_map(|i| (0..order).map(move |k| (i, k))).map(|(i, k)| vectors[k][i]).collect::<Vec<C>>();
    let step = least_squares(&part(0), &part(1), order, order);
    eigenvalues(step, order)
        .into_iter()
        .filter(|z| z.norm_sqr() > 0.0)
        .map(|z| (-z.norm().ln() * WIDTH, f0 + z.arg() * WIDTH / TAU))
        .filter(|(d, _)| (0.5..60.0).contains(d))
        .collect()
}

/// All resonances from `low` to `high` Hz and their strengths in every response.
pub fn find(responses: &[&[C]], low: f64, high: f64) -> Vec<Mode> {
    let step = WIDTH * 0.4;
    let mut found: Vec<(f64, f64)> = Vec::new();
    let mut f0 = low + step / 2.0;
    while f0 < high {
        found.extend(piece(responses, f0).into_iter().filter(|(_, f)| (f - f0).abs() <= step / 2.0));
        f0 += step;
    }
    // The frequency at which a resonance rings is a little below the one its band is written for: |s| instead of its imaginary part.
    found
        .iter()
        .map(|&(damping, f)| {
            let near: Vec<(f64, f64)> = found.iter().copied().filter(|(_, g)| (g - f).abs() < 9.0).collect();
            let me = near.iter().position(|n| *n == (damping, f)).unwrap_or(0);
            let basis: Vec<C> = (0..COUNT)
                .flat_map(|i| {
                    let t = START + i as f64 / WIDTH;
                    near.iter().map(move |(d, g)| C::from_polar((-d * t).exp(), TAU * (g - f) * t))
                })
                .collect();
            let signals: Vec<Vec<C>> = responses.iter().map(|x| zoom(x, f)).collect();
            let right: Vec<C> = (0..COUNT).flat_map(|i| signals.iter().map(move |s| s[i])).collect();
            let share = least_squares(&basis, &right, near.len(), signals.len());
            let strength = (0..signals.len()).map(|p| share[me * signals.len() + p].norm() / damping).collect();
            Mode { hz: f, damping, strength }
        })
        .collect()
}
