// SPDX-License-Identifier: MIT
//! Parametric EQ: from "peak at 3 kHz, Q 2, -4 dB" to running sections.
//!
//! Every section starts from its analog curve. The usual bilinear transform bends that curve near half the sampling
//! rate (by several dB at 20 kHz when the rate is 44.1 kHz). Here the poles and zeros are mapped exactly, and what is
//! still missing, a smooth curve, is supplied by one more section fitted to it. The worst error left up to 20 kHz at
//! 44.1 kHz is some thousandths of a dB in nearly every case. [`Curve::Exact`] supplies the rest by a short FIR filter instead,
//! one for all sections together. Derivation and figures: docs/dsp/tone-notes.md "Sections that follow the analog curve".

use crate::biquad::Biquad;
use crate::fft::{bin, inverse};
use crate::ir::{Ir, smooth_step};
use crate::phase::minimum_phase;
use crate::{Result, err};
use num_complex::Complex64 as C;
use std::f64::consts::{FRAC_1_SQRT_2, LN_2, PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind { LowPass, LowPass1, HighPass, HighPass1, BandPass, AllPass, Notch, Peak, LowShelf, HighShelf }

/// How wide or how steep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Width {
    Q(f64),
    /// Bandwidth in octaves: between the half-gain points of a peak, between the -3 dB points of the others.
    Octaves(f64),
    /// Slope. Of a shelf: 1 is the steepest that has no overshoot. Of a low-pass or high-pass: 1 is a Butterworth filter, more
    /// has a peak at the corner.
    Slope(f64),
}

impl Width {
    /// The Q this comes to for a section with a gain (0 dB for those without).
    fn q(self, gain_db: f64) -> f64 {
        match self {
            Width::Q(q) => q,
            // SOURCE: public | R. Bristow-Johnson, "Cookbook formulae for audio EQ biquad filter coefficients", "analog filter
            // prototype" line for BW, https://webaudio.github.io/Audio-EQ-Cookbook/Audio-EQ-Cookbook.txt
            Width::Octaves(bw) => 0.5 / (0.5 * LN_2 * bw).sinh(),
            // SOURCE: public | R. Bristow-Johnson's cookbook (as above), relation between shelf slope S and Q
            // SOURCE: own | the same relation without a gain, Q^2 = S / 2, for lp and hp: docs/dsp/tone-notes.md "Slope instead of Q"
            Width::Slope(s) => {
                let a = 10f64.powf(gain_db / 40.0);
                1.0 / ((a + 1.0 / a) * (1.0 / s - 1.0) + 2.0).sqrt()
            }
        }
    }
}

/// How the analog curve becomes a digital filter.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Curve {
    /// Follows the analog curve up to near half the sampling rate.
    #[default]
    Analog,
    /// The same without a compromise: exact poles and zeros, and one short filter for all sections that supplies the rest.
    Exact,
    /// The plain bilinear transform, as REW and AutoEq compute it at the rate they were set to.
    Bilinear,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// `q` is what `width` comes to at this gain; [`Section::new`] works it out.
    Standard { kind: Kind, hz: f64, q: f64, gain_db: f64, width: Width },
    /// Any analog section: polynomials in s / (2 pi hz), highest power first.
    Analog { num: [f64; 3], den: [f64; 3], hz: f64 },
    /// Ready-made digital coefficients b0 b1 b2 / a0 a1 a2 (powers of 1/z), and the rate they were made for, if known.
    Raw { b: [f64; 3], a: [f64; 3], rate: Option<u32> },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    pub shape: Shape,
    /// Stays minimum phase when the others are converted to linear phase.
    pub keep_phase: bool,
}

// SOURCE: common | Butterworth: maximally flat second-order response
pub const BUTTERWORTH_Q: f64 = FRAC_1_SQRT_2;

impl Section {
    /// A standard section. `gain_db` counts for peaks and shelves only.
    pub fn new(kind: Kind, hz: f64, width: Width, gain_db: f64) -> Result<Section> {
        if !(hz.is_finite() && hz > 0.0) {
            return err(format!("the frequency must be above 0 Hz, not {hz}"));
        }
        if !(gain_db.abs() <= 120.0) {
            return err(format!("a gain of {gain_db} dB is out of range (+-120 dB)"));
        }
        let gain_db = if matches!(kind, Kind::Peak | Kind::LowShelf | Kind::HighShelf) { gain_db } else { 0.0 };
        let q = width.q(gain_db);
        if !(0.01..=1000.0).contains(&q) {
            return err(format!("{width:?} is out of range (it must give a Q between 0.01 and 1000)"));
        }
        Ok(Section { shape: Shape::Standard { kind, hz, q, gain_db, width }, keep_phase: false })
    }

    /// RIAA playback curve, 0 dB at 1 kHz; `subsonic` adds the 20 Hz pole of the withdrawn IEC amendment.
    // SOURCE: public | RIAA time constants 3180, 318, 75 us and IEC 7950 us: "RIAA equalization", Wikipedia, 2026 copy,
    // https://en.wikipedia.org/wiki/RIAA_equalization
    pub fn riaa(subsonic: bool) -> Vec<Section> {
        let (t1, t2, t3) = (3180e-6, 318e-6, 75e-6);
        let plain = |num, den, hz| Section { shape: Shape::Analog { num, den, hz }, keep_phase: false };
        let hz = 1.0 / (TAU * t2); // measure s in units of 1 / t2
        let mut curve = plain([0.0, 1.0, 1.0], [t1 * t3 / (t2 * t2), (t1 + t3) / t2, 1.0], hz);
        let unity = 1.0 / curve.analog(1000.0).norm();
        if let Shape::Analog { num, .. } = &mut curve.shape {
            num.iter_mut().for_each(|c| *c *= unity);
        }
        let mut all = vec![curve];
        if subsonic {
            all.push(plain([0.0, 1.0, 0.0], [0.0, 1.0, 1.0], 1.0 / (TAU * 7950e-6)));
        }
        all
    }

    /// Polynomials of the analog curve in s / (2 pi hz).
    fn prototype(&self) -> Option<([f64; 3], [f64; 3], f64)> {
        match self.shape {
            Shape::Raw { .. } => None,
            Shape::Analog { num, den, hz } => Some((num, den, hz)),
            // SOURCE: public | the prototypes H(s) of R. Bristow-Johnson's cookbook (reference above); band-pass with 0 dB peak
            Shape::Standard { kind, hz, q, gain_db, .. } => {
                let (a, k) = (10f64.powf(gain_db / 40.0), 1.0 / q);
                let ra = a.sqrt();
                let plain = [1.0, k, 1.0];
                let (num, den) = match kind {
                    Kind::LowPass => ([0.0, 0.0, 1.0], plain),
                    Kind::HighPass => ([1.0, 0.0, 0.0], plain),
                    Kind::LowPass1 => ([0.0, 0.0, 1.0], [0.0, 1.0, 1.0]),
                    Kind::HighPass1 => ([0.0, 1.0, 0.0], [0.0, 1.0, 1.0]),
                    Kind::BandPass => ([0.0, k, 0.0], plain),
                    Kind::Notch => ([1.0, 0.0, 1.0], plain),
                    Kind::AllPass => ([1.0, -k, 1.0], plain),
                    Kind::Peak => ([1.0, k * a, 1.0], [1.0, k / a, 1.0]),
                    Kind::LowShelf => ([a, a * ra * k, a * a], [a, ra * k, 1.0]),
                    Kind::HighShelf => ([a * a, a * ra * k, a], [1.0, ra * k, a]),
                };
                Some((num, den, hz))
            }
        }
    }

    /// The wanted complex gain at `f` Hz: the analog curve. (For raw coefficients of unknown rate there is none: 1.)
    pub fn analog(&self, f: f64) -> C {
        let Some((num, den, hz)) = self.prototype() else { return C::new(1.0, 0.0) };
        let s = C::new(0.0, f / hz);
        let at = |p: [f64; 3]| (s * p[0] + p[1]) * s + p[2];
        at(num) / at(den)
    }

    /// The digital section for a rate: the core and its corrector (identity where nothing is left to correct, and with
    /// [`Curve::Exact`], whose corrector is [`remainder`]). Does not allocate, so it may run during playback.
    pub fn design(&self, rate: f64, curve: Curve) -> Result<[Biquad; 2]> {
        if let Shape::Raw { b, a, rate: made_for } = self.shape {
            if made_for.is_some_and(|r| r as f64 != rate) {
                return err(format!("these biquad coefficients are for {} Hz and do not fit {rate} Hz", made_for.unwrap_or(0)));
            }
            let q = Biquad::from_z(b, a);
            return if !q.is_stable() || ![q.b0, q.b1, q.b2].iter().all(|c| c.is_finite()) {
                err("the biquad coefficients describe an unstable filter")
            } else if q.time_constant() > LONGEST {
                err("the biquad coefficients describe a filter that never comes to rest")
            } else {
                Ok([q, Biquad::IDENTITY])
            };
        }
        let (num, den, hz) = self.prototype().expect("only raw sections have no prototype");
        let w0 = TAU * hz / rate;
        if curve == Curve::Bilinear {
            if w0 >= PI {
                return err(format!("{hz} Hz is above half the sampling rate; the bilinear curve cannot do that"));
            }
            if let Shape::Standard { kind, gain_db, width: Width::Octaves(bw), .. } = self.shape {
                // The bilinear transform narrows a band near the top of the range; the cookbook widens it by as much beforehand.
                // SOURCE: public | R. Bristow-Johnson's cookbook (as above), "digital filter" line for BW: 1/Q = 2 sinh(ln(2)/2 BW w0/sin(w0))
                let q = Width::Octaves(bw * w0 / w0.sin()).q(0.0);
                return Section { shape: Shape::Standard { kind, hz, q, gain_db, width: Width::Q(q) }, ..*self }.design(rate, curve);
            }
            let t = (0.5 * w0).tan();
            // First-order sections have a pole and a zero in common at half the sampling rate; they are cancelled here.
            // SOURCE: own | docs/dsp/tone-notes.md "Bilinear coefficients"
            let delta = |p: [f64; 3]| {
                if num[0] == 0.0 && den[0] == 0.0 {
                    let (b, c) = (p[1], p[2] * t);
                    [b + c, b + 3.0 * c, 2.0 * c]
                } else {
                    bilinear(p, t)
                }
            };
            let ([b0, b1, b2], [a0, a1, a2]) = (delta(num), delta(den));
            let bq = Biquad { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 };
            if !bq.is_stable() {
                return err("bilinear pole too close to the band edge");
            }
            return Ok([bq, Biquad::IDENTITY]);
        }
        if let Shape::Standard { kind: Kind::AllPass, q, .. } = self.shape {
            return Ok([all_pass(w0, q), Biquad::IDENTITY]);
        }
        if curve == Curve::Exact {
            return Ok([exact_core(num, den, w0).0, Biquad::IDENTITY]);
        }
        Ok(matched(num, den, w0))
    }
}

/// Raw coefficients may ring for this many samples per factor e: 5.5 s at 768 kHz, 95 s at 44.1 kHz.
// SOURCE: own | the stability test alone passes poles within rounding of the unit circle; docs/dsp/tone-notes.md "Safety while running"
const LONGEST: f64 = (1u64 << 22) as f64;

/// Length of the filter [`remainder`] makes, and of the transform it comes from.
// SOURCE: own | the shortest with an error under 0.0002 dB: docs/dsp/tone-notes.md "Sections that follow the analog curve"
const REMAINDER_TAPS: usize = 192;
const REMAINDER_FFT: usize = 4096;
/// From this part of the band up the phase of an all-pass goes over to that of its digital section: 20.5 kHz at 44.1 kHz.
// SOURCE: own | docs/dsp/tone-notes.md "Sections that follow the analog curve"
const TOP: f64 = 0.93;

/// What [`Curve::Exact`] sections still lack against their analog curves, all together, as a short filter: minimum phase for
/// what is missing in level and, for all-passes, the missing phase itself. `None` where nothing is missing (below 1e-9 dB).
// SOURCE: common | minimum phase from a log magnitude by the cepstrum; a filter from its sampled spectrum
// SOURCE: own | one filter for all: docs/dsp/tone-notes.md "Sections that follow the analog curve"
pub fn remainder(sections: &[Section], rate: u32) -> Option<Ir> {
    let mut log = vec![0.0; REMAINDER_FFT / 2 + 1];
    let mut turn = vec![0.0; REMAINDER_FFT / 2 + 1];
    for s in sections {
        let Some((num, den, hz)) = s.prototype() else { continue };
        let w0 = TAU * hz / rate as f64;
        if let Shape::Standard { kind: Kind::AllPass, q, .. } = s.shape {
            let own = all_pass(w0, q);
            let mut last = 0.0;
            for (k, t) in turn.iter_mut().enumerate() {
                let w = bin(k, REMAINDER_FFT);
                let left = (s.analog(w / TAU * rate as f64) / own.response(w)).arg();
                last += left - last - TAU * ((left - last) / TAU).round();
                *t += last * (1.0 - smooth_step(w, TOP * PI, PI));
            }
        } else {
            let left = exact_core(num, den, w0).1;
            log.iter_mut().enumerate().for_each(|(k, l)| *l += left(bin(k, REMAINDER_FFT)));
        }
    }
    if log.iter().chain(&turn).all(|l| l.abs() < 1e-10) {
        return None;
    }
    let phase = minimum_phase(&log, REMAINDER_FFT);
    let mut taps = inverse(log.iter().zip(phase).zip(&turn).map(|((l, p), t)| C::from_polar(l.exp(), p + t)).collect(), REMAINDER_FFT);
    // SOURCE: own | phase errors under a thousandth of a degree are left: docs/dsp/tone-notes.md "Sections that follow the analog curve"
    if turn.iter().any(|t| t.abs() > 1.7e-5) {
        return Some(Ir::from_circular(rate, &taps, REMAINDER_FFT / 2, 1e-5));
    }
    taps.truncate(REMAINDER_TAPS);
    // SOURCE: common | half a cosine over the last quarter
    for (i, t) in taps.iter_mut().enumerate() {
        let x = (4.0 * i as f64 / REMAINDER_TAPS as f64 - 3.0).max(0.0);
        *t *= 0.5 + 0.5 * (PI * x).cos();
    }
    let sum: f64 = taps.iter().sum(); // the remainder is 1 at 0 Hz
    taps.iter_mut().for_each(|t| *t /= sum);
    Some(Ir { rate, taps, lead: 0 })
}

/// Every root s inside the band at z = e^s, right at 0 Hz, and the natural log of what is missing at `w` radians per sample.
// SOURCE: common | matched z-transform
// SOURCE: own | the remainder taken root by root, so that no two nearly equal curves are divided: docs/dsp/tone-notes.md
// "Sections that follow the analog curve"
fn exact_core(num: [f64; 3], den: [f64; 3], w0: f64) -> (Biquad, impl Fn(f64) -> f64) {
    let scaled = |p| {
        let mut all = roots(p);
        all.r.iter_mut().for_each(|r| *r *= w0);
        all
    };
    let (zeros, poles) = (scaled(num), scaled(den));
    let lead = |p: [f64; 3]| p.into_iter().find(|c| *c != 0.0).unwrap_or(0.0);
    // The image of a root above the band would lie inside it: such a root is left to the remainder.
    // SOURCE: own | docs/dsp/tone-notes.md "Bilinear coefficients"
    let mapped = |r: &C| r.im.abs() <= PI;
    let part = move |all: &Roots, w: f64| all.iter().map(|r| {
        if mapped(r) { mapping_error2(*r, *r, w) } else { C::new(-r.re, w - r.im).norm_sqr().recip() }
    }).product::<f64>();
    let at_dc = part(&poles, 0.0) / part(&zeros, 0.0);
    let gain = lead(num) / lead(den) * w0.powi(poles.n as i32 - zeros.n as i32) * at_dc.sqrt();
    let quadratic = |all: &Roots| {
        let mut e = [C::new(-1.0, 0.0); 2];
        all.iter().filter(|r| mapped(r)).enumerate().for_each(|(i, r)| e[i] = expm1(*r));
        (-(e[0] + e[1]).re, (e[0] * e[1]).re)
    };
    let ((n1, n2), (a1, a2)) = (quadratic(&zeros), quadratic(&poles));
    (Biquad { b0: gain, b1: gain * n1, b2: gain * n2, a1, a2 }, move |w| 0.5 * (part(&poles, w) / part(&zeros, w) / at_dc).ln())
}

/// Digital polynomial in d = z - 1 of an analog one, prewarped to be exact at the frequency whose tan(w/2) is `t`.
// SOURCE: common | bilinear transform s = (1/t)(1 - 1/z)/(1 + 1/z)
fn bilinear(p: [f64; 3], t: f64) -> [f64; 3] {
    let (a, b, c) = (p[0], p[1] * t, p[2] * t * t);
    // SOURCE: own | a d^2 + b d (2 + d) + c (2 + d)^2: docs/dsp/tone-notes.md "Bilinear coefficients"
    [a + b + c, 2.0 * b + 4.0 * c, 4.0 * c]
}

/// An all-pass has no magnitude to match, only phase: exact phase and exact group delay at its frequency.
// SOURCE: common | bilinear all-pass (cookbook), denominator mirrored in the numerator
// SOURCE: own | the factor sin(w)/w on Q: design/allpass_and_numerics.py part (a), docs/dsp/tone-notes.md "Sections that follow the analog curve"
fn all_pass(w0: f64, q: f64) -> Biquad {
    if w0 >= 0.98 * PI {
        return Biquad::IDENTITY; // it would turn the phase only above the band
    }
    let t = (0.5 * w0).tan();
    let k = t / (q * w0.sin() / w0);
    let n = 1.0 / (1.0 + k + t * t);
    let (a1, a2) = (2.0 * (k + 2.0 * t * t) * n, 4.0 * t * t * n);
    Biquad { b0: 1.0 + a2 - a1, b1: 2.0 * a2 - a1, b2: a2, a1, a2 }
}

/// Up to two roots of a polynomial.
#[derive(Clone, Copy)]
struct Roots {
    r: [C; 2],
    n: usize,
}
impl Roots {
    fn iter(&self) -> std::slice::Iter<'_, C> {
        self.r[..self.n].iter()
    }
}

// SOURCE: common | quadratic formula in the form that avoids cancellation
fn roots(p: [f64; 3]) -> Roots {
    let zero = C::new(0.0, 0.0);
    if p[0] == 0.0 {
        return if p[1] == 0.0 { Roots { r: [zero; 2], n: 0 } } else { Roots { r: [C::new(-p[2] / p[1], 0.0), zero], n: 1 } };
    }
    let (b, c) = (0.5 * p[1] / p[0], p[2] / p[0]);
    let disc = b * b - c;
    let r = if disc < 0.0 {
        let im = (-disc).sqrt();
        [C::new(-b, im), C::new(-b, -im)]
    } else {
        let far = -(b + disc.sqrt().copysign(b));
        [C::new(far, 0.0), C::new(if far == 0.0 { 0.0 } else { c / far }, 0.0)]
    };
    Roots { r, n: 2 }
}

/// e^x - 1 for complex x, precise near 0.
fn expm1(x: C) -> C {
    let (s, half) = (x.im.sin(), (0.5 * x.im).sin());
    C::new(x.re.exp_m1() * x.im.cos() - 2.0 * half * half, x.re.exp() * s)
}

/// Squared size of the factor of an analog root divided by that of its digital image, both in radians per sample.
fn mapping_error2(analog: C, image: C, w: f64) -> f64 {
    let (x, y) = (C::new(-analog.re, w - analog.im), C::new(-image.re, w - image.im));
    if x.norm_sqr() < 1e-300 {
        1.0
    } else {
        expm1(-y).norm_sqr() / x.norm_sqr()
    }
}

/// A root whose frequency lies above this part of the band is not mapped (its digital image would come out at a wrong
/// frequency); the corrector then covers its smooth remainder. For roots near the top of the band it is not clear in
/// advance what fits better, so all three limits are tried and the best fit is kept.
// SOURCE: own | design/section_variants.py, docs/dsp/tone-notes.md "Sections that follow the analog curve"
const CUTS: [f64; 3] = [0.9 * PI, PI, 1.15 * PI];
/// A real root that decays within a thirtieth of a sample is left out as well: e^-30 is nothing.
// SOURCE: own | docs/dsp/tone-notes.md "Sections that follow the analog curve"
const FASTEST: f64 = 30.0;

/// The fit covers 0 to this part of the sampling rate: 20 kHz at 44.1 kHz.
// SOURCE: own | design/matched_proto.py (three edges compared), docs/dsp/tone-notes.md "Sections that follow the analog curve"
const FIT_TO: f64 = 20_000.0 / 44_100.0;
// SOURCE: own | design/section_variants.py, docs/dsp/tone-notes.md "Sections that follow the analog curve" (also for the guard points, their weights and `GOOD`)
const POINTS: usize = 64;
/// A few points from there to half the sampling rate keep the fit sane where it is not needed. A light weight gives the
/// closest fit but fails now and then; a fit worse than `GOOD` (0.01 dB) is tried again with others.
const GUARD_POINTS: usize = 8;
const GUARD_WEIGHTS: [f64; 3] = [0.03, 0.15, 0.007];
const GOOD: f64 = 2.3e-3;
const ALL: usize = POINTS + GUARD_POINTS;

/// Core: every root s goes to z = e^s. Corrector: a section fitted to the ratio analog / core.
// SOURCE: common | matched z-transform (root mapping z = e^{sT})
// SOURCE: own | the split into exact roots and a fitted, smooth remainder: design/matched_proto.py, docs/dsp/tone-notes.md "Sections that follow the analog curve"
fn matched(num: [f64; 3], den: [f64; 3], w0: f64) -> [Biquad; 2] {
    let scaled = |p| {
        let mut all = roots(p);
        all.r.iter_mut().for_each(|r| *r *= w0);
        all
    };
    let (zeros, poles) = (scaled(num), scaled(den));
    let lead = |p: [f64; 3]| p.into_iter().find(|c| *c != 0.0).unwrap_or(0.0);
    // s is in units of w0, so k s^(m-n) becomes k w0^(n-m)
    let k = lead(num) / lead(den) * w0.powi(poles.n as i32 - zeros.n as i32);

    let mut best = ([Biquad::IDENTITY; 2], f64::INFINITY);
    let mut tried = usize::MAX;
    for cut in CUTS {
        let mapped = |r: &C| r.im.abs() < cut && -r.re < FASTEST;
        let count = zeros.iter().chain(poles.iter()).filter(|r| mapped(r)).count();
        if count == tried {
            continue;
        }
        tried = count;
        let image = |r: &C| C::new(r.re, r.im.clamp(-PI, PI));
        // |analog / core|^2 at w, apart from a constant
        let part = |r: &C, w: f64| if mapped(r) { mapping_error2(*r, image(r), w) } else { C::new(-r.re, w - r.im).norm_sqr().recip() };
        let ratio = |w: f64| poles.iter().map(|r| part(r, w)).product::<f64>() / zeros.iter().map(|r| part(r, w)).product::<f64>();
        let at_dc = ratio(0.0);

        // Core in d = z - 1: a root goes to e^s - 1; the missing ones go to z = 0, that is d = -1.
        let quadratic = |all: &Roots| {
            let mut e = [C::new(-1.0, 0.0); 2];
            all.iter().filter(|r| mapped(r)).enumerate().for_each(|(i, r)| e[i] = expm1(image(r)));
            (-(e[0] + e[1]).re, (e[0] * e[1]).re)
        };
        let ((n1, n2), (a1, a2)) = (quadratic(&zeros), quadratic(&poles));
        let gain = k * at_dc.sqrt();
        let core = Biquad { b0: gain, b1: gain * n1, b2: gain * n2, a1, a2 };

        let mut x = [0.0; ALL];
        let mut want = [0.0; ALL];
        for i in 0..ALL {
            let w = if i < POINTS {
                // SOURCE: common | Chebyshev spacing: denser towards the upper edge, where a fit is hardest
                TAU * FIT_TO * (0.5 * PI * (i + 1) as f64 / POINTS as f64).sin()
            } else {
                TAU * (FIT_TO + (0.5 - FIT_TO) * (i + 1 - POINTS) as f64 / GUARD_POINTS as f64)
            };
            x[i] = (0.5 * w).sin().powi(2);
            want[i] = ratio(w) / at_dc;
        }
        for guard in GUARD_WEIGHTS {
            if best.1 > GOOD {
                let (section, worst) = corrector(&x, &want, guard);
                if worst < best.1 {
                    best = ([core, section], worst);
                }
            }
        }
    }
    best.0
}

/// The section whose |C|^2 = (1 + p0 x + p1 x^2) / (1 + p2 x + p3 x^2), x = sin^2(w/2), comes closest to `want`.
// SOURCE: public | the form of |H|^2 as a ratio in sin^2(w/2): M. Vicanek, "Matched Second Order Digital Filters", 2016, eqs. 25-29,
// https://www.vicanek.de/articles/BiquadFits.pdf
// SOURCE: common | Sanathanan-Koerner iteration: least squares of B - want A, reweighted by the last 1/A
// SOURCE: own | keeping the best of 4 rounds that gives a realisable filter: design/section_variants.py, docs/dsp/tone-notes.md "Sections that follow the analog curve"
/// Also returns the largest relative error of the fit.
fn corrector(x: &[f64; ALL], want: &[f64; ALL], guard: f64) -> (Biquad, f64) {
    // SOURCE: own | below 1e-5 dB there is nothing worth a section, docs/dsp/tone-notes.md "Sections that follow the analog curve"
    if want[..POINTS].iter().all(|r| (r - 1.0).abs() < 2.3e-6) {
        return (Biquad::IDENTITY, 0.0);
    }
    let mut best = (Biquad::IDENTITY, f64::MAX);
    let mut p = [0.0; 4];
    for _ in 0..4 {
        let mut rows = [[0.0; 5]; ALL];
        for (i, row) in rows.iter_mut().enumerate() {
            let (x, r) = (x[i], want[i]);
            let old = (1.0 + x * (p[2] + x * p[3])).max(1e-3); // the reweighting may pass through useless values
            let weight = if i < POINTS { 1.0 } else { guard } / (r.max(1e-12) * old);
            // unknowns: p0 - p2, p1 - p3, p2, p3, so that a ratio near 1 stays well conditioned
            *row = [x, x * x, (1.0 - r) * x, (1.0 - r) * x * x, r - 1.0].map(|v| v * weight);
        }
        let q = least_squares(&mut rows);
        p = [q[0] + q[2], q[1] + q[3], q[2], q[3]];
        if let (Some(b), Some(a)) = (factor(p[0], p[1]), factor(p[2], p[3])) {
            let fit = |x: f64| (1.0 + x * (p[0] + x * p[1])) / (1.0 + x * (p[2] + x * p[3]));
            let worst = (0..POINTS).map(|i| (fit(x[i]) / want[i]).ln().abs()).fold(0.0, f64::max);
            if worst < best.1 {
                best = (Biquad::from_z(b, a), worst);
            }
        }
    }
    best
}

/// Least-squares solution of rows [a | b] with four unknowns; a column of zeros gives 0.
// SOURCE: common | modified Gram-Schmidt orthogonalisation, columns scaled
fn least_squares(rows: &mut [[f64; 5]; ALL]) -> [f64; 4] {
    let mut r = [[0.0; 5]; 4];
    let mut scale = [0.0; 4];
    for j in 0..4 {
        scale[j] = rows.iter().map(|v| v[j] * v[j]).sum::<f64>().sqrt();
        if scale[j] > 0.0 {
            rows.iter_mut().for_each(|v| v[j] /= scale[j]);
        }
    }
    for j in 0..4 {
        let norm = rows.iter().map(|v| v[j] * v[j]).sum::<f64>().sqrt();
        r[j][j] = norm;
        if norm < 1e-13 {
            r[j][j] = 0.0;
            continue;
        }
        rows.iter_mut().for_each(|v| v[j] /= norm);
        for k in j + 1..5 {
            let dot: f64 = rows.iter().map(|v| v[j] * v[k]).sum();
            r[j][k] = dot;
            rows.iter_mut().for_each(|v| v[k] -= dot * v[j]);
        }
    }
    let mut q = [0.0; 4];
    for j in (0..4).rev() {
        if r[j][j] > 0.0 {
            q[j] = (r[j][4] - (j + 1..4).map(|k| r[j][k] * q[k]).sum::<f64>()) / r[j][j];
        }
    }
    for j in 0..4 {
        q[j] = if scale[j] > 0.0 { q[j] / scale[j] } else { 0.0 };
    }
    q
}

/// c0 + c1/z + c2/z^2 with roots inside the unit circle and |.|^2 = 1 + p x + q x^2, x = sin^2(w/2).
// SOURCE: public | M. Vicanek 2016 (above), eq. 29, with B0 = 1, B1 = 1 + p + q, B2 = -q/4
fn factor(p: f64, q: f64) -> Option<[f64; 3]> {
    let lowest = if q > 0.0 && -p > 0.0 && -p < 2.0 * q { 1.0 - 0.25 * p * p / q } else { 1.0f64.min(1.0 + p + q) };
    if !(lowest > 1e-9) {
        return None;
    }
    let top = (1.0 + p + q).sqrt();
    let w = 0.5 * (1.0 + top);
    let c0 = 0.5 * (w + (w * w - 0.25 * q).sqrt());
    Some([c0, 0.5 * (1.0 - top), 0.0625 * q / c0]).filter(|c| c.iter().all(|v| v.is_finite()))
}

/// Peak of the product of the wanted curves, in dB: what a set of sections needs as headroom.
// SOURCE: own | 1/240 octave apart from 0.5 Hz to 50 kHz, and around the centre of each band as finely as it is narrow; then a ternary
// search round the highest point: docs/dsp/tone-notes.md "Loudness"
pub fn peak_gain_db(sections: &[Section]) -> f64 {
    let level = |f: f64| sections.iter().map(|s| crate::to_db(s.analog(f).norm())).sum::<f64>();
    let grid = (0..=4000).map(|i| 0.5 * 100_000f64.powf(i as f64 / 4000.0));
    // Two narrow bands side by side are highest between their centres: so not the centre alone, but four bandwidths either way.
    let around = sections.iter().filter_map(|s| if let Shape::Standard { hz, q, .. } = s.shape { Some((hz, q)) } else { None });
    let around = around.flat_map(|(hz, q)| (-64..=64).map(move |i| hz * (i as f64 / (16.0 * q.max(1.0))).exp()));
    let mut hz: Vec<f64> = grid.chain(around).collect();
    hz.sort_by(f64::total_cmp);
    let (top, mut most) = hz.iter().map(|f| level(*f)).enumerate().fold((0, f64::MIN), |best, x| if x.1 > best.1 { x } else { best });
    let (mut a, mut b) = (hz[top.saturating_sub(1)], hz[(top + 1).min(hz.len() - 1)]);
    for _ in 0..24 {
        let (c, d) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
        let (at_c, at_d) = (level(c), level(d));
        most = most.max(at_c).max(at_d);
        if at_c < at_d { a = c } else { b = d }
    }
    most
}
