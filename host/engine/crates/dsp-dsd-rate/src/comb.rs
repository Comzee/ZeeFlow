// SPDX-License-Identifier: MIT
//! The filter design: a comb whose zeros are spread over the images, and the short filter that flattens it.
//!
//! A step that raises the rate from `Fi` by `up/down` creates images of the music around every multiple of `Fi` and
//! nowhere else. The music is far narrower than `Fi`, so the filter only needs to be deep in narrow bands
//! `k*Fi - c ..= k*Fi + c`. A cascade of `order` running sums of `up` samples (a CIC, a B-spline) has all its zeros exactly
//! on the multiples of `Fi`; modulating the sums moves the zeros apart, so that they cover the whole band.
//! With the zeros at the Chebyshev points the worst image is about
//! `order * 20 log10((1 - band) / band) + 6.02 (order - 1)` dB down, for music that ends at `band` input rates
//! ([`rejection_db`] is exact).
//!
//! The kernel is positive and bell-shaped: it cannot ring. Every image band holds one zero exactly on `k*Fi`, so
//! a constant stays a constant.

use dsp_api::{Fir, FirDesign, Phase};
use crate::trig::{cos, sin};
use dsp_convolver::route::ratio;
use std::f64::consts::{LN_10, PI, TAU};

/// Images are at least this far down, in dB.
// SOURCE: public | J. Laako, 2021-08-30, https://community.roonlabs.com/t/170320/29 ("<0.000000005 dB ripple and >300 dB stop-band attenuation")
pub const REJECTION_DB: f64 = 300.0;

/// The passband is flat within this, in dB, up to the content edge.
// SOURCE: own | docs/dsp/dsd-oversampling.md "How deep, how flat": fifty times below the public 5e-9 dB, for one more term than that figure needs
pub const RIPPLE_DB: f64 = 1e-10;

/// The widest content a step accepts, as a share of its input rate: a source that was brought to 4x or more.
// SOURCE: own | docs/dsp/dsd-oversampling.md "The rate in between", design/order_and_band.py table C: at 1/4 the droop is 20 dB, at 1/8 only 3.4 dB
pub const WIDEST_BAND: f64 = 0.125;

/// The most phases a rational step may have. 44.1k to 48k family needs 640, the other way 147.
// SOURCE: own | docs/dsp/dsd-oversampling.md "The other family"
pub const MOST_PHASES: u32 = 640;

/// How far down the worst image is, in dB, once the passband has been flattened: the gain at `1 - band` input rates against
/// that at `band`. For music up to `band` input rates.
// SOURCE: own | docs/dsp/dsd-oversampling-notes.md "Where the zeros go", checked against the exact response by design/check_tables.py
pub fn rejection_db(order: usize, band: f64, up: u32) -> f64 {
    let edges = |w: f64| sin(PI * (1.0 - band - w) / up as f64) / sin(PI * (band - w) / up as f64);
    (1..=order).map(|j| 20.0 * edges(zero_offset(j, order, band)).log10()).sum()
}

/// The smallest odd order that reaches [`REJECTION_DB`]. Odd, so that one zero sits exactly on every multiple of the
/// input rate.
// SOURCE: own | docs/dsp/dsd-oversampling-notes.md "Where the zeros go"
pub fn order_for(band: f64, up: u32) -> usize {
    (3..).step_by(2).find(|&n| rejection_db(n, band, up) >= REJECTION_DB).unwrap()
}

/// Distance of the `j`-th zero (1-based) from the multiples of the input rate, in input rates. Zero for the middle one.
// SOURCE: common | Chebyshev nodes: the monic polynomial of least maximum on an interval has its zeros there
fn zero_offset(j: usize, order: usize, band: f64) -> f64 {
    if 2 * j == order + 1 { 0.0 } else { band * cos((2 * j - 1) as f64 * PI / (2 * order) as f64) }
}

/// The comb for `source_hz * up / down`, as a polyphase-ready FIR at `source_hz * up`. Exactly linear phase.
// SOURCE: public | M. Laddomada, "On the Polyphase Decomposition for Design of Generalized Comb Decimation Filters", 2007, eqs. (2)-(5), https://arxiv.org/abs/0707.2436 (combs with rotated zeros, there for decimation); E. B. Hogenauer, "An Economical Class of Digital Filters for Decimation and Interpolation", IEEE Trans. ASSP-29(2), 1981, eqs. (3)-(5) (the plain comb)
fn comb(up: u32, down: u32, order: usize, band: f64) -> Fir {
    let up_len = up as usize;
    let mut taps = vec![1.0; up_len];
    for j in 1..=order / 2 {
        // SOURCE: own | docs/dsp/dsd-oversampling-notes.md "The taps": two running sums, turned by +theta and -theta, have the real impulse response sin(m theta) / sin(theta), with m = 1, 2, .., up, .., 2, 1
        let theta = TAU * zero_offset(j, order, band) / up as f64;
        let pair: Vec<f64> = (0..2 * up_len - 1).map(|n| sin((n.min(2 * up_len - 2 - n) + 1) as f64 * theta) / sin(theta)).collect();
        taps = convolve(&taps, &pair);
        // Keep the numbers near one; the last scaling below decides the gain.
        scale_to(&mut taps, up as f64);
    }
    Fir { name: "spread-comb", up, down, centre: (taps.len() - 1) as f64 / 2.0, taps, phase: Phase::Linear }
}

/// Full convolution, each sum compensated: long naive sums would drift by ten times the rounding of the result.
// SOURCE: common | Kahan-Neumaier compensated summation (TwoSum)
fn convolve(a: &[f64], b: &[f64]) -> Vec<f64> {
    let half = |n: usize| {
        let from = (n + 1).saturating_sub(b.len());
        let to = (n + 1).min(a.len());
        sum((from..to).map(|i| a[i] * b[n - i]))
    };
    let len = a.len() + b.len() - 1;
    // Compute one half and mirror it, so that the symmetry (and the linear phase) is exact.
    let mut out: Vec<f64> = (0..len.div_ceil(2)).map(half).collect();
    out.extend_from_within(..len / 2);
    out[len.div_ceil(2)..].reverse();
    out
}

fn sum(terms: impl Iterator<Item = f64>) -> f64 {
    let (mut s, mut lost) = (0.0, 0.0);
    for x in terms {
        let t = s + x;
        let y = t - s;
        lost += (s - (t - y)) + (x - y);
        s = t;
    }
    s + lost
}

fn scale_to(taps: &mut [f64], total: f64) {
    let g = total / sum(taps.iter().copied());
    taps.iter_mut().for_each(|t| *t *= g);
}

/// One step of the way up. The design needs to know how wide the music is.
pub struct SpreadComb {
    /// Highest frequency of the music in Hz: half the rate of the source file.
    pub content_hz: f64,
}

impl FirDesign for SpreadComb {
    fn name(&self) -> &'static str {
        "spread-comb"
    }

    /// `None` when the content is wider than an eighth of the input rate, or the ratio is no use (1) or needs too many phases.
    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        let band = self.content_hz / source_hz as f64;
        if source_hz == 0 || output_hz == 0 || !(band > 0.0 && band <= WIDEST_BAND) {
            return None;
        }
        let (up, down) = ratio(source_hz, output_hz);
        (2..=MOST_PHASES).contains(&up).then(|| comb(up, down, order_for(band, up), band))
    }
}

/// Zero-phase gain of a comb built by [`SpreadComb`], 1 at DC, for `f` input rates inside the music band (`|f| <= band`).
// SOURCE: common | Dirichlet kernel, the response of a running sum
pub fn comb_gain(f: f64, up: u32, order: usize, band: f64) -> f64 {
    let running_sum = |v: f64| if v == 0.0 { 1.0 } else { sin(PI * v) / (up as f64 * sin(PI * v / up as f64)) };
    (1..=order / 2).fold(running_sum(f), |g, j| {
        let w = zero_offset(j, order, band);
        g * running_sum(f - w) * running_sum(f + w) / (running_sum(w) * running_sum(w))
    })
}

/// Coefficients `c` of the flattening filter `y = x + c[0] d2 x + c[1] d4 x + ..`, where `d2 x[n] = x[n-1] - 2 x[n] + x[n+1]` and
/// `d4`, `d6`, .. repeat it. `gain(f)` is the droop to undo, for `f` input rates up to `band`. As few terms as [`RIPPLE_DB`] allows.
///
/// In this form the gain at DC is exactly one, and rounding errors are made on differences, which are small.
// SOURCE: public | A. Franck, "Efficient Algorithms for Arbitrary Sample Rate Conversion with Application to Wave Field Synthesis", thesis, Ilmenau 2011/2012, section 5.5.1 (let a filter at the low rate undo the droop of a B-spline)
// SOURCE: own | docs/dsp/dsd-oversampling-notes.md "Making it flat" (interpolation in u = 2 cos w - 2 at Chebyshev points, central differences)
pub fn flatten(gain: impl Fn(f64) -> f64, band: f64) -> Vec<f64> {
    let u = |f: f64| -4.0 * sin(PI * f) * sin(PI * f);
    let fit = |terms: usize| {
        let points = (0..terms).map(|i| band * cos((2 * i + 1) as f64 * PI / (4 * terms) as f64));
        interpolate(&points.map(|f| (u(f), (1.0 / gain(f) - 1.0) / u(f))).collect::<Vec<_>>())
    };
    let deviation = |c: &[f64]| {
        let error = |f: f64| (gain(f) * (1.0 + u(f) * c.iter().rev().fold(0.0, |r, &k| r * u(f) + k)) - 1.0).abs();
        (1..=200).map(|i| error(band * i as f64 / 200.0)).fold(0.0, f64::max)
    };
    let tolerance = RIPPLE_DB * LN_10 / 20.0;
    (1..=12).map(fit).find(|c| deviation(c) <= tolerance).expect("a droop of a few dB needs fewer than twelve terms")
}

/// The flattening filter as taps at the input rate.
pub fn flatten_fir(coefficients: &[f64]) -> Fir {
    let half = coefficients.len();
    let mut taps = vec![0.0; 2 * half + 1];
    taps[half] = 1.0;
    let mut difference = vec![1.0];
    for (k, c) in coefficients.iter().enumerate() {
        let mut next = vec![0.0; difference.len() + 2];
        for (i, d) in difference.iter().enumerate() {
            next[i] += d;
            next[i + 1] -= 2.0 * d;
            next[i + 2] += d;
        }
        difference = next;
        difference.iter().enumerate().for_each(|(i, d)| taps[half - k - 1 + i] += c * d);
    }
    Fir { name: "flatten", up: 1, down: 1, centre: half as f64, taps, phase: Phase::Linear }
}

/// Power-series coefficients of the polynomial through `points`.
// SOURCE: common | Newton's divided differences, expanded
fn interpolate(points: &[(f64, f64)]) -> Vec<f64> {
    let n = points.len();
    let mut d: Vec<f64> = points.iter().map(|p| p.1).collect();
    for k in 1..n {
        for i in (k..n).rev() {
            d[i] = (d[i] - d[i - 1]) / (points[i].0 - points[i - k].0);
        }
    }
    let mut c = vec![0.0; n];
    for i in (0..n).rev() {
        for k in (1..n).rev() {
            c[k] = c[k - 1] - points[i].0 * c[k];
        }
        c[0] = d[i] - points[i].0 * c[0];
    }
    c
}
