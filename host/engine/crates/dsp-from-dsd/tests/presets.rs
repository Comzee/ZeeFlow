// SPDX-License-Identifier: MIT
use dsp_api::Resampler;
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
