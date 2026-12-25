// SPDX-License-Identifier: MIT
//! From one or more measurements of a headphone to the correction that is best for ears and seatings nobody has measured.
//!
//! A measurement holds four things: the headphone, the ear of the rig, this one seating of the pads, and noise. Only the first is the listener's to
//! correct. Taken as random curves of known size and width, the best estimate of the first is linear and has one answer. Where a
//! measurement can be trusted it is followed; where it is mostly somebody's ear, only its broad part is, and less than in full.

use crate::correction::{Correction, CorrectionSpec, Curve, Measured, check};
use crate::ir::Ir;
use crate::{Result, err};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadphoneSpec {
    /// How many different rigs (measuring heads) the files come from. The rest are seatings on the same ones.
    pub rigs: usize,
    /// dB. A boost costs its own size in level.
    pub most_boost: f64,
}

impl Default for HeadphoneSpec {
    // SOURCE: own | design/headphone_bound.py: from 6 to 4 dB costs 0.01 dB of accuracy at other ears and gives back 0.5 dB of level
    fn default() -> Self {
        HeadphoneSpec { rigs: 1, most_boost: 4.0 }
    }
}

impl HeadphoneSpec {
    /// For this many files.
    pub(crate) fn check(&self, files: usize) -> Result<()> {
        // SOURCE: own | the most a file is averaged with; far above any use
        if !(1..=1000).contains(&files) || !(1..=files).contains(&self.rigs) {
            return err("`rigs` is the number of different measuring heads: at least 1, and no more than there are files");
        }
        if !(0.0..=MOST_DB).contains(&self.most_boost) {
            return err("the boost of a headphone correction is limited to 0 to 12 dB");
        }
        Ok(())
    }
}

/// Neither a boost nor a cut goes further.
// SOURCE: own | twice what is left of a usual headphone after its level is matched: design/headphone_study.py
const MOST_DB: f64 = 12.0;

/// How much a kind of curve varies: dB at some frequencies, and over how many octaves it hangs together.
type Part = (&'static [(f64, f64)], f64);
// SOURCE: own | rounded from the ranges in docs/research/dsp/11-level-headroom-eq-convolution/headphone-correction.md section 3 (after Moller and others 1995 above all);
// what twice or half of them does: design/headphone_bound.py
const MODEL: [Part; 2] = [(&[(20.0, 6.0), (100.0, 5.0), (400.0, 3.0), (20e3, 3.0)], 0.5), (&[(20.0, 0.6), (100.0, 1.0), (300.0, 2.0), (7e3, 2.0), (20e3, 1.0)], 0.15)];
const EAR: [Part; 2] = [(&[(20.0, 0.1), (1e3, 0.4), (4e3, 1.6), (6.5e3, 3.0), (9e3, 4.0), (20e3, 4.0)], 0.12), (&[(20.0, 0.1), (1e3, 0.3), (3e3, 1.0), (6e3, 1.5), (20e3, 1.5)], 0.4)];
const SEATING: [Part; 2] = [(&[(20.0, 2.0), (80.0, 1.8), (300.0, 0.5), (1e3, 0.1), (20e3, 0.1)], 0.8), (&[(20.0, 0.1), (2e3, 0.3), (6e3, 1.0), (9e3, 1.8), (20e3, 2.0)], 0.1)];
const NOISE_DB: f64 = 0.2;
/// The level of a measurement says nothing.
const LEVEL_DB: f64 = 30.0;

/// Straight lines over log frequency; `x` is log2 Hz.
fn size(points: &[(f64, f64)], x: f64) -> f64 {
    let i = points.partition_point(|p| p.0.log2() < x).clamp(1, points.len() - 1);
    let ((a, u), (b, v)) = (points[i - 1], points[i]);
    u + (v - u) * ((x - a.log2()) / (b / a).log2()).clamp(0.0, 1.0)
}
fn together(parts: &[Part], x: f64, y: f64) -> f64 {
    parts.iter().map(|(sd, width)| size(sd, x) * size(sd, y) * (-0.5 * ((x - y) / width).powi(2)).exp()).sum()
}

/// Cells per octave in which the estimate is made; one in four of the correction's own.
// SOURCE: own | three within the narrowest width above
const STEP: usize = 4;

/// The correction for the headphone behind `measured`. All files must be made for the same target.
// SOURCE: common | best linear estimate of a random curve (N. Wiener 1949; as kriging, G. Matheron 1963)
// SOURCE: own | what counts as the headphone's and what does not: docs/dsp/stage-notes.md "The correction"
pub fn estimate(measured: &[Measured], target: Option<&Measured>, spec: &HeadphoneSpec) -> Result<Correction> {
    spec.check(measured.len())?;
    measured.iter().chain(target).try_for_each(check)?;
    let low = measured.iter().map(|m| m.hz[0]).fold(20.0, f64::max);
    let high = measured.iter().map(|m| m.hz[m.hz.len() - 1]).fold(20_000.0, f64::min);
    // SOURCE: own | the level is matched over the ear's bands from here, so there must be some of them
    if !(low <= 200.0 && high >= 5000.0) {
        return err(format!("a headphone correction needs a measurement from 200 Hz or lower to 5 kHz or higher; this one has {low:.0} to {high:.0} Hz"));
    }
    let band = (low, high);
    let mut mean: Vec<f64> = Vec::new();
    for m in measured {
        let c = Curve::from_points(&m.hz, &m.db, band);
        mean.resize(c.y.len(), 0.0);
        mean.iter_mut().zip(&c.y).for_each(|(a, y)| *a += y / measured.len() as f64);
    }
    if let Some(t) = target {
        mean.iter_mut().zip(&Curve::from_points(&t.hz, &t.db, band).y).for_each(|(a, y)| *a -= y);
    }
    let start = band.0.log2();
    let x = |i: usize| start + i as f64 / crate::correction::PER_OCTAVE;
    let at: Vec<usize> = (0..mean.len()).step_by(STEP).collect();
    let error: Vec<f64> = at.iter().map(|i| mean[i.saturating_sub(STEP / 2)..(i + STEP / 2 + 1).min(mean.len())].iter()).map(|c| c.clone().sum::<f64>() / c.len() as f64).collect();
    let n = at.len();
    let mut a = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..=i {
            let (p, q) = (x(at[i]), x(at[j]));
            let own = if i == j { NOISE_DB * NOISE_DB } else { 0.0 };
            a[i * n + j] = together(&MODEL, p, q) + together(&EAR, p, q) / spec.rigs as f64 + together(&SEATING, p, q) / measured.len() as f64 + LEVEL_DB * LEVEL_DB + own;
        }
    }
    let weights = solve(a, error);
    let mut y: Vec<f64> = (0..mean.len()).map(|k| -at.iter().zip(&weights).map(|(i, w)| w * together(&MODEL, x(k), x(*i))).sum::<f64>()).collect();
    // SOURCE: own | far above any level a file can have, far below where sums overflow; not a number fails it too
    if y.iter().any(|v| !matches!(v.abs(), 0.0..=1e6)) {
        return err("the measurement is outside the numerical range");
    }
    // What a limit cuts off is made up for by the level, not by the shape: for a given most boost no curve is nearer in the mean square.
    // SOURCE: own | docs/dsp/stage-notes.md "The correction"
    let hearing: Vec<f64> = (0..y.len()).map(|k| x(k).exp2()).map(|f| if (50.0..=16_000.0).contains(&f) { f / erb(f) } else { 0.0 }).collect();
    let all: f64 = hearing.iter().sum();
    for _ in 0..30 {
        let level = y.iter().zip(&hearing).map(|(y, w)| y * w).sum::<f64>() / all;
        y.iter_mut().for_each(|y| *y = (*y - level).clamp(-MOST_DB, spec.most_boost));
    }
    Ok(Correction::from_curve(Curve { start, y }, band))
}

/// The correction as a filter of minimum phase, no longer than it has to be.
// SOURCE: own | 3e-3 of the absolute sum is left out: under 0.03 dB of the curve for a third of the length, docs/dsp/stage-notes.md "Speed"
pub fn filter(correction: &Correction, rate: u32) -> Result<Ir> {
    let mut h = correction.fir(&CorrectionSpec::default(), rate)?;
    let mut left = 3e-3 * h.taps.iter().map(|t| t.abs()).sum::<f64>();
    let much = h.taps.iter().rposition(|t| {
        left -= t.abs();
        left < 0.0
    });
    h.taps.truncate(much.map_or(1, |i| i + 1));
    h.check()?;
    Ok(h)
}

/// Width of an auditory band in Hz.
// SOURCE: public | B. R. Glasberg, B. C. J. Moore, "Derivation of auditory filter shapes from notched-noise data", Hearing Research 47, 1990
pub(crate) fn erb(hz: f64) -> f64 {
    24.7 * (4.37e-3 * hz + 1.0)
}

/// Solves a symmetric positive system given by its lower half, row by row.
// SOURCE: common | Cholesky decomposition
fn solve(mut a: Vec<f64>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for i in 0..n {
        for j in 0..=i {
            let s = a[i * n + j] - (0..j).map(|k| a[i * n + k] * a[j * n + k]).sum::<f64>();
            a[i * n + j] = if i == j { s.sqrt() } else { s / a[j * n + j] };
        }
        b[i] = (b[i] - (0..i).map(|k| a[i * n + k] * b[k]).sum::<f64>()) / a[i * n + i];
    }
    for i in (0..n).rev() {
        b[i] = (b[i] - (i + 1..n).map(|k| a[k * n + i] * b[k]).sum::<f64>()) / a[i * n + i];
    }
    b
}
