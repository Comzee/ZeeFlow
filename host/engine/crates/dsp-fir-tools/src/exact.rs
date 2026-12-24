// SPDX-License-Identifier: MIT
//! Elementary functions made of `+ - * /` only. The standard library's come from the platform and may differ in the last
//! bit from one machine to the next; these cannot, so a filter table is the same everywhere and can be checked by a hash.
//!
//! Angles are fractions of whole numbers and are reduced as whole numbers, so the last of a hundred million taps is as
//! exact as the first.

use std::f64::consts::{LN_2, PI};

// SOURCE: common | Taylor series of sin(pi t)/t and cos(pi t): (-1)^k pi^(2k+1)/(2k+1)!, (-1)^k pi^2k/(2k)!
// SOURCE: own | the numbers are printed by design/constants.py
const SIN: [f64; 10] = [
    PI,
    -5.16771278004997,
    2.5501640398773455,
    -0.5992645293207921,
    0.08214588661112823,
    -0.0073704309457143504,
    0.00046630280576761255,
    -2.1915353447830217e-05,
    7.952054001475513e-07,
    -2.2948428997269873e-08,
];
const COS: [f64; 10] = [
    1.0,
    -4.934802200544679,
    4.0587121264167685,
    -1.3352627688545895,
    0.2353306303588932,
    -0.02580689139001406,
    0.0019295743094039231,
    -0.0001046381049248457,
    4.303069587032947e-06,
    -1.3878952462213771e-07,
];

/// c[0] + c[1] x + c[2] x^2 + ...
pub fn horner(c: &[f64], x: f64) -> f64 {
    c.iter().rev().fold(0.0, |s, &c| s * x + c)
}

/// sin(pi t) for |t| <= 1/4.
fn sin_small(t: f64) -> f64 {
    t * horner(&SIN, t * t)
}

/// cos(pi t) for |t| <= 1/4.
fn cos_small(t: f64) -> f64 {
    horner(&COS, t * t)
}

/// sin(pi p/q), for q up to 2^61.
// SOURCE: public | why a long table needs an exactly reduced angle: docs/research/dsp/02-fir-design-long-filters/design-numerics.md
pub fn sin_pi(p: u64, q: u64) -> f64 {
    let r = p % (2 * q);
    let (r, sign) = if r >= q { (r - q, -1.0) } else { (r, 1.0) };
    let r = r.min(q - r); // r/q is in 0..=1/2
    let s = if 4 * r <= q { sin_small(r as f64 / q as f64) } else { cos_small((q - 2 * r) as f64 / (2 * q) as f64) };
    sign * s
}

/// sinc(p/q) = sin(pi p/q) / (pi p/q).
pub fn sinc(p: u64, q: u64) -> f64 {
    if p == 0 { 1.0 } else { sin_pi(p, q) * q as f64 / (PI * p as f64) }
}

/// Cosine of an angle given as a fraction of a full turn, 2^64 = one turn. Adding up such phases never loses a bit.
pub fn cos_turn(phase: u64) -> f64 {
    const HALF: u64 = 1 << 63;
    let near = phase.min(phase.wrapping_neg()); // cos is even: 0..=2^63 is 0..=pi
    let (a, sign) = if near > HALF / 2 { (HALF - near, -1.0) } else { (near, 1.0) }; // 0..=pi/2
    let t = |x: u64| x as f64 / HALF as f64; // in units of pi
    sign * if a <= HALF / 4 { cos_small(t(a)) } else { sin_small(t(HALF / 2 - a)) }
}

/// Sine of the same kind of angle.
pub fn sin_turn(phase: u64) -> f64 {
    cos_turn(phase.wrapping_sub(1 << 62))
}

const LN2_HI: f64 = 0.6931471803691238; // the first 32 bits of ln 2: k * LN2_HI is exact (design/constants.py)
const LN2_LO: f64 = 1.9082149292705877e-10;

/// e^-q for q in -0.3..=700.
// SOURCE: common | argument reduction with ln 2 in two parts (Cody and Waite), then the Taylor series
pub fn exp_neg(q: f64) -> f64 {
    let k = (q / LN_2 + 0.5).floor();
    let r = (k * LN2_HI - q) + k * LN2_LO; // -q = r - k ln 2, |r| <= 0.35
    let s = (1..=14).rev().fold(1.0, |s, n| 1.0 + s * r / n as f64);
    s * f64::from_bits((1023 - k as u64) << 52)
}

/// Natural logarithm of a normal positive number.
// SOURCE: common | x = m 2^k with m near 1, ln m = 2 artanh((m - 1) / (m + 1)) as a series; the first term left out is below 1e-18
pub fn ln(x: f64) -> f64 {
    let (mut m, mut k) = (f64::from_bits(x.to_bits() & (u64::MAX >> 12) | 1023 << 52), (x.to_bits() >> 52) as f64 - 1023.0);
    if m > std::f64::consts::SQRT_2 {
        (m, k) = (m / 2.0, k + 1.0);
    }
    let s = (m - 1.0) / (m + 1.0);
    let series = (1..=11).rev().fold(0.0, |t, n| s * s * (t + 1.0 / (2 * n + 1) as f64));
    k * LN2_HI + (k * LN2_LO + 2.0 * s * series + 2.0 * s)
}

/// Modified Bessel function I0, for Kaiser windows. All terms are positive, so nothing cancels.
// SOURCE: common | power series I0(x) = sum of ((x/2)^k / k!)^2
pub fn bessel_i0(x: f64) -> f64 {
    let q = x * x / 4.0;
    let (mut term, mut sum, mut k) = (1.0, 1.0, 1.0);
    while term > sum * 1e-18 {
        term *= q / (k * k);
        sum += term;
        k += 1.0;
    }
    sum
}

/// A sum that carries its rounding error along.
// SOURCE: common | Neumaier's variant of Kahan summation
pub fn sum(values: impl IntoIterator<Item = f64>) -> f64 {
    let (mut s, mut c) = (0.0f64, 0.0f64);
    for v in values {
        let t = s + v;
        c += if s.abs() >= v.abs() { (s - t) + v } else { (v - t) + s };
        s = t;
    }
    s + c
}

/// The conversion as whole numbers without a common factor: (up, down). None if a rate is zero.
// SOURCE: common | Euclid
pub fn ratio(source_hz: u32, output_hz: u32) -> Option<(u32, u32)> {
    if source_hz == 0 || output_hz == 0 {
        return None;
    }
    let (mut a, mut b) = (source_hz, output_hz);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    Some((output_hz / a, source_hz / a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn functions_agree_with_the_platform() {
        for i in 0..100_000u64 {
            let x = i as f64 / 100_000.0;
            // The platform's functions get a rounded argument here, which costs them up to 9e-16.
            assert!((sin_pi(i, 100_000) - (PI * x).sin()).abs() < 1e-15);
            let turn = (x * 2f64.powi(64)) as u64;
            assert!((cos_turn(turn) - (2.0 * PI * x).cos()).abs() < 1.5e-15);
            assert!((sin_turn(turn) - (2.0 * PI * x).sin()).abs() < 1.5e-15);
            assert!((exp_neg(40.0 * x) / (-40.0 * x).exp() - 1.0).abs() < 1e-15);
            let y = (80.0 * x - 60.0).exp();
            assert!((ln(y) - y.ln()).abs() <= 2.3e-16 * y.ln().abs().max(0.5) * 2.0, "{y}");
        }
    }

    #[test]
    fn exact_cases() {
        assert_eq!((sin_pi(5, 5), sin_pi(3, 2), exp_neg(0.0), sinc(0, 7), sinc(14, 7)), (0.0, -1.0, 1.0, 1.0, 0.0));
        assert!((bessel_i0(1.0) - 1.2660658777520084).abs() < 1e-15 && bessel_i0(0.0) == 1.0); // DLMF 10.25.2
        assert_eq!(sum([1.0, 1e100, 1.0, -1e100]), 2.0);
        assert_eq!((ratio(44_100, 48_000), ratio(96_000, 48_000), ratio(0, 1)), (Some((160, 147)), Some((1, 2)), None));
    }
}
