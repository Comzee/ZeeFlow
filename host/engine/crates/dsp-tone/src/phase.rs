// SPDX-License-Identifier: MIT
//! From sections to FIR filters, with any phase between minimum and linear.
//!
//! A linear-phase version of a filter sounds before the event as long as it rings after it. How long that is depends
//! on each feature of the curve: a narrow bass filter takes a tenth of a second, a broad treble one less than a
//! millisecond. So the limit is applied where the time constants are visible: the phase is taken to the "quefrency"
//! domain, where a feature that rings for t seconds sits near t, and only what lies below the limit is turned into
//! linear phase. The magnitude never changes; long features stay minimum phase, short ones become linear.

use crate::biquad::Biquad;
use crate::fft::{bin, forward, inverse};
use crate::ir::Ir;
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

/// One FIR for a chain of sections. Sections marked `true` stay as they are; so do sections that are not minimum
/// phase, such as all-passes, whose phase is their purpose.
pub fn to_fir(sections: &[(Biquad, bool)], phase: FirPhase, rate: u32) -> Result<Ir> {
    if let FirPhase::Strict { limit } = phase {
        return strict(sections, limit.max(0.0), rate);
    }
    // The pole that rings longest has fallen to 1e-10 (23 time constants) by then; the same again before time zero, and
    // twice that where memory allows, for the slowly falling ends of a linear-phase notch.
    // SOURCE: own | docs/dsp/tone-notes.md "FIR filters and the limit on pre-ringing"
    let longest = sections.iter().map(|(s, _)| s.time_constant()).fold(0.0, f64::max) * 23.0;
    if !(2.0 * longest <= LARGEST as f64) {
        return err(format!("a section rings for {:.1} s, too long for a FIR filter at {rate} Hz; keep the equaliser as it is", longest / rate as f64));
    }
    let n = ((4.0 * longest) as usize).max(4096).next_power_of_two().min(LARGEST);
    let linear = |s: &Biquad, keep: bool| phase != FirPhase::Minimum && !keep && s.is_minimum_phase();
    let mut h = Vec::with_capacity(n / 2 + 1);
    let mut undo = Vec::with_capacity(n / 2 + 1);
    for k in 0..=n / 2 {
        let w = bin(k, n);
        h.push(sections.iter().map(|(s, _)| s.response(w)).product::<C>());
        undo.push(sections.iter().filter(|(s, keep)| linear(s, *keep)).map(|(s, _)| s.minimum_phase_angle(w)).sum::<f64>());
    }
    if let FirPhase::Linear { limit: Some(t) } = phase {
        undo = short_part(&undo, n, t.max(0.0) * rate as f64);
    }
    for (h, p) in h.iter_mut().zip(&undo) {
        *h *= C::from_polar(1.0, -p);
    }
    Ok(Ir::from_circular(rate, &inverse(h, n), n / 2, TRIM))
}

/// Part of the main tap that may be lost before the limit: no frequency changes by more than 0.0009 dB.
// SOURCE: own | bound |H error| <= sum of the dropped |taps|: docs/dsp/tone-notes.md "FIR filters and the limit on pre-ringing"
const LOST: f64 = 1e-4;

// SOURCE: own | sections are made linear one after the other as long as all of them together fit; same place
fn strict(sections: &[(Biquad, bool)], limit: f64, rate: u32) -> Result<Ir> {
    let room = (limit * rate as f64) as usize;
    let mut chosen: Vec<(Biquad, bool)> = sections.iter().map(|(s, _)| (*s, true)).collect();
    let make = |chosen: &[(Biquad, bool)]| to_fir(chosen, FirPhase::Linear { limit: None }, rate);
    let early = |h: &Ir| h.taps[..h.lead.saturating_sub(room)].iter().map(|x| x.abs()).sum::<f64>();
    for i in 0..sections.len() {
        // The order counts little: a section that does not fit alone does not fit with others.
        if room > 0 && !sections[i].1 && sections[i].0.is_minimum_phase() {
            chosen[i].1 = false;
            let h = make(&chosen)?;
            if early(&h) > LOST * h.taps.iter().fold(0.0, |a: f64, x| a.max(x.abs())) {
                chosen[i].1 = true;
            }
        }
    }
    let mut h = make(&chosen)?;
    h.taps.drain(..h.lead.saturating_sub(room));
    h.lead = h.lead.min(room);
    Ok(h)
}
