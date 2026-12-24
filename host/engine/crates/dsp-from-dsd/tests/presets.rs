// SPDX-License-Identifier: MIT
use dsp_api::{Kind, Registry, Resampler};
use dsp_from_dsd::recipes::{CONVERSIONS, NOISE_FILTERS, conversion, noise_filter};
use dsp_from_dsd::{DsdToPcm, PRESETS, Preset};

#[test]
fn every_preset_can_be_built_and_takes_bits_or_samples() {
    let bytes = [0xB4u8, 0x69, 0x5A, 0xFF, 0x00, 0x12].repeat(300);
    let samples: Vec<f64> = bytes.iter().flat_map(|b| (0..8).map(move |i| if b >> (7 - i) & 1 == 1 { 1.0 } else { -1.0 })).collect();
    for p in PRESETS {
        assert!(p.conversion.is_empty() || conversion(p.conversion).is_some(), "{}", p.name);
        assert!(p.noise.is_empty() || noise_filter(p.noise).is_some(), "{}", p.name);
        assert_eq!(PRESETS.iter().filter(|q| q.name == p.name).count(), 1);
        let mut converter = DsdToPcm::new(&Preset::from_name(p.name).unwrap().settings(2_822_400)).unwrap();
        let (mut a, mut b) = (vec![], vec![]);
        converter.process(&bytes, &mut a);
        converter.flush(&mut a);
        Resampler::process(&mut converter, &samples, &mut b);
        converter.flush(&mut b);
        assert_eq!(a.len(), if p.conversion.is_empty() { samples.len() } else { samples.len() / 16 }, "{}", p.name);
        assert!(a == b, "{}", p.name);
    }
    let used = |r: &str| PRESETS.iter().any(|p| p.conversion == r || p.noise == r);
    assert!(CONVERSIONS.iter().chain(&NOISE_FILTERS).all(|r| used(r.name)));
}

#[test]
fn every_preset_is_registered_for_the_rates_it_can_make() {
    let mut r = Registry::new();
    dsp_from_dsd::register(&mut r);
    let names = r.names(Kind::Filter);
    assert_eq!(names.len(), PRESETS.len());
    const DSD64: u32 = 2_822_400;
    let rates = |base: u32| (0..6).flat_map(move |k| [44_100 * base << k, 48_000 * base << k]);
    for name in &names {
        let offers = r.about(Kind::Filter, name).unwrap().offers.clone().unwrap();
        let make = r.filter(name).unwrap();
        let output = if name == "dsd-keep-rate" { DSD64 } else { 176_400 };
        assert!(offers(DSD64, output) && !offers(44_100, output) && !offers(DSD64, 2 * DSD64), "{name}");
        assert!(make(44_100, output, 2).is_none() && make(DSD64, 44_101, 2).is_none());
        let mut two = make(DSD64, output, 2).unwrap();
        assert_eq!(two.len(), 2);
        // silence that begins and ends softly
        let bits: Vec<f64> = (0..40_000).map(|n| if 0x69 >> (7 - n % 8) & 1 == 1 { 1.0 } else { -1.0 }).collect();
        let mut out = Vec::new();
        two[1].process(&bits, &mut out);
        two[1].flush(&mut out);
        let out = &out[two[1].delay().round() as usize..];
        assert_eq!(out.len(), 40_000 * (output as usize / 100) / (DSD64 as usize / 100), "{name}");
        assert!(out[0] == 0.0 && *out.last().unwrap() == 0.0);
    }
    // what is offered can be made: 144 pairs of rates
    let (offers, make) = (r.about(Kind::Filter, "dsd-matched").unwrap().offers.clone().unwrap(), r.filter("dsd-matched").unwrap());
    for (from, to) in rates(64).flat_map(|from| rates(1).map(move |to| (from, to))) {
        assert!(offers(from, to) && make(from, to, 1).is_some(), "{from} to {to}");
    }
}

/// A player drops the first `delay()` samples. What follows must be the music from its first bit on, and none of it may come later than that.
// SOURCE: own | docs/dsp/from-dsd-notes.md "Starts and ends"
#[test]
fn registered_filters_are_as_late_as_they_say() {
    let mut r = Registry::new();
    dsp_from_dsd::register(&mut r);
    let mut state = 1u64;
    let bits: Vec<f64> = (0..200_000).map(|_| { state ^= state << 13; state ^= state >> 7; state ^= state << 17; if state >> 63 == 1 { 1.0 } else { -1.0 } }).collect();
    for p in PRESETS.iter().filter(|p| p.name != "dsd-open-sinc-1m") {
        let mut plain = DsdToPcm::new(&p.settings(2_822_400)).unwrap();
        let hz = if p.conversion.is_empty() { 2_822_400 } else { 176_400 };
        let mut listed = r.filter(p.name).unwrap()(2_822_400, hz, 1).unwrap().remove(0);
        let (mut expected, mut out) = (vec![], vec![]);
        for block in bits.chunks(9000) {
            Resampler::process(&mut plain, block, &mut expected);
            listed.process(block, &mut out);
            assert_eq!(out.len(), expected.len(), "{}: samples are held back", p.name);
        }
        plain.flush(&mut expected);
        listed.flush(&mut out);
        let (late, fade) = (listed.delay().round() as usize, hz as usize / 200);
        assert_eq!(late, fade, "{}", p.name);
        assert_eq!(out.len(), late + expected.len(), "{}", p.name);
        assert!(out[late..][fade..expected.len() - fade] == expected[fade..expected.len() - fade], "{}: moved in time", p.name);
    }
}

/// 0 dB of a disc, 50 % modulation, is full scale with the louder one, and it differs in nothing else.
// SOURCE: own | docs/dsp/from-dsd.md "Level"
#[test]
fn one_registered_filter_is_twice_as_loud() {
    assert!(PRESETS.iter().filter(|p| p.gain_6db).map(|p| p.name).eq(["dsd-matched-6db"]));
    let mut r = Registry::new();
    dsp_from_dsd::register(&mut r);
    let tone: Vec<f64> = (0..200_000).map(|n| 0.5 * (std::f64::consts::TAU * n as f64 / 2822.4).sin()).collect();
    let run = |name: &str| {
        let mut f = r.filter(name).unwrap()(2_822_400, 176_400, 1).unwrap().remove(0);
        let mut out = vec![];
        f.process(&tone, &mut out);
        f.flush(&mut out);
        out
    };
    let (normal, loud) = (run("dsd-matched"), run("dsd-matched-6db"));
    assert_eq!(normal.len(), loud.len());
    assert!(normal.iter().zip(&loud).all(|(a, b)| (2.0 * a - b).abs() < 1e-14));
    let peak = loud.iter().fold(0f64, |a, b| a.max(b.abs()));
    assert!((peak - 1.0).abs() < 1e-3, "{peak}");
}
