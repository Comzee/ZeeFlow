// SPDX-License-Identifier: MIT
//! The process as the player runs it: any block sizes, any rate, one track behind another.
mod common;
use common::*;
use dsp_api::{Process, Setup};
use dsp_rebuild_peaks::RebuildPeaks;

#[test]
fn block_sizes_change_nothing() {
    for rate in [44_100, 96_000, 176_400] {
        let (_, y) = spoil(&music("rock", 1, rate, 4.0), "soft", 6.0);
        let mut whole = y.clone();
        RebuildPeaks::new(rate).process(&mut whole);
        for most in [1, 700, 9000] {
            let mut p = RebuildPeaks::new(rate);
            let (mut z, mut rng, mut at) = (y.clone(), Rng(9), 0);
            while at < z.len() {
                let n = (1 + rng.next() as usize % most).min(z.len() - at);
                p.process(&mut z[at..at + n]);
                at += n;
            }
            assert!(same(&whole, &z), "{rate} Hz, blocks up to {most}");
        }
    }
}

#[test]
fn every_rate_has_its_true_delay() {
    for rate in [8_000, 11_025, 16_000, 22_050, 32_000, 44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000, 705_600, 768_000] {
        let mut rng = Rng(rate as u64);
        let x: Vec<f64> = (0..rate as usize / 2).map(|_| 0.1 * rng.gauss()).collect();
        let mut p = RebuildPeaks::new(rate);
        assert!(same(&x, &aligned(&mut p, &x)), "{rate} Hz");
        let late = p.delay() as f64 / rate as f64;
        assert!(late < 1.8 * (44_100.0 / rate as f64).max(1.0), "{rate} Hz: {late} s late");
    }
}

/// A rate that does not fit is refused; one that it says it takes, it takes.
#[test]
fn rates_that_do_not_fit_are_refused() {
    let mut r = dsp_api::Registry::new();
    dsp_rebuild_peaks::register(&mut r);
    let make = r.process("rebuild-peaks").unwrap();
    for (rate_hz, fits) in [(44_100, true), (768_000, true), (64_000, false), (132_300, false), (144_000, false), (288_000, false), (1_411_200, false)] {
        assert_eq!((make(&Setup { rate_hz, bits: 24, channels: 1 }).is_some(), RebuildPeaks::supports(rate_hz)), (fits, fits), "{rate_hz} Hz");
    }
}

/// A clean track behind a clipped one with the same largest sample stays as it is, but for the moment they share a window of analysis.
#[test]
fn the_next_track_does_not_pay_for_this_one() {
    let rate = 44_100;
    let (_, mut both) = spoil(&music("speech", 7, rate, 4.0), "hard", 6.0);
    let n = both.len();
    let mut next: Vec<f64> = music("bass", 8, rate, 8.0).iter().map(|v| 0.97 * v).collect();
    to_16_bit(&mut next);
    both.extend(&next);
    let z = rebuilt(rate, &both);
    assert!(z[..n].iter().zip(&both).any(|(a, b)| a != b));
    let from = n + 2 * 24 * 1024;
    let wrong = z[from..].iter().zip(&both[from..]).filter(|(a, b)| a != b).count();
    assert_eq!(wrong, 0);
}

/// Left and right are worked on by themselves: a silent side stays silent, and mono stays mono.
#[test]
fn channels_do_not_mix() {
    let mut r = dsp_api::Registry::new();
    dsp_rebuild_peaks::register(&mut r);
    let mut p = r.process("rebuild-peaks").unwrap()(&Setup { rate_hz: 44_100, bits: 24, channels: 3 }).unwrap();
    let (_, y) = spoil(&music("strings", 1, 44_100, 4.0), "hard", 6.0);
    let (a, b, c) = (aligned(p[0].as_mut(), &y), aligned(p[1].as_mut(), &vec![0.0; y.len()]), aligned(p[2].as_mut(), &y));
    assert!(same(&a, &c) && b.iter().all(|v| *v == 0.0) && !same(&a, &y));
}

/// A pause of silence, a jump in level: what comes out never leaves the promise of tests/safety.rs, and quiet music is not touched.
#[test]
fn a_jump_in_level_leaves_no_repair_standing() {
    let rate = 44_100;
    let (_, y) = spoil(&music("chords", 3, rate, 9.0), "soft", 6.0);
    let half = y.len() / 2;
    let x: Vec<f64> = y.iter().enumerate().map(|(i, v)| if i < half { *v } else { 0.05 * v }).collect();
    let z = rebuilt(rate, &x);
    for (z, x) in z.iter().zip(&x) { assert!(*x == 0.0 && *z == 0.0 || (1.0..=2.0 + 1e-12).contains(&(z / x))) }
    // the quiet half has the same round tops, only lower: they may be found again, but not by the curve of the loud half
    let top = x[half..].iter().fold(0.0f64, |a, v| a.max(v.abs()));
    assert!(z[half + 100_000..].iter().all(|v| v.abs() <= 2.0 * top));
}
