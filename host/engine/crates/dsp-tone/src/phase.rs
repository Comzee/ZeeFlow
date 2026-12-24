// SPDX-License-Identifier: MIT
//! From sections to FIR filters, with any phase between minimum and linear.
//!
//! A linear-phase version of a filter sounds before the event as long as it rings after it. How long that is depends
//! on each feature of the curve: a narrow bass filter takes a tenth of a second, a broad treble one less than a
//! millisecond. So the limit is applied where the time constants are visible: the phase is taken to the "quefrency"
//! domain, where a feature that rings for t seconds sits near t, and only what lies below the limit is turned into
//! linear phase. The magnitude never changes; long features stay minimum phase, short ones become linear.

use crate::biquad::{Biquad, Point};
use crate::fft::{bin, forward, inverse};
use crate::ir::Ir;
use crate::section::{Section, remainder};
use crate::{err, Result};
use num_complex::Complex64 as C;
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FirPhase {
    Minimum,
    /// Linear, with at most this much ringing before the event, in seconds.
    Linear { limit: Option<f64> },
    /// The limit as a wall: a section whose ringing fits is wholly linear, any other wholly minimum phase, and nothing at
    /// all sounds earlier.
    Strict { limit: f64 },
}

/// What is cut off at both ends of a response, as a part of its absolute sum: -150 dB. The magnitude cannot change
/// by more than that.
// SOURCE: own | bound |H error| <= sum of the dropped |taps|; value in docs/dsp/tone-notes.md "FIR filters and the limit on pre-ringing"
pub(crate) const TRIM: f64 = 3e-8;
/// Longest transform. A filter that needs more is refused with a message.
// SOURCE: own | the longest filter takes 0.8 GB while it is designed; docs/dsp/tone-notes.md "FIR filters and the limit on pre-ringing"
const LARGEST: usize = 1 << 23;

/// Part of a phase curve (bins 0 ..= n/2, odd about 0) made of features shorter than `limit` samples.
// SOURCE: common | complex cepstrum: log magnitude and phase as even and odd parts of one real sequence (Oppenheim & Schafer)
// SOURCE: own | limiting pre-ringing by a window on the odd part, and the raised-cosine shape: design/prering_study.py, docs/dsp/tone-notes.md "FIR filters and the limit on pre-ringing"
pub(crate) fn short_part(phase: &[f64], n: usize, limit: f64) -> Vec<f64> {
    let mut s = inverse(phase.iter().map(|p| C::new(0.0, -p)).collect(), n);
    for (i, v) in s.iter_mut().enumerate() {
        let t = i.min(n - i) as f64;
        *v *= if t < limit { 0.5 + 0.5 * (PI * t / limit).cos() } else { 0.0 };
    }
    forward(&s, n).into_iter().map(|c| -c.im).collect()
}

/// Minimum phase that belongs to a log magnitude (natural log, bins 0 ..= n/2).
// SOURCE: common | folding the real cepstrum (Oppenheim & Schafer, homomorphic processing)
pub(crate) fn minimum_phase(log_magnitude: &[f64], n: usize) -> Vec<f64> {
    let mut c = inverse(log_magnitude.iter().map(|m| C::new(*m, 0.0)).collect(), n);
    for (i, v) in c.iter_mut().enumerate() {
        *v *= if i == 0 || 2 * i == n { 1.0 } else if 2 * i < n { 2.0 } else { 0.0 };
    }
    forward(&c, n).into_iter().map(|c| c.im).collect()
}

/// Length of the transform for a chain of sections. The pole that rings longest has fallen to 1e-10 (23 time constants) by a
/// quarter of it; the same again before time zero, and twice that where memory allows, for the slowly falling ends of a
/// linear-phase notch.
// SOURCE: own | docs/dsp/tone-notes.md "FIR filters and the limit on pre-ringing"
fn length(bands: &[Band], rate: u32) -> Result<usize> {
    let longest = bands.iter().flat_map(|b| &b.pair).map(|s| s.time_constant()).fold(0.0, f64::max) * 23.0;
    if !(2.0 * longest <= LARGEST as f64) {
        return err(format!("a section rings for {:.1} s, too long for a FIR filter at {rate} Hz; keep the equaliser as it is", longest / rate as f64));
    }
    Ok(((4.0 * longest) as usize).max(4096).next_power_of_two().min(LARGEST))
}

/// One FIR for a chain of sections. Sections marked `true` stay as they are unless a time limit decides; sections that are
/// not minimum phase, such as all-passes, always do: their phase is their purpose.
pub fn to_fir(sections: &[(Biquad, bool)], phase: FirPhase, rate: u32) -> Result<Ir> {
    let bands: Vec<_> = sections.iter().map(|&(s, keep)| Band { pair: [s, Biquad::IDENTITY], exact: None, keep }).collect();
    convert(&bands, phase, rate)
}

/// One band of an equaliser: whatever supplies its curve is made linear together, or not at all.
// SOURCE: own | docs/dsp/tone-notes.md "Whole bands"
#[derive(Clone, Copy)]
pub(crate) struct Band {
    pub pair: [Biquad; 2],
    /// The section whose [`remainder`] belongs to the band. Not for all-passes: what they lack reaches ahead of time zero.
    pub exact: Option<Section>,
    pub keep: bool,
}

/// One FIR for all bands. A time limit of 0 or more decides alone which bands become linear; without one the marks do.
// SOURCE: public | J. Laako, HQPlayer Desktop manual 6.3.0, 2026, section 7, p. 46, https://signalyst.com/hqplayer-desktop/
pub(crate) fn convert(bands: &[Band], phase: FirPhase, rate: u32) -> Result<Ir> {
    let limit = match phase {
        FirPhase::Minimum => Some(0.0),
        FirPhase::Linear { limit } => limit,
        FirPhase::Strict { limit } => Some(limit),
    }
    .filter(|t| *t >= 0.0);
    let mut chosen = bands.to_vec();
    for band in &mut chosen {
        band.keep = limit.map_or(band.keep, |t| t == 0.0) || !band.pair.iter().all(Biquad::is_minimum_phase);
    }
    match (phase, limit) {
        (FirPhase::Strict { .. }, Some(t)) => strict(chosen, t, rate),
        _ => render(&chosen, limit.filter(|t| *t > 0.0), rate),
    }
}

/// The sections' responses multiplied, bins 0 ..= n/2.
fn product(bands: &[Band], n: usize) -> Vec<C> {
    let sections: Vec<&Biquad> = bands.iter().flat_map(|b| &b.pair).filter(|s| **s != Biquad::IDENTITY).collect();
    (0..=n / 2).map(|k| Point::new(bin(k, n))).map(|p| sections.iter().map(|s| s.at(&p)).product()).collect()
}

/// Adds the sections' own phase, which is what makes them linear once it is taken out.
fn add_phase<'a>(undo: &mut [f64], bands: impl Iterator<Item = &'a Band>, n: usize) {
    let sections: Vec<&Biquad> = bands.flat_map(|b| &b.pair).filter(|s| **s != Biquad::IDENTITY).collect();
    for (k, u) in undo.iter_mut().enumerate() {
        let point = Point::new(bin(k, n));
        *u += sections.iter().map(|s| s.minimum_phase_angle(&point)).sum::<f64>();
    }
}

/// What the exact bands among `bands` lack, all together, on the grid of their sections: `each` gets bin, value and unwrapped angle.
// SOURCE: common | unwrapping: the angle grows by the principal argument of each step
fn missing<'a>(bands: impl Iterator<Item = &'a Band>, n: usize, rate: u32, mut each: impl FnMut(usize, C, f64)) {
    let exact: Vec<Section> = bands.filter_map(|b| b.exact).collect();
    if let Some(rest) = remainder(&exact, rate) {
        let mut angle = 0.0;
        for (k, r) in forward(&rest.taps, n).into_iter().enumerate() {
            angle += (r * C::from_polar(1.0, -angle)).arg();
            each(k, r, angle);
        }
    }
}

// SOURCE: own | the short filter's phase is removed on the same grid as the sections': docs/dsp/tone-notes.md "Whole bands"
fn render(bands: &[Band], limit: Option<f64>, rate: u32) -> Result<Ir> {
    let n = length(bands, rate)?;
    let mut h = product(bands, n);
    missing(bands.iter().filter(|b| b.keep), n, rate, |k, r, _| h[k] *= r);
    if bands.iter().all(|b| b.keep) {
        // Nothing sounds before time zero; all of the transform is there for the end.
        return Ok(Ir::from_circular(rate, &inverse(h, n), n, TRIM));
    }
    let mut undo = vec![0.0; n / 2 + 1];
    add_phase(&mut undo, bands.iter().filter(|b| !b.keep), n);
    missing(bands.iter().filter(|b| !b.keep), n, rate, |k, r, angle| {
        h[k] *= r;
        undo[k] += angle;
    });
    if let Some(t) = limit {
        undo = short_part(&undo, n, t * rate as f64);
    }
    h.iter_mut().zip(&undo).for_each(|(h, p)| *h *= C::from_polar(1.0, -p));
    Ok(Ir::from_circular(rate, &inverse(h, n), n / 2, TRIM))
}

/// Part of the main tap that may be lost before the limit: no frequency changes by more than 0.0009 dB.
// SOURCE: own | bound |H error| <= sum of the dropped |taps|: docs/dsp/tone-notes.md "FIR filters and the limit on pre-ringing"
const LOST: f64 = 1e-4;

/// Bands are made linear one after the other as long as all of them together fit. They are tried on one stored response.
// SOURCE: own | docs/dsp/tone-notes.md "FIR filters and the limit on pre-ringing"
fn strict(mut bands: Vec<Band>, limit: f64, rate: u32) -> Result<Ir> {
    let room = (limit * rate as f64) as usize;
    let free: Vec<usize> = (0..bands.len()).filter(|i| room > 0 && !bands[*i].keep).collect();
    bands.iter_mut().for_each(|b| b.keep = true);
    if !free.is_empty() {
        let n = length(&bands, rate)?;
        let mut h = product(&bands, n);
        missing(bands.iter(), n, rate, |k, r, _| h[k] *= r);
        let mut undo = vec![0.0; n / 2 + 1];
        // The order counts little: a band that does not fit alone does not fit with others.
        for i in free {
            let mut more = undo.clone();
            add_phase(&mut more, std::iter::once(&bands[i]), n);
            missing(std::iter::once(&bands[i]), n, rate, |k, _, angle| more[k] += angle);
            let turned = inverse(h.iter().zip(&more).map(|(h, p)| h * C::from_polar(1.0, -p)).collect(), n);
            let early: f64 = turned[n / 2..n - room.min(n / 2)].iter().map(|x| x.abs()).sum();
            if early <= LOST * turned.iter().fold(0.0, |a: f64, x| a.max(x.abs())) {
                (undo, bands[i].keep) = (more, false);
            }
        }
    }
    let mut h = render(&bands, None, rate)?;
    h.taps.drain(..h.lead.saturating_sub(room));
    h.lead = h.lead.min(room);
    Ok(h)
}
