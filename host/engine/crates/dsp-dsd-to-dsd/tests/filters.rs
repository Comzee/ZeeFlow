// SPDX-License-Identifier: MIT
//! The noise filters and the change of rate: responses, exact timing, every pair of rates.
mod common;
use common::*;
use dsp_api::{Kind, Registry, Resampler};
use dsp_dsd_to_dsd::{Width, convert::{is_dsd_rate, plan}, filters::{FILTERS, by_name}};
use std::f64::consts::TAU;

/// Gain and phase of `taps` counted from `centre`, at a share of the rate.
fn response(taps: &[f64], centre: f64, f: f64) -> (f64, f64) {
    let (c, s) = taps.iter().enumerate().fold((0.0, 0.0), |(c, s), (n, t)| {
        let (sin, cos) = (TAU * f * (n as f64 - centre)).sin_cos();
        (c + t * cos, s - t * sin)
    });
    (c.hypot(s), s.atan2(c))
}

fn gain_db(name: &str, hz: f64) -> f64 {
    let (taps, centre) = by_name(name).unwrap().taps();
    db(response(&taps, centre, hz / DSD64 as f64).0)
}

#[test]
fn responses_are_as_stated() {
    // SOURCE: public | the corners: HQPlayer Desktop User Manual 6.3.0, section 4.5
    for (name, hz, want, room) in [
        ("early-50k", 50e3, -3.01, 0.01), ("early-30k", 30e3, -3.01, 0.01), ("early-30k-deep", 30e3, -3.01, 0.01), ("early-25k", 25e3, -3.01, 0.01), ("early-25k-deep", 25e3, -3.01, 0.01),
        ("gentle", 50e3, -3.0, 0.05), ("gentle-deep", 50e3, -3.01, 0.01), ("average", 50e3, -3.01, 0.01), ("comb", 50e3, -3.0, 0.05), ("band", 24e3, 0.0, 1e-3), ("wall", 21.5e3, 0.0, 1e-3),
        // SOURCE: own | docs/dsp/dsd-to-dsd.md, column "At 20 kHz"
        ("matched", 20e3, -0.045, 0.01), ("gentle", 20e3, -0.018, 0.01), ("early-25k", 20e3, -0.16, 0.01), ("early-25k-deep", 20e3, -0.02, 0.01), ("average", 20e3, -0.475, 0.01),
        ("average-long", 20e3, -1.111, 0.01), ("comb", 20e3, -0.109, 0.01), ("comb-plain", 20e3, -0.919, 0.01), ("early-30k", 20e3, -0.002, 0.01), ("wall", 20e3, 0.0, 1e-3),
    ] {
        let got = gain_db(name, hz);
        assert!((got - want).abs() < room, "{name} at {hz}: {got}");
    }
    for hz in [45e3, 46e3, 60e3, 99e3, 0.7e6, 1.41e6] {
        assert!(gain_db("band", hz) < -158.0, "{hz}: {}", gain_db("band", hz));
        assert!(gain_db("wall", hz * 30.0 / 45.0) < -158.0, "{hz}: {}", gain_db("wall", hz * 30.0 / 45.0));
    }
}

/// A sine in, and out comes the sine of the same moment, with the filter's gain and phase and twice the size, to 11 digits, also between the rate families.
#[test]
fn every_kind_of_conversion_is_exact() {
    for (from, to) in [(1, 1), (1, 4), (1, 16), (4, 1), (16, 4)].map(|(a, b)| (a * DSD64, b * DSD64)).into_iter().chain([(DSD64, 3_072_000), (12_288_000, DSD64), (11_289_600, 49_152_000), (3_072_000, 11_289_600)]) {
        for (name, width) in [("matched", Width::Medium), ("gentle", Width::Narrow), ("early-25k", Width::Medium), ("average", Width::Wide)] {
            let filter = by_name(name).unwrap();
            let (taps, centre) = filter.taps();
            for hz in [997.0, 19_000.0, 0.9 * width.pass_hz() * from.min(to) as f64 / DSD64 as f64] {
                let f = hz / from as f64;
                let x: Vec<f64> = (0..40_000 * (from / to).max(1)).map(|n| (TAU * (f * n as f64).fract()).cos()).collect();
                let mut out = Vec::new();
                let mut channel = plan(filter, width, from, to, None).unwrap().channel();
                channel.process(&x, &mut out);
                channel.flush(&mut out);
                assert_eq!(out.len() as u64, (x.len() as u64 * to as u64).div_ceil(from as u64));
                // the taps are for DSD64, and so for every rate
                let (gain, phase) = response(&taps, centre, f);
                let whole = if name.starts_with("early") { centre - centre.round() } else { 0.0 };
                let worst = (out.len() * 2 / 5..out.len() * 3 / 5)
                    .map(|m| (out[m] - 2.0 * gain * (TAU * (hz * m as f64 / to as f64 - f * whole).fract() + phase).cos()).abs())
                    .fold(0.0, f64::max);
                // an early filter's centre is no whole sample, and the converter may round it to the output's grid
                let room = if name.starts_with("early") { TAU * hz / to.min(from) as f64 } else { 3e-9 };
                assert!(worst < room, "{name} {from} to {to} at {hz}: {worst:e}");
            }
        }
    }
}

#[test]
fn all_144_pairs_run_and_other_rates_are_refused() {
    let rates: Vec<u32> = (0..6).flat_map(|k| [2_822_400 << k, 3_072_000 << k]).collect();
    let filter = by_name("gentle").unwrap();
    for &from in &rates {
        assert!(is_dsd_rate(from));
        for &to in &rates {
            let mut channel = plan(filter, Width::Medium, from, to, None).unwrap().channel();
            let mut out = Vec::new();
            channel.process(&vec![0.25; 60_000], &mut out);
            assert!((out[out.len() / 2] - 0.5).abs() < 1e-9, "{from} {to}: {}", out[out.len() / 2]);
        }
    }
    for hz in [0, 705_600, 1_411_200, 2_822_401, 5_000_000] {
        assert!(plan(filter, Width::Medium, hz, DSD64, None).is_none() && plan(filter, Width::Medium, DSD64, hz, None).is_none());
    }
}

#[test]
fn every_filter_is_registered_with_its_text() {
    let mut r = Registry::new();
    dsp_dsd_to_dsd::register(&mut r);
    assert_eq!(r.names(Kind::Filter).len(), FILTERS.len() + 2 * 7);
    for name in r.names(Kind::Filter) {
        let offers = r.about(Kind::Filter, &name).unwrap().offers.clone().unwrap();
        assert!(!offers(44_100, 705_600) && !offers(DSD64, 176_400) && offers(DSD64, 4 * DSD64), "{name}");
        assert_eq!(r.filter(&name).unwrap()(DSD64, 12_288_000, 2).unwrap().len(), 2);
        // a steady level that begins and ends softly, in blocks of any size, and its middle as loud as ever
        let mut f = r.filter(&name).unwrap()(DSD64, 2 * DSD64, 1).unwrap().remove(0);
        let mut run = |block: usize| { let mut out = Vec::new(); vec![0.5; 60_000].chunks(block).for_each(|b| f.process(b, &mut out)); f.flush(&mut out); f.reset(); out };
        let out = run(60_000);
        let late = 2 * DSD64 as usize / 200;
        assert_eq!(out.len(), late + 120_000);
        assert!(out[..late].iter().all(|x| *x == 0.0), "{name}");
        assert!(run(777) == out, "{name}");
        let out = &out[late..];
        assert!(out[0] == 0.0 && out[1] < 1e-6 && *out.last().unwrap() == 0.0 && (out[60_000] - 1.0).abs() < 1e-9, "{name}");
        assert!(r.filter(&name).unwrap()(44_100, DSD64, 2).is_none());
    }
}

/// A player drops the first `delay()` samples. What follows must be the music from its first bit on, and none of it may come later than that.
// SOURCE: own | docs/dsp/from-dsd-notes.md "Starts and ends"
#[test]
fn registered_filters_are_as_late_as_they_say() {
    let mut r = Registry::new();
    dsp_dsd_to_dsd::register(&mut r);
    let bits: Vec<f64> = recording("seven-pair", DSD64, 25_000, sine(997.0, 0.5)).iter().flat_map(|b| (0..8).map(move |i| if b >> (7 - i) & 1 == 1 { 1.0 } else { -1.0 })).collect();
    for filter in &FILTERS {
        for to in [DSD64, 4 * DSD64] {
            let mut plain = plan(filter, Width::Medium, DSD64, to, None).unwrap().channel();
            let mut listed = r.filter(&format!("dsd-dsd-{}", filter.name)).unwrap()(DSD64, to, 1).unwrap().remove(0);
            let (mut expected, mut out) = (vec![], vec![]);
            for block in bits.chunks(9000) {
                plain.process(block, &mut expected);
                listed.process(block, &mut out);
                assert_eq!(out.len(), expected.len(), "{}: samples are held back", filter.name);
            }
            plain.flush(&mut expected);
            listed.flush(&mut out);
            let (late, fade) = (listed.delay().round() as usize, to as usize / 200);
            assert_eq!(late, fade + plain.delay().round() as usize, "{}", filter.name);
            assert_eq!(out.len(), fade + expected.len(), "{}", filter.name);
            assert!(out[fade..][fade..expected.len() - fade] == expected[fade..expected.len() - fade], "{}: moved in time", filter.name);
        }
    }
}
