// SPDX-License-Identifier: MIT
//! The taps themselves, and the conversions the page promises.

use dsp_api::{Fir, FirDesign, Kind, Phase, Registry};
use dsp_classic_sinc::{ALL, low_pass, register};
use std::sync::Arc;

/// Against values made in 60 digits by an independent program, design/reference_taps.py.
#[test]
fn linear_taps_match_sixty_digit_values() {
    let mut worst: f64 = 0.0;
    for line in include_str!("reference_taps.csv").lines().skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        let fir = ALL.iter().find(|d| d.name == f[0]).unwrap().design(f[1].parse().unwrap(), f[2].parse().unwrap()).unwrap();
        let want: f64 = f[4].parse().unwrap();
        worst = worst.max((fir.taps[fir.centre as usize + f[3].parse::<usize>().unwrap()] - want).abs());
    }
    println!("largest tap error {worst:.1e} of full scale");
    assert!(worst < 1e-15);
}

#[test]
fn shape_of_the_tables() {
    for d in ALL {
        for (source, output) in [(44_100, 88_200), (48_000, 768_000), (44_100, 48_000), (96_000, 44_100), (96_000, 48_000)] {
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
                Phase::Intermediate => assert!(delay > 0.75 * d.response.length as f64 / 2.0),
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
    let got = [hash("steep-linear", 44_100, 705_600), hash("deep-minimum", 44_100, 705_600), hash("closed-intermediate", 96_000, 48_000), hash("gentle-linear", 48_000, 44_100)];
    assert_eq!(got, [13529497902872104367, 9224892807715543134, 13885116466198890781, 16220679643778963378]);
}

#[test]
fn a_longer_transform_changes_nothing() {
    for (name, share) in [("quick-minimum", 0.0), ("closed-minimum", 0.0), ("closed-intermediate", 0.75), ("deep-minimum", 0.0), ("gentle-minimum", 0.0)] {
        let r = ALL.iter().find(|d| d.name == name).unwrap().response;
        let taps = r.length as u64 * 4;
        let sampled = low_pass::sampled(r.taper.values(taps), r.cut, taps, 4);
        let [short, long] = [1 << 17, 1 << 20].map(|n| low_pass::converted_by(n, "", 4, 1, &sampled, share).unwrap());
        let offset = (short.centre - long.centre).round() as i64; // the ends of a mixed phase are cut where they fade
        let at = |f: &Fir, n: i64| usize::try_from(n).ok().and_then(|n| f.taps.get(n)).copied().unwrap_or(0.0);
        let worst = (0..short.taps.len() as i64).map(|n| (at(&short, n) - at(&long, n - offset)).abs()).fold(0.0, f64::max);
        println!("{name}: taps move by {:.0} dB of full scale, the delay by {:.1e} taps", 20.0 * worst.log10(), short.centre - long.centre - offset as f64);
        assert!(worst < 1e-5);
    }
}

#[test]
fn all_are_registered_and_described() {
    let mut r = Registry::new();
    register(&mut r, &(Arc::new(|_: &_, _| Some(vec![])) as _));
    assert_eq!(r.names(Kind::Filter).len(), 28);
    let rates = [0, 44_100, 44_101, 48_000, 96_000, 176_400, 192_000];
    for name in r.names(Kind::Filter).into_iter().filter(|n| n.ends_with("linear")) {
        let offers = r.about(Kind::Filter, &name).unwrap().offers.clone().unwrap();
        for (s, o) in rates.iter().flat_map(|&s| rates.map(|o| (s, o))) {
            assert_eq!(offers(s, o), r.filter(&name).unwrap()(s, o, 2).is_some(), "{name} {s} -> {o}");
        }
    }
}
