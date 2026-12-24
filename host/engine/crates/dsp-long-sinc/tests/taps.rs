// SPDX-License-Identifier: MIT
//! The taps themselves: exact, symmetric, the same bits everywhere, for the rate pairs the page promises.

use std::sync::Arc;
use dsp_api::{FirDesign, Kind, Registry};
use dsp_long_sinc::{ALL, FLATTOP_FIXED, FLATTOP_LONG, FLATTOP_SHORT, GAUSS_EARLY, GAUSS_LATE, LongSinc, register};

/// Against 40-digit values made by an independent program, design/reference_taps.py.
#[test]
fn taps_match_forty_digit_values() {
    let mut worst: f64 = 0.0;
    for line in include_str!("reference_taps.csv").lines().skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        let design = ALL.iter().find(|d| d.name == f[0]).unwrap();
        let plan = design.plan(f[1].parse().unwrap(), f[2].parse().unwrap()).unwrap();
        worst = worst.max((plan.tap(f[3].parse().unwrap()) - f[4].parse::<f64>().unwrap()).abs());
    }
    println!("largest tap error {worst:.1e} of full scale");
    assert!(worst < 4.5e-16); // two last-place steps of the peak tap, -307 dB
}

#[test]
fn taps_are_symmetric_and_the_same_bits_everywhere() {
    // SOURCE: common | FNV-1a, 64 bits (Fowler, Noll, Vo)
    // Hash over the bytes of all taps, 44.1 -> 705.6 kHz. A change here is a change of the filter.
    let want = [6315961190864319824u64, 15269271354622697628, 15269271354622697628, 14344966763075202761, 12458569438419094587];
    let got = ALL.map(|d| {
        let fir = d.design(44100, 705600).unwrap();
        let c = fir.centre as usize;
        assert!((1..c).all(|n| fir.taps[c - n].to_bits() == fir.taps[c + n].to_bits()));
        assert!((fir.taps.iter().sum::<f64>() / fir.up as f64 - 1.0).abs() < 1e-13);
        fir.taps.iter().flat_map(|t| t.to_le_bytes()).fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
    });
    assert_eq!(got, want);
}

#[test]
fn lengths() {
    let taps = |d: LongSinc, s, o| d.plan(s, o).unwrap().taps();
    assert_eq!(taps(FLATTOP_SHORT, 44100, 352800), 32768);
    assert_eq!(taps(FLATTOP_SHORT, 88200, 705600), 32768);
    for output in [88200, 705600, 22579200] {
        assert_eq!(taps(FLATTOP_FIXED, 44100, output), 1 << 20);
    }
    for d in [FLATTOP_LONG, GAUSS_LATE, GAUSS_EARLY] {
        assert_eq!(taps(d, 48000, 384000), 65536 * 8);
        assert_eq!(taps(d, 48000, 768000), 1 << 20);
        assert_eq!(taps(d, 192000, 768000), 1 << 20);
        assert_eq!(taps(d, 44100, 11289600), 1 << 24);
        assert_eq!(taps(d, 44100, 45158400), 1 << 26);
    }
}

#[test]
fn rate_pairs() {
    for d in ALL {
        for base in [44100, 48000] {
            for s in 0..5 {
                for o in 0..12 {
                    assert_eq!(d.plan(base << s, base << o).is_some(), o >= s); // up by 2^x, 1:1 included
                }
            }
        }
        for (s, o) in [
            (44100, 48000),
            (44100, 768000),
            (96000, 705600),
            (44100, 132300),
            (32000, 64000),
            (88200, 44100),
            (2822400, 5644800),
            (48000, 196608000),
            (0, 0),
        ] {
            assert!(d.plan(s, o).is_none(), "{s} {o}");
        }
    }
}

#[test]
fn the_longest_filter_is_still_exact() {
    let p = FLATTOP_LONG.plan(48000, 98304000).unwrap();
    assert_eq!((p.taps(), p.centre()), (1 << 27, 1 << 26));
    let c = p.centre();
    assert_eq!(p.tap(c), 841.0 / 882.0);
    // the same instants as in the 16x filter: every 128th tap is one of its taps
    let q = FLATTOP_LONG.plan(48000, 768000).unwrap();
    for n in [1, 17, 4096, 100_000, 400_000, 524_000] {
        assert!((p.tap(c + 128 * n) - q.tap(q.centre() + n)).abs() < 1e-17);
    }
}

#[test]
fn all_five_are_registered_and_described() {
    let mut r = Registry::new();
    register(&mut r, &(Arc::new(|_: &_, _| Some(vec![])) as _));
    assert_eq!(r.names(Kind::Filter), ["flattop-fixed", "flattop-long", "flattop-short", "gauss-early", "gauss-late"]);
    for name in r.names(Kind::Filter) {
        let offers = r.about(Kind::Filter, &name).unwrap().offers.clone().unwrap();
        for (s, o) in [(44_100, 88_200), (48_000, 48_000), (44_100, 48_000), (96_000, 48_000), (32_000, 64_000), (0, 48_000)] {
            assert_eq!(offers(s, o), r.filter(&name).unwrap()(s, o, 2).is_some(), "{name} {s} -> {o}");
        }
    }
}

/// Up to DSD2048 no filter needs more than 2^20 taps in a stage, and the first stage is the same filter.
#[test]
fn high_rates_run_in_two_stages() {
    for d in ALL {
        let stages = d.stages(44_100, 90_316_800).unwrap();
        assert!(stages.iter().all(|f| f.taps.len() <= 1 << 20), "{}", d.name);
        if d.name != "flattop-fixed" {
            assert_eq!((stages.len(), stages[0].taps == d.design(44_100, 705_600).unwrap().taps), (2, true));
        }
        assert!(d.stages(44_100, 48_000).is_none());
    }
}

/// `design` computes half the table and mirrors it; that must be the same table.
#[test]
fn a_whole_table_equals_its_single_taps() {
    for (s, o) in [(44100, 44100), (192000, 384000), (44100, 705600)] {
        let (fir, plan) = (FLATTOP_SHORT.design(s, o).unwrap(), FLATTOP_SHORT.plan(s, o).unwrap());
        assert!(fir.taps.iter().zip(0..).all(|(t, i)| t.to_bits() == plan.tap(i).to_bits()));
    }
}

#[test]
fn high_rates_keep_the_ringing_across_the_join() {
    // SOURCE: own | docs/dsp/long-sinc-notes.md "Ends of a stream".
    let mut registry = Registry::new();
    register(&mut registry, &(Arc::new(dsp_convolver::resamplers) as _));
    let design = dsp_long_sinc::FLATTOP_SHORT;
    let plan = design.plan(44_100, 1_411_200).unwrap();
    let mut c = registry.filter(design.name).unwrap()(44_100, 1_411_200, 1).unwrap().remove(0);
    let mut y = Vec::new();
    c.process(&[1.0], &mut y);
    c.flush(&mut y);
    assert_eq!(y.len(), 32);
    for (i, v) in y.iter().enumerate() {
        assert!((plan.tap(plan.centre() + i as u64) - v).abs() < 2e-12, "sample {i}");
    }
}

#[test]
fn the_interpolated_taps_follow_the_final_rate_plan() {
    // SOURCE: own | docs/dsp/long-sinc-notes.md "Sampling the prototype".
    // Compare convolution at individual tap positions, including the very ends.
    for (d, source, output) in [
        (FLATTOP_FIXED, 48_000, 98_304_000),
        (FLATTOP_FIXED, 44_100, 1_411_200),
        (FLATTOP_LONG, 192_000, 24_576_000),
        (GAUSS_LATE, 768_000, 98_304_000),
        (GAUSS_EARLY, 384_000, 6_144_000),
    ] {
        let plan = d.plan(source, output).unwrap();
        let stages = d.stages(source, output).unwrap();
        let (first, tail) = (&stages[0], &stages[1]);
        assert!(first.taps.len() <= 1 << 21);
        assert_eq!(first.up as u64 * tail.up as u64, plan.up);
        let up = tail.up as usize;
        let mut worst = 0.0f64;
        for i in (0..plan.taps() as usize).step_by(7919).chain(0..2 * plan.up as usize) {
            let k = (plan.centre() as usize + i) % plan.taps() as usize;
            let t = k + tail.centre as usize;
            let got = (t % up..tail.taps.len()).step_by(up).filter_map(|j| {
                let a = first.taps.get(t.checked_sub(j)? / up)?;
                Some(a * tail.taps[j])
            }).sum::<f64>();
            worst = worst.max((plan.tap(k as u64) - got).abs());
        }
        println!("{} {source} to {output}, worst tap error {worst:.2e}", d.name);
        assert!(worst < 3e-15);
    }
}
