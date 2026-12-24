// SPDX-License-Identifier: MIT
//! Noise in the audio band, the number of edges, and what a converter with late rising edges makes of the bits.
use dsp_dsd_meter::{Fault, Meter, signals::*};
use dsp_dsd_words::CATALOGUE;

/// Name; at its own rate, 997 Hz at 0 dBFS: audio-band error, the same with rising edges 100 ps late, edges per bit.
// SOURCE: own | docs/dsp/dsd-words.md, the tables, with 1.5 dB of room
const LIMITS: [(&str, f64, f64, f64); 12] = [
    ("seven-double", -168.0, -72.0, 0.348),
    ("seven-double-deep", -181.5, -71.0, 0.390),
    ("seven-steady", -167.0, -83.0, 0.5),
    ("seven-steady-deep", -182.5, -106.5, 0.5),
    ("five-swing", -147.5, -127.5, 0.25),
    ("five-swing-deep", -153.5, -133.0, 0.25),
    ("seven-swing", -147.0, -132.0, 0.25),
    ("seven-swing-deep", -167.5, -135.5, 0.25),
    ("five-pulse", -143.0, -142.0, 0.25),
    ("seven-pulse", -149.0, -144.5, 0.25),
    ("five-edge", -146.5, -134.5, 0.125),
    ("seven-edge", -155.5, -135.0, 0.125),
];

#[test]
fn noise_edges_and_faults_are_as_stated() {
    for (s, (name, clean, faulty, edges)) in CATALOGUE.iter().zip(LIMITS) {
        assert_eq!(s.name, name);
        let m = Meter::new(s.rate as u32);
        let make = || s.build(s.rate as u32, 1).unwrap();
        let run = m.run(&make, &tone(997.0, 0.0), 0);
        let a = m.error(&run).audio(&[997.0]);
        let b = m.error_behind(&run, &Fault { late_rise: 100e-12, ..Default::default() }).audio(&[997.0]);
        println!("{name:18} {a:7.1} {b:7.1} {:.4}", run.edges());
        assert!(a < clean && b < faulty, "{name}: {a} {b}");
        assert!((run.edges() - edges).abs() < 0.002, "{name}: {}", run.edges());
    }
}

// SOURCE: public | Sautium HQPlayer atlas, dataset hqp-atlas v1, engine 6.2.3, 2026-11-19, CC BY 4.0, https://sautium.net/hqplayer/atlas/ (docs/research/hqplayer-public/hqplayer-measurements.md)
// Two published modulators for DSD512 that also run at about half the bit rate: noise in the audio band in silence, and per Hz at 50, 100, 200 and 500 kHz.
#[test]
fn two_bit_words_beat_the_published_figures() {
    let m = Meter::new(22_579_200);
    for (name, audio, levels) in [("seven-double", -168.3, [-206.7, -157.9, -104.3, -79.7]), ("seven-steady", -164.7, [-201.7, -154.5, -102.4, -79.4])] {
        let s = dsp_dsd_words::by_name(name).unwrap();
        let e = m.error(&m.run(&|| s.build(22_579_200, 1).unwrap(), &silence(), 0));
        assert!(e.audio(&[]) < audio, "{name}: {}", e.audio(&[]));
        let e = m.error(&m.run(&|| s.build(22_579_200, 1).unwrap(), &tone(997.0, -60.0), 0));
        for (hz, level) in [50e3, 100e3, 200e3, 500e3].iter().zip(levels) {
            assert!(e.density(*hz) < level + 1.0, "{name} at {hz}: {}, published {level}", e.density(*hz));
        }
    }
}

// SOURCE: own | docs/dsp/dsd-words-notes.md "Quiet two-bit words". With input 1/1024 the DC sum wraps at bit rate / 4096.
#[test]
fn small_constant_does_not_make_a_strong_line() {
    let hz = 22_579_200;
    const N: usize = 1 << 17;
    let k = N / 4096;
    for name in ["seven-double", "seven-steady"] {
        let mut m = dsp_dsd_words::by_name(name).unwrap().build(hz, 1).unwrap();
        let mut power = [0.0; 2 * N / 4096];
        let dc = 1.0 / 1024.0;
        let input = vec![dc; N];
        for _ in 0..16 {
            let mut error = dsp_dsd_meter::bits(&mut *m, &input);
            for e in &mut error { *e -= dc / 2.0; }
            let p = dsp_dsd_meter::Transform::new(&error, hz as f64).powers();
            for (a, b) in power.iter_mut().zip(p.power) { *a += b; }
        }
        // Average the adjacent bins on both sides beyond the main lobe. Allow 10 dB above the local floor.
        // SOURCE: public | Sautium, HQPlayer atlas v1, 2026, method §SDM (Lines), https://sautium.net/hqplayer/method/
        let local = (5..=12).map(|i| power[k - i] + power[k + i]).sum::<f64>() / 16.0;
        assert!(power[k] < 10.0 * local, "{name}: {} times local power", power[k] / local);
    }
}
