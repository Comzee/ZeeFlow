// SPDX-License-Identifier: MIT
//! From a measured response to the filter that corrects it: for a DAC, a headphone or a loudspeaker.
//!
//! The user supplies the measurement; nothing about any product is included here.

use crate::fft::inverse;
use crate::ir::Ir;
use crate::phase::{minimum_phase, short_part};
use crate::{err, read_text, unmarked, Result};
use num_complex::Complex64 as C;
use std::f64::consts::{LN_10, PI, TAU};
use std::path::Path;

/// Points of a response: Hz, dB and, if known, degrees. Rising frequency.
#[derive(Clone, Debug, PartialEq)]
pub struct Measured {
    pub hz: Vec<f64>,
    pub db: Vec<f64>,
    pub degrees: Option<Vec<f64>>,
}

impl Measured {
    pub fn read(path: &Path) -> Result<Measured> {
        Measured::parse(&read_text(path)?).or_else(|e| err(format!("{}: {e}", path.display())))
    }

    /// Two or three columns (Hz, dB, degrees) parted by spaces, tabs, commas or semicolons: the "FRD" format, REW's text
    /// export, or a CSV file. Lines that do not start with a number are skipped. Where something else parts the columns, a comma
    /// inside a number is a decimal comma, unless the line makes no sense that way.
    // SOURCE: public | FRD-style text export: "REW help: File menu"
    pub fn parse(text: &str) -> Result<Measured> {
        let mut rows: Vec<[f64; 3]> = Vec::new();
        for line in unmarked(text).lines() {
            let usable = |f: &Vec<f64>| f.len() >= 2 && f[0] > 0.0 && f.iter().take(3).all(|v| v.is_finite());
            let columns: Vec<&str> = line.split([' ', '\t', ';']).map(|s| s.trim_end_matches(',')).filter(|s| !s.is_empty()).collect();
            let fields: Vec<f64> = if columns.len() > 1 {
                columns.iter().map_while(|s| s.replace(',', ".").parse().ok()).collect()
            } else {
                line.split(',').map_while(|s| s.trim().parse().ok()).collect()
            };
            // Commas between the numbers and words behind them: there the words brought the spaces, and every comma parts two columns.
            let plain = || line.split([' ', '\t', ',', ';']).filter(|s| !s.is_empty()).map_while(|s| s.parse().ok()).collect();
            if let Some(fields) = Some(fields).filter(usable).or_else(|| Some(plain()).filter(usable)) {
                rows.push([fields[0], fields[1], fields.get(2).copied().unwrap_or(f64::NAN)]);
            }
        }
        rows.sort_by(|a, b| a[0].total_cmp(&b[0]));
        rows.dedup_by(|a, b| a[0] == b[0]);
        if rows.len() < 2 {
            return err("fewer than two lines with a frequency and a level");
        }
        let column = |i: usize| rows.iter().map(|r| r[i]).collect::<Vec<f64>>();
        // The rows that are left count: a repeated line may lack its phase, or have been the only one with it.
        let degrees = rows.iter().all(|r| r[2].is_finite()).then(|| column(2));
        Ok(Measured { hz: column(0), db: column(1), degrees })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CorrectionPhase {
    /// Right for errors that are minimum phase themselves: analog filters, headphones.
    Minimum,
    /// Leaves the phase alone. Right for the droop of a sample-and-hold.
    Linear,
    /// Undoes the measured phase too (needs a phase column).
    Measured,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CorrectionSpec {
    /// Corrected band. Below it the correction stays level, above it returns to 0 dB within an octave.
    pub band_hz: (f64, f64),
    /// Limits, dB, both positive.
    pub most_boost: f64,
    pub most_cut: f64,
    /// Smoothing width in octaves; 0 for none.
    pub smooth: f64,
    /// 1 corrects in full, 0.5 half the way.
    pub strength: f64,
    pub phase: CorrectionPhase,
    /// Longest pre-ringing in seconds, for the last two kinds of phase.
    pub limit: Option<f64>,
}

impl Default for CorrectionSpec {
    // SOURCE: own | docs/dsp/tone-notes.md "Correction of a measurement": gentle limits; the +6 dB cap on boosts is also AutoEq's default
    // (docs/research/dsp/11-level-headroom-eq-convolution/headphone-correction.md section 5)
    fn default() -> Self {
        CorrectionSpec { band_hz: (20.0, 20_000.0), most_boost: 6.0, most_cut: 12.0, smooth: 1.0 / 12.0, strength: 1.0, phase: CorrectionPhase::Minimum, limit: None }
    }
}

/// Points per octave of the working grid.
// SOURCE: own | four points within the narrowest useful smoothing, 1/24 octave; docs/dsp/tone-notes.md "Correction of a measurement"
pub(crate) const PER_OCTAVE: f64 = 96.0;

/// A curve on an even grid of log frequency.
pub(crate) struct Curve {
    pub(crate) start: f64, // log2 Hz
    pub(crate) y: Vec<f64>,
}

impl Curve {
    /// Mean of the points that fall into a grid cell, a straight line between points where they are sparse.
    pub(crate) fn from_points(hz: &[f64], y: &[f64], band: (f64, f64)) -> Curve {
        let start = band.0.log2();
        let n = ((band.1.log2() - start) * PER_OCTAVE).ceil() as usize + 1;
        let at = |i: usize| (start + i as f64 / PER_OCTAVE).exp2();
        let half = (0.5 / PER_OCTAVE).exp2();
        let y = (0..n)
            .map(|i| {
                let f = at(i);
                let (a, b) = (hz.partition_point(|h| *h < f / half), hz.partition_point(|h| *h < f * half));
                if b >= a + 2 {
                    return y[a..b].iter().sum::<f64>() / (b - a) as f64;
                }
                let j = hz.partition_point(|h| *h < f).clamp(1, hz.len() - 1);
                let t = ((f / hz[j - 1]).ln() / (hz[j] / hz[j - 1]).ln()).clamp(0.0, 1.0);
                y[j - 1] + t * (y[j] - y[j - 1])
            })
            .collect();
        Curve { start, y }
    }

    /// Local straight-line fit under a Gaussian: smooths without bending the ends or a slope.
    // SOURCE: common | local linear regression (Cleveland; "loess") with a Gaussian kernel, width = full width at half height
    fn smooth(&mut self, octaves: f64) {
        let sigma = octaves * PER_OCTAVE / 2.3548;
        if sigma < 0.3 {
            return;
        }
        let reach = (4.0 * sigma).ceil() as isize;
        let weight: Vec<f64> = (0..=reach).map(|i| (-0.5 * (i as f64 / sigma).powi(2)).exp()).collect();
        let old = std::mem::take(&mut self.y);
        self.y = (0..old.len() as isize)
            .map(|i| {
                let (mut s0, mut s1, mut s2, mut t0, mut t1) = (0.0, 0.0, 0.0, 0.0, 0.0);
                for j in (i - reach).max(0)..=(i + reach).min(old.len() as isize - 1) {
                    let (x, w, y) = ((j - i) as f64, weight[(j - i).unsigned_abs()], old[j as usize]);
                    s0 += w;
                    s1 += w * x;
                    s2 += w * x * x;
                    t0 += w * y;
                    t1 += w * x * y;
                }
                (s2 * t0 - s1 * t1) / (s0 * s2 - s1 * s1)
            })
            .collect();
    }

    fn at(&self, hz: f64) -> f64 {
        let x = ((hz.log2() - self.start) * PER_OCTAVE).clamp(0.0, (self.y.len() - 1) as f64);
        let i = (x as usize).min(self.y.len() - 2);
        self.y[i] + (x - i as f64) * (self.y[i + 1] - self.y[i])
    }
}

/// Columns that can be worked with.
pub(crate) fn check(m: &Measured) -> Result<()> {
    let valid = |v: &[f64]| v.len() == m.hz.len() && v.iter().all(|x| x.is_finite());
    let rising = m.hz.len() >= 2 && m.hz[0] > 0.0 && m.hz.windows(2).all(|v| v[0] < v[1]);
    if !rising || !valid(&m.hz) || !valid(&m.db) || m.degrees.as_ref().is_some_and(|v| !valid(v)) {
        return err("a measurement needs columns of the same length without gaps, and rising frequencies above 0 Hz");
    }
    Ok(())
}

/// The correction in dB (and in radians, if the phase is corrected too) as a function of frequency.
pub struct Correction {
    db: Curve,
    radians: Option<Curve>,
    band: (f64, f64),
}

impl Correction {
    /// A curve that was worked out elsewhere.
    pub(crate) fn from_curve(db: Curve, band: (f64, f64)) -> Correction {
        Correction { db, radians: None, band }
    }

    /// `target` is the wanted response; without one it is flat. The level is matched around 1 kHz, so the filter leaves
    /// the loudness as it is.
    // SOURCE: common | equalisation by the inverse of a smoothed response, limited in band and gain
    // SOURCE: own | order of the steps and the level match, docs/dsp/tone-notes.md "Correction of a measurement"
    pub fn new(measured: &Measured, target: Option<&Measured>, spec: &CorrectionSpec) -> Result<Correction> {
        let CorrectionSpec { band_hz: (lo, hi), most_boost, most_cut, smooth, strength, phase, .. } = *spec;
        if !(lo > 0.0 && hi > 1.05 * lo && hi.is_finite()) {
            return err("the band to correct must run from a low to a high frequency");
        }
        // SOURCE: own | the same +-120 dB as for a band: docs/dsp/tone-notes.md "Finite levels"
        if !((0.0..=120.0).contains(&most_boost) && (0.0..=120.0).contains(&most_cut) && (0.0..=3.0).contains(&smooth) && (0.0..=1.0).contains(&strength)) {
            return err("boost and cut limits must be 0 to 120 dB, smoothing must be 0 to 3 octaves, strength 0 to 1");
        }
        std::iter::once(measured).chain(target).try_for_each(check)?;
        // Where the measurement ends, the correction ends.
        let band = (lo.max(measured.hz[0]), hi.min(measured.hz[measured.hz.len() - 1]));
        if band.1 <= 1.05 * band.0 {
            return err(format!("the measurement covers nothing of {lo} to {hi} Hz"));
        }
        let mut db = Curve::from_points(&measured.hz, &measured.db, band);
        db.smooth(smooth);
        if let Some(t) = target {
            let t = Curve::from_points(&t.hz, &t.db, band);
            db.y.iter_mut().zip(&t.y).for_each(|(m, t)| *m -= t);
        }
        // SOURCE: own | mean over the octave around 1 kHz, or over the whole band if that lies outside it
        let around: Vec<f64> = (0..db.y.len()).filter(|i| (db.start + *i as f64 / PER_OCTAVE - 1000f64.log2()).abs() <= 0.5).map(|i| db.y[i]).collect();
        let around = if around.is_empty() { &db.y } else { &around };
        let level = around.iter().sum::<f64>() / around.len() as f64;
        db.y.iter_mut().for_each(|y| *y = (-strength * (*y - level)).clamp(-most_cut, most_boost));

        let radians = match (phase, &measured.degrees) {
            (CorrectionPhase::Measured, None) => return err("the measurement has no phase column; choose minimum or linear phase"),
            (CorrectionPhase::Measured, Some(deg)) => {
                let mut c = Curve::from_points(&measured.hz, &excess(&measured.hz, deg, band), band);
                c.smooth(smooth);
                c.y.iter_mut().for_each(|p| *p *= -strength);
                Some(c)
            }
            _ => None,
        };
        if db.y.iter().chain(radians.iter().flat_map(|c| &c.y)).any(|y| !y.is_finite()) {
            return err("the measurement is outside the numerical range");
        }
        Ok(Correction { db, radians, band })
    }

    /// Fades to nothing within the octave above the band.
    fn fade(&self, hz: f64) -> f64 {
        let t = (hz / self.band.1).log2().clamp(0.0, 1.0);
        0.5 + 0.5 * (PI * t).cos()
    }
    pub fn db(&self, hz: f64) -> f64 {
        self.db.at(hz.max(self.band.0).min(self.band.1)) * self.fade(hz)
    }
    fn radians(&self, hz: f64) -> f64 {
        // straight to zero at 0 Hz, where the phase of a real filter must vanish
        self.radians.as_ref().map_or(0.0, |c| c.at(hz.max(self.band.0).min(self.band.1)) * self.fade(hz) * (hz / self.band.0).min(1.0))
    }

    /// The filter for one output rate.
    pub fn fir(&self, spec: &CorrectionSpec, rate: u32) -> Result<Ir> {
        if rate < 8000 {
            return err(format!("{rate} Hz is too low a rate"));
        }
        // Room for four periods of the lowest frequency on either side, up to 2^22 points.
        // SOURCE: own | docs/dsp/tone-notes.md "Correction of a measurement"
        let n = ((8.0 * rate as f64 / self.band.0.max(5.0)) as usize).next_power_of_two().clamp(8192, 1 << 22);
        let hz = |k: usize| k as f64 * rate as f64 / n as f64;
        let log: Vec<f64> = (0..=n / 2).map(|k| self.db(hz(k).max(1e-3)) * LN_10 / 20.0).collect();
        let own = minimum_phase(&log, n);
        let phase = match spec.phase {
            CorrectionPhase::Minimum => own,
            kind => {
                let wanted = |k: usize| if kind == CorrectionPhase::Measured { self.radians(hz(k)) } else { 0.0 };
                let mut undo: Vec<f64> = (0..=n / 2).map(|k| own[k] - wanted(k)).collect();
                if let Some(t) = spec.limit {
                    undo = short_part(&undo, n, t.max(0.0) * rate as f64);
                }
                let mut phase: Vec<f64> = own.iter().zip(undo).map(|(p, u)| p - u).collect();
                if kind == CorrectionPhase::Measured {
                    // A real filter is real at half its rate: over the last 5 % of the band the phase turns to the nearest such value.
                    // SOURCE: own | docs/dsp/tone-notes.md "Measured phase at the band edge"
                    let top = n / 2;
                    let width = top / 20;
                    let turn = PI * (phase[top] / PI).round() - phase[top];
                    for i in 0..width {
                        phase[top - i] += turn * crate::ease(1.0 - i as f64 / width as f64);
                    }
                }
                phase
            }
        };
        let x = log.iter().zip(phase).map(|(m, p)| C::from_polar(m.exp(), p)).collect();
        let h = inverse(x, n);
        // A minimum-phase filter starts at time zero. What the transform shows before it is the far end of the ringing,
        // wrapped around (corners of the curve, such as the end of the corrected band, ring for long and very softly).
        // SOURCE: own | the parts that are cut off, and what that changes: docs/dsp/tone-notes.md "Correction of a measurement"
        Ok(match spec.phase {
            CorrectionPhase::Minimum => Ir::from_circular(rate, &h, n, 1e-4),
            _ => Ir::from_circular(rate, &h, n / 2, 3e-5),
        })
    }
}

/// Unwrapped phase in radians without its delay and polarity, which are not errors of the response.
// SOURCE: common | phase unwrapping; straight-line fit by least squares, every hertz counting the same
fn excess(hz: &[f64], degrees: &[f64], band: (f64, f64)) -> Vec<f64> {
    let mut phase: Vec<f64> = degrees.iter().map(|d| d.to_radians()).collect();
    for i in 1..phase.len() {
        phase[i] -= TAU * ((phase[i] - phase[i - 1]) / TAU).round();
    }
    let (mut s0, mut s1, mut s2, mut t0, mut t1) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 1..hz.len() {
        if hz[i] >= band.0 && hz[i] <= band.1 {
            let (f, w) = (hz[i], hz[i] - hz[i - 1]);
            s0 += w;
            s1 += w * f;
            s2 += w * f * f;
            t0 += w * phase[i];
            t1 += w * f * phase[i];
        }
    }
    let det = s0 * s2 - s1 * s1;
    if det > 0.0 {
        let slope = (s0 * t1 - s1 * t0) / det;
        let offset = (s2 * t0 - s1 * t1) / det;
        let polarity = PI * (offset / PI).round();
        phase.iter_mut().zip(hz).for_each(|(p, f)| *p -= slope * f + polarity);
    }
    phase
}
