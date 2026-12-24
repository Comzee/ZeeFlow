// SPDX-License-Identifier: MIT
//! The taps against the targets in the table.

use dsp_api::Phase;
use dsp_from_dsd::bits::{byte_stage_taps, BYTE_STAGE_TAPS};
use dsp_from_dsd::recipes::{conversion, noise_filter, Shape, CONVERSIONS, DSD64_KHZ, NOISE_FILTERS};
use rustfft::{num_complex::Complex64, FftPlanner};

/// Response in dB on a fine grid from 0 to half of `rate`, with the grid step.
fn response(taps: &[f64], rate: f64) -> (Vec<f64>, f64) {
    let size = (8 * taps.len()).next_power_of_two().max(1 << 16);
    let mut x: Vec<Complex64> = taps.iter().map(|&t| Complex64::new(t, 0.0)).collect();
    x.resize(size, Complex64::ZERO);
    FftPlanner::new().plan_fft_forward(size).process(&mut x);
    (x[..=size / 2].iter().map(|c| 20.0 * (c.norm() + 1e-30).log10()).collect(), rate / size as f64)
}

fn worst(db: &[f64], step: f64, from: f64, to: f64) -> f64 {
    db.iter().enumerate().filter(|(k, _)| (from..=to).contains(&(*k as f64 * step))).map(|(_, d)| *d).fold(-400.0, f64::max)
}

#[test]
fn every_row_meets_its_targets_at_both_rates() {
    for (is_conversion, r) in CONVERSIONS.iter().map(|r| (true, r)).chain(NOISE_FILTERS.iter().map(|r| (false, r))) {
        for step in [8, 1] {
            if is_conversion && step == 1 { continue }
            let rate = DSD64_KHZ / step as f64;
            let taps = r.taps(step);
            let (db, grid) = response(&taps, rate);
            let at = |f: f64| db[(f / grid).round() as usize];
            assert!((taps.iter().sum::<f64>() - 1.0).abs() < 1e-14, "{} at DC", r.name);
            match r.shape {
                Shape::Sinc { pass, stop, atten, .. } => {
                    // The Kaiser rule's shortest window lands within 2 dB; minimum phase gives up a little more.
                    // Short filters whose edge is wide against the band are the hardest.
                    let slack = if r.phase == Phase::Minimum { 7.0 } else { 4.0 };
                    let got = worst(&db, grid, stop, rate / 2.0);
                    assert!(got < slack - atten, "{} /{step}: {got:.1} dB beyond {stop} kHz", r.name);
                    assert!((0..(pass / grid) as usize).all(|k| db[k].abs() < 0.01), "{} /{step} is not flat", r.name);
                }
                Shape::LongSinc { bit_taps, stop, atten } => {
                    assert_eq!(8 * (taps.len() - 1) + BYTE_STAGE_TAPS, bit_taps, "taps counted at the bit rate");
                    assert!(worst(&db, grid, stop, rate / 2.0) < 1.0 - atten, "{}", r.name);
                    assert!(at(87.5).abs() < 1e-6, "{}", r.name);
                }
                Shape::Butterworth { order, corner } => {
                    assert!((at(corner) + 3.01).abs() < 0.05, "{} /{step} corner {}", r.name, at(corner));
                    let slope = at(2.0 * corner) - at(corner);
                    assert!(slope < -5.0 * order as f64, "{} /{step} falls {slope} dB in an octave", r.name);
                }
                Shape::Recursive { .. } => {
                    assert!(worst(&db, grid, 156.4, 176.4) < -110.0, "{} folds noise onto the music", r.name);
                    let (mut sum, mut peak) = (0.0, 0f64);
                    for t in &taps { sum += t; peak = peak.max(sum) }
                    assert!(peak < 1.005, "{} overshoots by {}", r.name, peak - 1.0);
                }
                Shape::Weights { .. } => assert!(taps.iter().all(|t| *t >= 0.0), "{} rings", r.name),
            }
            if r.phase == Phase::Linear {
                assert!(taps.iter().zip(taps.iter().rev()).all(|(a, b)| (a - b).abs() <= 1e-17), "{} is not symmetric", r.name);
            }
        }
    }
}

#[test]
fn sacd_average_follows_the_sacd_measuring_filter() {
    let (db, grid) = response(&noise_filter("sacd-average").unwrap().taps(1), DSD64_KHZ);
    let at50 = db[(50.0 / grid).round() as usize];
    assert!((at50 + 3.01).abs() < 0.1, "{at50}");
}

#[test]
fn wall_cuts_where_the_manual_says() {
    let (db, grid) = response(&noise_filter("wall").unwrap().taps(8), DSD64_KHZ / 8.0);
    assert!((db[(25.0 / grid).round() as usize] + 6.02).abs() < 0.3);
    assert!(worst(&db, grid, 25.5, 176.4) < -178.0);
}

#[test]
fn minimum_phase_keeps_the_magnitude() {
    for (min, lin) in [("clean-min", "clean-lin"), ("gentle-min", "gentle-lin")] {
        let (a, grid) = response(&conversion(min).unwrap().taps(8), 352.8);
        let (b, _) = response(&conversion(lin).unwrap().taps(8), 352.8);
        // Compared where the response is above -100 dB; both have the same grid only if the transforms match.
        assert_eq!(a.len(), b.len());
        for k in 0..a.len() { assert!(b[k] < -100.0 || (a[k] - b[k]).abs() < 0.05, "{min} at {} kHz: {} {}", k as f64 * grid, a[k], b[k]) }
    }
}

#[test]
fn byte_stage_is_flat_and_folds_nothing() {
    let (db, grid) = response(&byte_stage_taps(), DSD64_KHZ);
    assert!((0..(88.2 / grid) as usize).all(|k| db[k].abs() < 1e-8));
    for k in 1..=4 { assert!(worst(&db, grid, 352.8 * k as f64 - 88.2, 352.8 * k as f64 + 88.2) < -217.0) }
}

#[test]
fn designs_repeat_bit_for_bit() {
    for r in CONVERSIONS.iter().chain(&NOISE_FILTERS).filter(|r| r.name != "sinc-1m") { assert_eq!(r.taps(8), r.taps(8), "{}", r.name) }
}
