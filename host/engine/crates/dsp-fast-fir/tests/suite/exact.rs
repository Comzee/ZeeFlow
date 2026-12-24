// SPDX-License-Identifier: MIT
//! The accumulator itself, against integers and known sums.
use crate::common::noise;
use dsp_fast_fir::exact::Exact;

#[test]
fn sums_what_doubles_cannot() {
    let mut e = Exact::default();
    for x in [1e300, 1.0, -1e300, 1e-300, f64::MIN_POSITIVE / 4.0] {
        e.add(x);
    }
    assert_eq!((e.value().hi, e.value().lo), (1.0, 1e-300 + f64::MIN_POSITIVE / 4.0));
    e.add(-1.0);
    e.add(-1e-300);
    assert_eq!(e.value().hi, f64::MIN_POSITIVE / 4.0);
    let mut e = Exact::default();
    e.add_product(-3.0, 5.0);
    e.add_product(f64::EPSILON, f64::EPSILON);
    assert_eq!((e.value().hi, e.value().lo), (-15.0, f64::EPSILON * f64::EPSILON));
}

/// Products of 53-bit integers fit 128-bit integers exactly.
#[test]
fn agrees_with_integers() {
    let (a, b) = (noise(3000, 1), noise(3000, 2));
    let (mut e, mut i) = (Exact::default(), 0i128);
    for (a, b) in a.iter().zip(&b) {
        e.add_product(*a, *b);
        i += (a * 2f64.powi(52)) as i128 * (b * 2f64.powi(52)) as i128;
    }
    let v = e.value();
    assert_eq!(v.hi, i as f64 / 2f64.powi(104));
    assert_eq!(v.lo, (i - (v.hi * 2f64.powi(104)) as i128) as f64 / 2f64.powi(104));
}
