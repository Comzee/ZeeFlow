// SPDX-License-Identifier: MIT
//! A sinc under a taper, sampled for one ratio, and its versions in other phases.

use dsp_api::{Fir, Phase};
use dsp_fir_tools::exact::{exp_neg, ln, sum};
use dsp_fir_tools::wide::{Double, Fft, Real, bessel_i0_of_square, sin_pi, sinc};
use std::f64::consts::{LN_10, PI};

/// What the sinc is multiplied by, end to end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Taper {
    /// The Kaiser window of this beta: a stopband that keeps falling, 6 dB per octave.
    Kaiser(f64),
    /// The Dolph-Chebyshev window this many dB deep: the steepest fall there is for its length and depth.
    Even(f64),
    /// Four cosines: a stopband from -112 dB that falls by 18 dB per octave.
    Cosines,
    /// The main lobe of a sinc, zero at both ends, known as the Lanczos window: a steep fall, and a stopband that begins at -39 dB.
    Lobe,
}

// SOURCE: public | A. H. Nuttall, Some windows with very good sidelobe behavior, IEEE Trans. Acoustics, Speech, and Signal
// Processing 29(1), 1981, pp. 84-91: the four-term window with a continuous first derivative, lobes at -93.3 dB
const COSINES: [f64; 4] = [0.355768, 0.487396, 0.144232, 0.012604];

impl Taper {
    /// Its value at each of `taps` taps, 1 in the middle of a long one.
    pub fn values<T: Real>(self, taps: u64) -> impl Fn(u64) -> T {
        let last = taps - 1;
        // x (1 - x) for x = n / last, without cancellation
        let inside = move |n: u64| T::from(n as f64) * T::from((last - n) as f64) / (T::from(last as f64) * T::from(last as f64));
        // SOURCE: common | acosh(r) = ln(r + sqrt(r^2 - 1)), here with r = 10^(dB / 20) taken out of the logarithm
        let share = if let Taper::Even(db) = self { acosh_of_ratio(db) / last as f64 } else { 0.0 };
        let c = tanh(share) * tanh(share);
        let top = match self {
            Taper::Kaiser(beta) => bessel_i0_of_square(T::from(beta) * beta.into()),
            Taper::Even(_) => even::<T>(last / 2, last, c),
            Taper::Cosines | Taper::Lobe => T::from(1.0),
        };
        // from -1 at one end to 1 at the other
        let across = move |n: u64| T::from(2.0) * T::from(n as f64) / T::from(last as f64) - 1.0.into();
        move |n: u64| match self {
            // SOURCE: common | Kaiser window, I0(beta sqrt(1 - u^2)) / I0(beta) with u = 2x - 1
            Taper::Kaiser(beta) => bessel_i0_of_square(T::from(beta) * beta.into() * 4.0.into() * inside(n)) / top,
            Taper::Even(_) => even::<T>(n, last, c) / top,
            Taper::Cosines => {
                let turns = across(n);
                (0..4).fold(T::from(0.0), |s, k| s + T::from(COSINES[k]) * sin_pi(T::from(0.5) - turns * (k as f64).into()))
            }
            // SOURCE: common | Lanczos window, sinc(u)
            Taper::Lobe => sinc(across(n)),
        }
    }
}

/// Tap n of last + 1 of the Dolph-Chebyshev window whose end taps are 1, as a sum in which every term is positive:
/// last c sum_m C(n-1, m) C(last-n-1, m) c^m / (m+1), where c = tanh^2(acosh(10^(dB/20)) / last).
// SOURCE: public | C. L. Dolph, A current distribution for broadside arrays which optimizes the relationship between beam width
// and side-lobe level, Proc. IRE 34(6), 1946, pp. 335-348: the window itself
// SOURCE: own | the sum: design/reference_taps.py holds it against the definition, the inverse transform of a Chebyshev polynomial, in 60 digits
fn even<T: Real>(n: u64, last: u64, c: f64) -> T {
    if n == 0 || n == last {
        return 1.0.into();
    }
    let (left, right) = (n - 1, last - n - 1);
    let (mut term, mut total) = (T::from(1.0), T::from(1.0));
    for m in 0..left.min(right) {
        let next = (m + 1) as f64;
        term = term * ((left - m) as f64).into() * ((right - m) as f64).into() * c.into() / (next * next).into();
        let part = term / (next + 1.0).into();
        total = total + part;
        if part.value() < 1e-33 * total.value() {
            break;
        }
    }
    total * (last as f64).into() * c.into()
}

fn acosh_of_ratio(db: f64) -> f64 {
    let nepers = db / 20.0 * LN_10;
    let e = exp_neg(nepers);
    nepers + ln(1.0 + (1.0 - e * e).sqrt())
}

/// tanh x for 0 <= x <= 1, without the cancellation of 1 - e^(-2x).
// SOURCE: common | sinh and cosh as Taylor series; what is left out is below 1e-17
fn tanh(x: f64) -> f64 {
    let y = x * x;
    let nested = |first: usize| (0..9).rev().fold(1.0, |t, k| 1.0 + y / ((2 * k + first) * (2 * k + first + 1)) as f64 * t);
    x * nested(2) / nested(1)
}

/// `cut` sinc(`cut` t) times `window`, `taps` of them at `steps` per sample, t = 0 at tap `taps` / 2. The window is given by
/// its taps. An even number of them has its middle between two: the window then lies half a tap early.
// SOURCE: common | window method for a low-pass FIR
pub fn sampled<T: Real>(window: impl Fn(u64) -> T, cut: f64, taps: u64, steps: u32) -> Vec<T> {
    let middle = taps / 2;
    let tap = |n: u64| {
        let t = T::from(n as f64 - middle as f64) / (steps as f64).into();
        T::from(cut) * sinc(T::from(cut) * t) * window(n)
    };
    (0..taps).map(tap).collect()
}

/// The linear-phase filter: the mean of these taps and their mirror image, which is exactly symmetric about the middle tap
/// and has the same magnitude.
// SOURCE: own | docs/dsp/classic-sinc-notes.md "The taper between two taps"
pub fn linear(name: &'static str, up: u32, down: u32, sampled: &[f64]) -> Fir {
    let middle = sampled.len() / 2;
    let at = |n: usize| sampled.get(n).copied().unwrap_or(0.0);
    let half: Vec<f64> = (0..=middle).map(|k| 0.5 * (at(middle + k) + at(middle - k))).collect();
    let mut taps: Vec<f64> = half.iter().skip(1).rev().chain(&half).copied().collect();
    let gain = up as f64 / sum(taps.iter().copied());
    taps.iter_mut().for_each(|t| *t *= gain);
    Fir { name, up, down, taps, centre: middle as f64, phase: Phase::Linear }
}

/// Transform length per tap, and the most of it. Every doubling takes 28 dB off the error of the magnitude.
// SOURCE: own | docs/dsp/classic-sinc-notes.md "Other phases"; tests/taps.rs "a_longer_transform_changes_nothing"
const TRANSFORM_PER_TAP: usize = 128;
const TRANSFORM_MAX: usize = 1 << 20;
/// The conversion takes at most this many taps: a table of 16 per sample, the most a steep stage has, for the longest filters.
const CONVERTED_MAX: usize = 1 << 15;

/// The magnitude is kept from falling below this share of the passband's: -300 dB, squared.
// SOURCE: own | docs/dsp/classic-sinc-notes.md "Other phases": the delay grows with the depth of the stopband, and the published
// minimum-phase filters have the delay of one that ends near here
const FLOOR: f64 = 1e-30;

/// |H|^2 of a real response at k / n turns per tap for k = 0..=n/2, by transforms that just hold it: one for each shift of
/// their coarse grid. The other half of the shifts would give the same numbers again.
// SOURCE: common | decimation in frequency of a zero-padded input (Cooley and Tukey)
fn powers(taps: &[Double], n: usize) -> Vec<Double> {
    let zero = Double::from(0.0);
    let small = taps.len().next_power_of_two();
    let (shifts, fft) = (n / small, Fft::new(small));
    // from one shift to the next every tap turns by e^(-2 pi i t / n)
    let turn = |t: usize| (sin_pi(Double::from(0.5 - 2.0 * t as f64 / n as f64)), sin_pi(Double::from(-2.0 * t as f64 / n as f64)));
    let turns: Vec<_> = (0..taps.len()).map(turn).collect();
    let mut turned: Vec<_> = taps.iter().map(|&t| (t, zero)).collect();
    let (mut power, mut x) = (vec![zero; n / 2 + 1], vec![(zero, zero); small]);
    for shift in 0..=shifts / 2 {
        x.fill((zero, zero));
        x[..taps.len()].copy_from_slice(&turned);
        fft.run(&mut x);
        for (k, v) in x.iter().enumerate() {
            let place = k * shifts + shift;
            power[place.min(n - place)] = v.0 * v.0 + v.1 * v.1;
        }
        for (a, w) in turned.iter_mut().zip(&turns) {
            *a = (a.0 * w.0 - a.1 * w.1, a.0 * w.1 + a.1 * w.0);
        }
    }
    power
}

/// The filter with the magnitude of `sampled` that keeps `linear_share` of the linear delay: 0 is minimum phase. The
/// phase is that of the taps as they run, so the whole stopband up to half the output rate shapes it.
/// None if the table is too long for the transform: far more than 16 taps per sample.
// SOURCE: public | N. Damera-Venkata, B. L. Evans, S. R. McCaslin, Design of optimal minimum phase digital FIR filters using
// discrete Hilbert transforms, IEEE Trans. Signal Processing 48(5), 2000, https://users.ece.utexas.edu/~bevans/papers/2000/minPhase/minPhase.pdf
pub fn converted(name: &'static str, up: u32, down: u32, sampled: &[Double], linear_share: f64) -> Option<Fir> {
    let n = (sampled.len() * TRANSFORM_PER_TAP).next_power_of_two().min(TRANSFORM_MAX);
    converted_by(n, name, up, down, sampled, linear_share)
}

#[doc(hidden)] // open for the test of the transform's length `n`
pub fn converted_by(n: usize, name: &'static str, up: u32, down: u32, sampled: &[Double], linear_share: f64) -> Option<Fir> {
    let count = sampled.len();
    if !(2..=CONVERTED_MAX).contains(&count) {
        return None;
    }
    // The logarithm turns rounding noise in the stopband into errors of phase, so this transform alone runs in 106 bits.
    let power = powers(sampled, n);
    // SOURCE: public | O. Herrmann, H. W. Schuessler, Design of nonrecursive digital filters with minimum phase, Electronics
    // Letters 6(11), 1970: a small constant added to |H|^2 changes only the middle of the autocorrelation
    let log: Vec<f64> = power.iter().map(|&v| 0.5 * ln((v / power[0]).value() + FLOOR)).collect();

    // SOURCE: common | the phase of a minimum-phase filter is the transform of the odd part of its folded cepstrum (Oppenheim
    // and Schafer, Discrete-Time Signal Processing)
    let transform = Fft::new(n);
    let mut x: Vec<(f64, f64)> = (0..n).map(|k| (log[k.min(n - k)], 0.0)).collect();
    transform.run(&mut x);
    for (k, v) in x.iter_mut().enumerate() {
        let sign = if k == 0 || k == n / 2 { 0.0 } else if k < n / 2 { 1.0 } else { -1.0 };
        *v = (sign * v.0 / n as f64, 0.0);
    }
    transform.run(&mut x);
    // SOURCE: common | the phase of a mixture is the mixture of the phases. Time zero is where the linear share has its middle;
    // the minus sign turns the forward transform that follows into an inverse one.
    for (k, v) in x.iter_mut().enumerate() {
        let half_turns = (1.0 - linear_share) * v.1 / PI;
        let size = exp_neg(-log[k.min(n - k)]) / n as f64;
        *v = (size * sin_pi(0.5 - half_turns), -size * sin_pi(half_turns));
    }
    transform.run(&mut x);

    // A minimum-phase filter is as long as its original. A mixed one does not end; what is cut here is below -245 dB.
    // SOURCE: own | docs/dsp/classic-sinc-notes.md "Other phases"
    let (before, after) = if linear_share == 0.0 { (0, count) } else { (count * 15 / 16, count * 21 / 16) };
    let mut taps: Vec<f64> = (0..before + after).map(|k| x[(n + k - before) % n].0).collect();
    // The ends that are only rounding go.
    let least = taps.iter().fold(0.0f64, |a, t| a.max(t.abs())) * 1e-16;
    taps.truncate(taps.iter().rposition(|t| t.abs() > least).map_or(0, |i| i + 1));
    taps.drain(..taps.iter().position(|t| t.abs() > least).unwrap_or(0));
    let total = sum(taps.iter().copied());
    // SOURCE: common | group delay at zero frequency = first moment of the taps
    let centre = sum(taps.iter().zip(0u32..).map(|(h, k)| k as f64 * h)) / total;
    taps.iter_mut().for_each(|h| *h *= up as f64 / total);
    let phase = if linear_share == 0.0 { Phase::Minimum } else { Phase::Intermediate };
    Some(Fir { name, up, down, taps, centre, phase })
}
