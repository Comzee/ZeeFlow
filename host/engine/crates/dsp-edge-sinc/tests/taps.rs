// SPDX-License-Identifier: MIT
//! The taps themselves, and the conversions the page promises.

use dsp_api::{FirDesign, Kind, Registry};
use dsp_edge_sinc::{ALL, register};
use std::sync::Arc;

/// Against 40-digit values made by an independent program, design/reference_taps.py.
#[test]
fn taps_match_forty_digit_values() {
    let mut worst: f64 = 0.0;
    for line in include_str!("reference_taps.csv").lines().skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        let fir = ALL.iter().find(|d| d.name == f[0]).unwrap().design(f[1].parse().unwrap(), f[2].parse().unwrap()).unwrap();
        let want: f64 = f[4].parse().unwrap();
        worst = worst.max((fir.taps[fir.centre as usize + f[3].parse::<usize>().unwrap()] - want).abs());
    }
    println!("largest tap error {worst:.1e} of full scale");
    assert!(worst < 4.5e-16);
}

#[test]
fn shape_of_the_tables() {
    for d in ALL.iter().filter(|d| d.span < 65_535) {
        for (source, output) in [(44100, 88200), (48000, 768000), (44100, 48000), (48000, 44100)] {
            let f = d.design(source, output).unwrap();
            assert_eq!(output as u64 * f.down as u64, source as u64 * f.up as u64);
            assert_eq!(f.centre as usize * 2 + 1, f.taps.len());
            assert!(f.taps.iter().eq(f.taps.iter().rev()), "{} is not symmetric", d.name);
            assert!((f.taps.iter().sum::<f64>() / f.up as f64 - 1.0).abs() < 1e-13);
        }
        assert_eq!(d.design(96000, 96000).unwrap().taps, [1.0]);
        assert!(d.design(0, 48000).is_none() && d.design(48000, 0).is_none());
    }
}

/// A half-band response passes the source samples through, whatever the ratio.
#[test]
fn hann_returns_the_original_samples() {
    let f = ALL[5].design(44100, 352800).unwrap();
    let c = f.centre as usize;
    assert!((f.taps[c] - 1.0).abs() < 1e-15);
    assert!((8..=c).step_by(8).all(|n| f.taps[c + n] == 0.0));
}

#[test]
fn every_standard_conversion_has_small_tables() {
    let rates: Vec<u32> = [44100u32, 48000].iter().flat_map(|b| (0..12).map(move |k| b << k)).collect();
    // The plan depends on the rates only, so the shortest design stands for all.
    for &s in &rates {
        for &o in &rates {
            let stages = ALL[0].stages(s, o).unwrap_or_else(|| panic!("{s} -> {o}"));
            assert!(stages[..].iter().all(|f| f.taps.len() < 400_000), "{s} -> {o}");
            let ratio = stages.iter().fold(s as f64, |r, f| r * f.up as f64 / f.down as f64);
            assert!((ratio - o as f64).abs() < 1e-6 * o as f64);
        }
    }
    assert!(ALL[0].stages(44100, 44101).is_none());
}

#[test]
fn tables_are_the_same_bit_for_bit() {
    // SOURCE: common | FNV-1a, 64 bits (Fowler, Noll, Vo). A change here is a change of the filter.
    let hash = |i: usize, s, o| {
        let f = ALL[i].design(s, o).unwrap();
        f.taps.iter().flat_map(|t| t.to_le_bytes()).fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
    };
    let got = [hash(4, 44100, 705600), hash(1, 44100, 705600), hash(5, 48000, 44100)];
    assert_eq!(got, [15176466820459599516, 8745638677293189627, 2213612693316375733]);
}

#[test]
fn all_six_are_registered_and_described() {
    let mut r = Registry::new();
    register(&mut r, &(Arc::new(|_: &_, _| Some(vec![])) as _));
    assert_eq!(r.names(Kind::Filter), ["hann-16k", "lobe-128k", "lobe-16k", "lobe-1k", "lobe-4k", "lobe-64k"]);
    let rates = [0, 44_100, 44_101, 48_000, 96_000, 176_400, 192_000];
    for name in r.names(Kind::Filter) {
        let offers = r.about(Kind::Filter, &name).unwrap().offers.clone().unwrap();
        for (s, o) in rates.iter().flat_map(|&s| rates.map(|o| (s, o))) {
            assert_eq!(offers(s, o), r.filter(&name).unwrap()(s, o, 2).is_some(), "{name} {s} -> {o}");
        }
    }
}
