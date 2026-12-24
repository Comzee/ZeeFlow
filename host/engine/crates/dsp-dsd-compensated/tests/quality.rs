// SPDX-License-Identifier: MIT
//! Noise, distortion and repeatable error of every modulator, measured from its bits.

use dsp_api::Modulator;
use dsp_dsd_compensated::{CATALOGUE, Shape, by_name, delay, modulator};
use dsp_dsd_meter::{Meter, signals::*};

const DSD256: u32 = 11_289_600;

#[test]
fn noise_and_distortion_beat_the_published_figures() {
    // SOURCE: public | Sautium HQPlayer atlas, dataset hqp-atlas v1, engine 6.2.3, 2026-11-19, CC BY 4.0, https://sautium.net/hqplayer/atlas/ (docs/research/hqplayer-public/hqplayer-measurements.md)
    // DSD256, 20 Hz to 20 kHz, dB: silence, and the residue under 997 Hz at -1 dBFS relative to that tone. For the fifth order and its version for high rates, then the seventh.
    // The quads stand beside an older generation with lower noise.
    let published = |name: &str| match (name.starts_with("five"), name.ends_with("-deep"), name.ends_with("-quad")) {
        (true, _, true) => (-153.2, -148.1),
        (true, true, _) => (-157.5, -156.5),
        (true, false, _) => (-135.2, -134.2),
        (false, _, true) => (-163.7, -159.4),
        (false, true, _) => (-191.1, -187.2),
        (false, false, _) => (-156.0, -155.3),
    };
    let m = Meter::new(DSD256);
    // those made after a published curve: tests/published.rs
    for s in CATALOGUE.iter().filter(|s| matches!(s.shape, Shape::Designed { .. })) {
        let tuning = s.tune(DSD256).unwrap();
        let make = || modulator(&tuning, s.paths, 1);
        let silent = m.error(&m.run(&make, &silence(), delay(s.paths))).audio(&[]);
        let loud = m.error(&m.run(&make, &tone(997.0, -1.0), delay(s.paths))).audio(&[997.0]) + 1.0;
        let (idle, busy) = published(s.name);
        println!("{:24} silence {silent:7.1} ({idle})   -1 dBFS {loud:7.1} ({busy})", s.name);
        assert!(silent < idle + 0.5 && loud < busy + 0.5, "{}: {silent} {loud}", s.name);
    }
}

#[test]
fn compensation_removes_the_repeatable_error() {
    let m = Meter::new(5_644_800);
    for name in ["five-single", "seven-single", "five-strong", "seven-strong"] {
        let s = by_name(name).unwrap();
        let with = s.tune(5_644_800).unwrap();
        let mut without = with.clone();
        without.curve = [0.0; 4];
        let repeats = |t: &dsp_dsd_compensated::Tuning| {
            let make = |seed: u64| -> Box<dyn Modulator> { modulator(t, s.paths, seed) };
            let (_, common, least) = m.repeatable(&make, &twin(19e3, 20e3, 0.0), &[], delay(s.paths), 8);
            common.max(least)
        };
        let (a, b) = (repeats(&without), repeats(&with));
        println!("{name}: repeatable error {a:.1} dB without, {b:.1} dB with compensation");
        assert!(b < a - 12.0, "{name}: {a} {b}");
    }
}

/// The host feeds this much silence after the music and drops as many bits at the start: it must be right to the bit.
#[test]
fn the_reported_delay_is_the_measured_one() {
    let m = Meter::new(2_822_400);
    for name in ["seven-single", "seven-pair", "five-quad", "seven-octet"] {
        let s = by_name(name).unwrap();
        let t = s.tune(2_822_400).unwrap();
        let make = || modulator(&t, s.paths, 1);
        assert_eq!(m.delay(&make), make().delay(), "{name}");
    }
}
