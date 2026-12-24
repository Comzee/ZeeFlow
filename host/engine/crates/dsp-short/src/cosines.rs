// SPDX-License-Identifier: MIT
//! Two filters shaped by optimisation for little ringing, from any source rate, each in linear and in minimum phase.
//!
//! The kernel is a sum of cosines that ends, smoothly, a few source samples from its centre. The amplitudes come from a convex
//! optimisation done once (design/least_ringing.py, design/early_fall.py); the same curve is sampled for every ratio.
//!
//! The minimum-phase versions have the same magnitude. There are two ways to them, because each fails on the other's kernel:
//!
//! * `least-ringing-44` has zeros on the unit circle, where the logarithm of the usual method is infinite. But nearly all its
//!   zeros are known, and only 27 have to be found: those outside the circle are mirrored to the inside, and the result is a
//!   sum of the same 29 waves again. No transform, and exact to rounding.
//! * `early-fall-52` has 87 zeros to find, too close together for 64-bit numbers. But its response was made positive
//!   everywhere, so the logarithm is safe.
// SOURCE: own | derivation in docs/dsp/short-notes.md "Two ways to minimum phase"

use crate::whole_ratio;
use dsp_api::{Fir, FirDesign, Phase};
use dsp_fir_tools::exact::{sin_pi, sum};
use rustfft::{FftPlanner, num_complex::Complex64};
use std::f64::consts::PI;

/// A kernel that is a sum of cosines, `sum of amplitude[k] * cos(pi k t / half_width)` for |t| <= half_width source samples.
#[derive(Clone, Copy, Debug)]
pub struct Cosines {
    pub name: &'static str,
    /// Source samples on each side of the centre.
    pub half_width: u32,
    /// Up to a factor of `half_width`, amplitude k (k > 0) is the response at k / (2 half_width) of the source rate.
    pub amplitude: &'static [f64],
    /// For a response that touches zero but never crosses it: this much is added to the response at all frequencies, which
    /// makes it positive. 0 for a response that crosses zero.
    pub lift: f64,
    /// Linear or minimum.
    pub phase: Phase,
}

pub const COSINES: [Cosines; 4] = [
    Cosines { name: "least-ringing-44", half_width: 22, amplitude: &LEAST_RINGING, lift: 0.0, phase: Phase::Linear },
    Cosines { name: "least-ringing-44-min", half_width: 22, amplitude: &LEAST_RINGING, lift: 0.0, phase: Phase::Minimum },
    Cosines { name: "early-fall-52", half_width: 26, amplitude: &EARLY_FALL, lift: LIFT, phase: Phase::Linear },
    Cosines { name: "early-fall-52-min", half_width: 26, amplitude: &EARLY_FALL, lift: LIFT, phase: Phase::Minimum },
];

/// -186 dB; the response of [`EARLY_FALL`] goes down to -1.3e-10.
// SOURCE: own | design/early_fall.py prints that figure
const LIFT: f64 = 5e-10;

/// The least ringing (RMS duration) that is flat to 20 kHz from 44.1 kHz with images of the audible band 60 dB down.
// SOURCE: own | design/least_ringing.py, its output section 4
const LEAST_RINGING: [f64; 29] = [
    0.022729545454434254, 0.045450009258073326, 0.045459026013434274, 0.04545016141132464, 0.045458824707484295,
    0.045450415096672504, 0.045458525115406496, 0.0454507131737423, 0.04545824422513589, 0.045450931009191266,
    0.045458192781258525, 0.04545044082011675, 0.04546082171169129, 0.045445830933199365, 0.04546429874123793,
    0.04545411522159059, 0.04542205037476282, 0.045450076836576585, 0.04551305060321561, 0.04533622639152737,
    0.0456579786082271, 0.04044130340665405, 0.022156764857192823, 0.004904938106553687, 7.882103683434045e-05,
    1.7974681750978615e-05, -1.0261258447614129e-05, 7.385243169938556e-06, -5.361381724716674e-06,
];

/// The flattest pass band among kernels of 52 samples that are 13 dB down at the source's Nyquist frequency.
// SOURCE: own | design/early_fall.py
const EARLY_FALL: [f64; 89] = [
    0.019230769230769232, 0.038465888340531926, 0.038457023161048355, 0.03846597107052024, 0.03845726004351038,
    0.038465611439583706, 0.038457690920361436, 0.038465158523600024, 0.038458125581265074, 0.03846479107657892,
    0.03845834321451378, 0.03846485523710847, 0.038457756315078404, 0.03846905486335708, 0.03844905128224556,
    0.038476167571970206, 0.03844871198991674, 0.03846856604085151, 0.03846336997456253, 0.0384495635331555,
    0.03848204760691032, 0.038443054759043846, 0.038482650810059825, 0.038335945143147365, 0.03833188494717605,
    0.027731836046074085, 0.008615384615384615, 0.0003254337845701475, 0.0001865913222506998, 3.272271708113586e-05,
    4.778335364572796e-05, 6.166208786952434e-06, 3.218436052853436e-05, 5.258548307219558e-06, 2.392873308161195e-05,
    6.097615680713181e-06, 1.4543953970040522e-05, 7.172607181857505e-06, 6.235925371092328e-06,
    5.7118654071391945e-06, 1.8741574197073407e-06, 2.7050136149245716e-06, 1.3022672624134838e-06,
    2.471606851264741e-06, 6.760889535740635e-07, 2.1309174422797692e-06, 2.749237012687501e-07,
    1.512424151296242e-06, 1.4673327226601795e-07, 6.885294058428451e-07, 9.073279113318085e-08,
    2.0186838084203696e-07, 5.386583651992862e-09, 7.19016617133235e-08, 6.22249455736655e-08, 1.7118384578054658e-07,
    9.711883034450356e-08, 3.2227432009500744e-07, 6.388069461903622e-08, 3.7131912009070114e-07,
    4.4817796045674034e-08, 3.66257322413466e-07, 5.211000979041136e-08, 3.368180800455345e-07, 8.3474798085947e-08,
    2.8374465278519087e-07, 1.37735671080391e-07, 2.098340670724703e-07, 2.0830322230360495e-07,
    1.2649530431255784e-07, 2.7867998152973937e-07, 5.7062495645268945e-08, 3.168437225723922e-07,
    4.265115883146245e-08, 2.7234126174393457e-07, 1.408877882706131e-07, 6.005054176355992e-08,
    1.0867383182548635e-07, 8.45894517159971e-09, 5.233981925671465e-08, 1.0126845381862621e-08,
    1.1738970132929505e-08, 6.1107919601246294e-09, 8.585247846364735e-10, 1.4544574156370434e-09,
    -3.846153846153846e-12, 4.162023136962635e-11, 4.7884365026213864e-11, 3.161639102463367e-11,
];

fn cos_pi(num: u64, den: u64) -> f64 {
    sin_pi(2 * num + den, 2 * den)
}

impl FirDesign for Cosines {
    fn name(&self) -> &'static str {
        self.name
    }

    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        let up = whole_ratio(source_hz, output_hz, self.half_width)?;
        // The curve is zero at +-half, so 2 * half - 1 taps hold all of it.
        let half = self.half_width as u64 * up as u64;
        let last = 2 * half - 1;
        let mirror = self.phase == Phase::Minimum && self.lift == 0.0;
        let mut taps: Vec<f64> = if !mirror {
            let wave = |n: u64| sum(self.amplitude.iter().zip(0..).map(|(a, k)| a * cos_pi(k * n, half)));
            (0..last).map(|n| wave((n + 1).abs_diff(half))).collect()
        } else {
            let waves = mirrored(self.amplitude, half);
            (0..last).map(|n| sum(waves.iter().zip(0..).map(|(w, k)| w.re * cos_pi(k * n, half) - w.im * sin_pi(k * n, half)))).collect()
        };
        let normalize = |taps: &mut [f64]| {
            let scale = up as f64 / sum(taps.iter().copied());
            taps.iter_mut().for_each(|h| *h *= scale);
        };
        if !mirror {
            taps[half as usize - 1] += self.lift * up as f64;
        }
        normalize(&mut taps);
        if self.phase == Phase::Minimum && !mirror {
            taps = folded(&taps, up as f64)?;
            normalize(&mut taps);
        }
        // For minimum phase the centre is the delay of low frequencies: the centre of gravity of the taps.
        let centre = if self.phase == Phase::Linear {
            (half - 1) as f64
        } else {
            sum(taps.iter().enumerate().map(|(n, h)| n as f64 * h)) / up as f64
        };
        Some(Fir { name: self.name, up, down: 1, taps, centre, phase: self.phase })
    }
}

/// The same waves with their phases changed, so that every zero of their sum over 2 * half points is inside or on the unit
/// circle.
fn mirrored(amplitude: &[f64], half: u64) -> Vec<Complex64> {
    // With y = (2 half / pi * sin(w / 2))^2, which is about the square of the wave number, the response at angle w is
    //     sin(half w) sin(w) * sum over k of (-1)^k a_k / (y_k - y).
    // The amplitudes satisfy sum (-1)^k a_k = 0 (the curve ends at zero), which leaves the sum over k >= 1 of
    // b_k / (y - y_k) with b_k = (-1)^k a_k y_k, and one zero less than it has terms.
    let scale = 2.0 * half as f64 / PI;
    let poles: Vec<f64> = (1..amplitude.len()).map(|k| (scale * sin_pi(k as u64, 2 * half)).powi(2)).collect();
    let weights: Vec<f64> = poles.iter().zip(1..).map(|(p, k)| if k % 2 == 0 { p * amplitude[k] } else { -p * amplitude[k] }).collect();

    // A zero y between 0 and scale^2 is a real angle w: on the circle. Any other is a pair exp(+-zeta), one inside and one
    // outside, with sinh^2(zeta / 2) = -y / scale^2. Keep the zeta of the one outside.
    let outside: Vec<Complex64> = zeros_of_fractions(&weights, &poles)
        .into_iter()
        .filter(|y| y.im != 0.0 || y.re < 0.0 || y.re > scale * scale)
        .map(|y| {
            let zeta = 2.0 * asinh((-y).sqrt() / scale);
            if zeta.re > 0.0 { zeta } else { -zeta }
        })
        .collect();

    let turned = |k: usize| {
        let angle = PI * k as f64 / half as f64;
        // Start from the linear-phase taps 0..2 * half - 1, whose centre is tap half - 1.
        let start = Complex64::new(cos_pi(k as u64 * (half - 1), half), -sin_pi(k as u64 * (half - 1), half));
        // Moving a zero from exp(zeta) to its mirror image exp(-conj(zeta)) turns the phase and keeps the magnitude.
        outside.iter().fold(start, |phase, zeta| {
            let i_angle = Complex64::new(0.0, angle);
            let turn = exp_m1(-zeta.conj() - i_angle) / exp_m1(zeta - i_angle);
            phase * turn / turn.norm()
        })
    };
    amplitude.iter().enumerate().map(|(k, a)| a * turned(k)).collect()
}

/// The minimum-phase version of symmetric taps whose response is positive. None if it is not.
// SOURCE: public | Damera-Venkata, Evans, McCaslin, "Design of Optimal Minimum Phase Digital FIR Filters Using Discrete Hilbert Transforms", IEEE Trans. SP 48(5), 2000, https://users.ece.utexas.edu/~bevans/papers/2000/minPhase/minPhase.pdf
fn folded(taps: &[f64], up: f64) -> Option<Vec<f64>> {
    // SOURCE: own | 16 times the length leaves an error of 6e-11 in the magnitude, 32 times one of rounding size
    let n = (taps.len() * 32).next_power_of_two();
    let mut planner = FftPlanner::new();
    let (forward, inverse) = (planner.plan_fft_forward(n), planner.plan_fft_inverse(n));
    let mut z = vec![Complex64::ZERO; n];
    for (i, h) in taps.iter().enumerate() {
        z[(i + n - taps.len() / 2) % n].re = h / up;
    }
    forward.process(&mut z);
    for v in &mut z {
        if v.re.is_nan() || v.re <= 0.0 {
            return None;
        }
        *v = v.re.ln().into();
    }
    inverse.process(&mut z);
    // Fold the even cepstrum onto positive times.
    for (i, v) in z.iter_mut().enumerate() {
        let weight = if i == 0 || i == n / 2 { 1.0 } else if i < n / 2 { 2.0 } else { 0.0 };
        *v = (v.re * weight / n as f64).into();
    }
    forward.process(&mut z);
    z.iter_mut().for_each(|v| *v = v.exp());
    inverse.process(&mut z);
    Some(z[..taps.len()].iter().map(|v| v.re * up / n as f64).collect())
}

/// asinh(z) without loss of accuracy near z = 0, where high ratios put all the zeros.
fn asinh(z: Complex64) -> Complex64 {
    let less_one = z + z * z / (1.0 + (1.0 + z * z).sqrt());
    Complex64::new(0.5 * (2.0 * less_one.re + less_one.norm_sqr()).ln_1p(), less_one.im.atan2(1.0 + less_one.re))
}

/// exp(z) - 1 without loss of accuracy near z = 0.
fn exp_m1(z: Complex64) -> Complex64 {
    let half_sin = (z.im / 2.0).sin();
    Complex64::new(z.re.exp_m1() * z.im.cos() - 2.0 * half_sin * half_sin, z.re.exp() * z.im.sin())
}

/// All zeros y of sum of weight_k / (y - pole_k), for real, distinct poles.
// SOURCE: common | Aberth-Ehrlich simultaneous root iteration, on the numerator polynomial written through its fractions
fn zeros_of_fractions(weights: &[f64], poles: &[f64]) -> Vec<Complex64> {
    let count = poles.len() - 1;
    // The amplitudes change slowly, so a zero lies near the middle of each pair of poles, off the real line.
    // SOURCE: own | settles for the 29 waves above at every ratio from 2 to 2048
    let mut zeros: Vec<Complex64> = (0..count)
        .map(|j| {
            let gap = poles[j + 1] - poles[j];
            Complex64::new(poles[j] + 0.5 * gap, if j % 2 == 0 { 0.5 * gap } else { -0.5 * gap })
        })
        .collect();
    for _ in 0..200 {
        let mut largest = 0.0f64;
        for j in 0..count {
            let y = zeros[j];
            let (mut value, mut slope, mut from_poles) = (Complex64::ZERO, Complex64::ZERO, Complex64::ZERO);
            for (w, p) in weights.iter().zip(poles) {
                let d = (y - p).inv();
                value += w * d;
                slope -= w * d * d;
                from_poles += d;
            }
            let newton = (slope / value + from_poles).inv();
            let from_others: Complex64 = (0..count).filter(|&i| i != j).map(|i| (y - zeros[i]).inv()).sum();
            let step = newton / (1.0 - newton * from_others);
            if step.is_finite() {
                zeros[j] = y - step;
                largest = largest.max(step.norm() / y.norm());
            }
        }
        if largest < 1e-15 {
            break;
        }
    }
    // Real zeros come out with an imaginary part of rounding size.
    zeros.iter().map(|y| if y.im.abs() < 1e-9 * y.norm() { y.re.into() } else { *y }).collect()
}
