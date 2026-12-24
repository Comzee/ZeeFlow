// SPDX-License-Identifier: MIT
//! The taps themselves, and the conversions the page promises.

use dsp_api::{FirDesign, Kind, Phase, Registry};
use dsp_fir_tools::measure::figures;
use dsp_plateau::{ALL, Mode, Plateau, register};
use std::sync::Arc;

/// Against 40-digit values made by an independent program, design/reference_taps.py.
#[test]
fn linear_taps_match_forty_digit_values() {
    let mut worst: f64 = 0.0;
    for line in include_str!("reference_taps.csv").lines().skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        let fir = ALL.iter().find(|d| d.name == f[0]).unwrap().design(f[1].parse().unwrap(), f[2].parse().unwrap()).unwrap();
        let want: f64 = f[4].parse().unwrap();
        worst = worst.max((fir.taps[fir.centre as usize + f[3].parse::<usize>().unwrap()] - want).abs());
    }
    println!("largest tap error {worst:.1e} of full scale");
    assert!(worst < 2e-15);
}

#[test]
fn shape_of_the_tables() {
    for d in ALL.into_iter().filter(|d| d.mode == Mode::Fixed && d.normal.length < 4_000) {
        for (source, output) in [(44_100, 88_200), (48_000, 768_000), (44_100, 48_000), (96_000, 44_100)] {
            let Some(f) = d.design(source, output) else {
                assert!(d.phase != Phase::Linear && source / 1000 != 48 && d.stages(source, output).is_some()); // a table too long to turn
                continue;
            };
            assert_eq!(output as u64 * f.down as u64, source as u64 * f.up as u64);
            assert!((f.taps.iter().sum::<f64>() / f.up as f64 - 1.0).abs() < 1e-13);
            let delay = f.centre / (source as f64 * f.up as f64) * source.min(output) as f64; // samples of the lower rate
            match d.phase {
                Phase::Linear => assert!(f.taps.iter().eq(f.taps.iter().rev()) && 2 * f.centre as usize + 1 == f.taps.len()),
                Phase::Minimum => assert!(delay < 12.0, "{} {delay}", d.name),
                Phase::Intermediate => assert!(delay > 0.75 * d.normal.length as f64 / 2.0),
            }
        }
        assert_eq!(d.design(96_000, 96_000).unwrap().taps, [1.0]);
        assert!(d.design(0, 48_000).is_none() && d.design(48_000, 0).is_none());
    }
}

#[test]
fn every_standard_conversion_has_small_tables() {
    let rates: Vec<u32> = [44_100u32, 48_000].iter().flat_map(|b| (0..12).map(move |k| b << k)).collect();
    // The plan depends on the rates only, so a quick design stands for all.
    for &s in &rates {
        for &o in &rates {
            let stages = ALL[0].stages(s, o).unwrap_or_else(|| panic!("{s} -> {o}"));
            assert!(stages.iter().all(|f| f.taps.len() < 400_000), "{s} -> {o}");
        }
    }
    assert!(ALL[0].stages(44_100, 44_101).is_none());
}

#[test]
fn tables_are_the_same_bit_for_bit() {
    // SOURCE: common | FNV-1a, 64 bits (Fowler, Noll, Vo). A change here is a change of the filter.
    let hash = |name, s, o| {
        let f = ALL.iter().find(|d| d.name == name).unwrap().design(s, o).unwrap();
        f.taps.iter().flat_map(|t| t.to_le_bytes()).fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
    };
    let got = [hash("plateau-sharp", 44_100, 705_600), hash("plateau-early-minimum", 44_100, 705_600), hash("plateau-early-mixed", 96_000, 48_000), hash("ramp-sharp", 44_100, 705_600)];
    assert_eq!(got, [7404524316123790119, 17246697523612826813, 2834643376256185103, 7466981612263779593]);
}

/// A program that has heard the recording first moves the cut down, as far as 0.05 of the band, or 0.12 from hi-res.
#[test]
fn a_lowered_filter_only_falls_earlier() {
    let tidy = *ALL.iter().find(|d| d.name == "tidy-steep-fixed").unwrap();
    for (source, most) in [(44_100, 0.05), (96_000, 0.12)] {
        let edge = |d: Plateau| figures(&d.design(source, 4 * source).unwrap(), source).edges[1] / (source as f64 / 2.0);
        assert!((edge(tidy) - edge(tidy.lowered(1.0)) - most).abs() < 1e-4);
        assert_eq!(edge(tidy.lowered(-1.0)), edge(tidy));
    }
}

#[test]
fn all_are_registered_and_described() {
    let mut r = Registry::new();
    register(&mut r, &(Arc::new(|_: &_, _| Some(vec![])) as _));
    assert_eq!(r.names(Kind::Filter).len(), 24);
    let rates = [0, 44_100, 44_101, 48_000, 96_000, 176_400, 192_000];
    for name in r.names(Kind::Filter).into_iter().filter(|n| n.contains("sharp") || n.starts_with("tidy")) {
        let offers = r.about(Kind::Filter, &name).unwrap().offers.clone().unwrap();
        for (s, o) in rates.iter().flat_map(|&s| rates.map(|o| (s, o))) {
            assert_eq!(offers(s, o), r.filter(&name).unwrap()(s, o, 2).is_some(), "{name} {s} -> {o}");
        }
    }
}
