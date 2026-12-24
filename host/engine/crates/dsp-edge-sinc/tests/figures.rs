// SPDX-License-Identifier: MIT
//! What the filters do, against the published figures of filters that do the same job.
// SOURCE: public | Sautium, HQPlayer atlas, dataset hqp-atlas v1, 2026-11-19, CC BY 4.0, https://sautium.net/hqplayer/atlas/

use dsp_api::{Fir, FirDesign};
use dsp_edge_sinc::{ALL, EdgeSinc};
use dsp_fir_tools::measure::{figures, gain, spectrum};

fn by_name(name: &str) -> EdgeSinc {
    *ALL.iter().find(|d| d.name == name).unwrap()
}

fn db(gain: f64) -> f64 {
    20.0 * gain.log10()
}

/// Name; source and output rate; in Hz the -0.1 dB and -3 dB points and the last frequency above -100 dB; level at Nyquist;
/// ringing on each side above -60, -100, -140 dB in ms.
type Row = (&'static str, u32, u32, [f64; 3], f64, [f64; 3]);
const PUBLISHED: [Row; 12] = [
    ("lobe-1k", 44100, 705600, [21976.0, 22013.0, 24466.0], -13.0, [5.1, 11.4, 11.6]),
    ("lobe-4k", 44100, 705600, [22032.0, 22041.0, 22654.0], -13.0, [6.9, 43.7, 46.4]),
    ("lobe-16k", 44100, 705600, [22045.0, 22048.0, 22201.0], -13.0, [7.2, 151.8, 185.2]),
    ("lobe-64k", 44100, 705600, [22049.0, 22049.0, 22088.0], -13.0, [7.2, 409.8, 735.5]),
    ("lobe-128k", 44100, 705600, [22049.0, 22050.0, 22069.0], -13.0, [7.2, 563.0, 1456.6]),
    ("hann-16k", 44100, 705600, [22046.0, 22049.0, 22096.0], -6.0, [7.2, 133.2, 179.8]),
    ("lobe-1k", 88200, 705600, [43952.0, 44025.0, 48932.0], -13.0, [2.5, 5.7, 5.8]),
    ("lobe-4k", 88200, 705600, [44063.0, 44081.0, 45307.0], -13.0, [3.4, 21.9, 23.2]),
    ("lobe-16k", 88200, 705600, [44091.0, 44095.0, 44402.0], -13.0, [3.6, 75.9, 92.6]),
    ("lobe-64k", 88200, 705600, [44098.0, 44099.0, 44175.0], -13.0, [3.6, 204.9, 367.7]),
    ("lobe-128k", 88200, 705600, [44099.0, 44099.0, 44138.0], -13.0, [3.6, 278.0, 728.3]),
    ("hann-16k", 88200, 705600, [44092.0, 44098.0, 44192.0], -6.0, [3.6, 66.6, 89.9]),
];

#[test]
fn published_edges_and_ringing() {
    for (name, source, output, edges, at_nyquist, ringing) in PUBLISHED {
        let fir = by_name(name).design(source, output).unwrap();
        let f = figures(&fir, source);
        println!("{name} {source} {output} {f:?}");
        for (got, want) in [f.edges[0], f.edges[1], f.edges[3]].into_iter().zip(edges) {
            assert!((got - want).abs() < 0.6, "{name} {source}: {got} Hz, published {want}"); // printed to 1 Hz
        }
        for (got, want) in f.before.into_iter().zip(ringing) {
            assert!((got - want).abs() < 0.051, "{name} {source}: {got} ms, published {want}"); // printed to 0.1 ms
        }
        assert_eq!(f.before, f.after);
        assert!((db(gain(&fir, source as f64 / 2.0, output as f64)) - at_nyquist).abs() < 0.06);
    }
}

/// The highest level of the images of 0 to 20 kHz.
fn audio_images(fir: &Fir, source: u32) -> f64 {
    let size = (4 * fir.taps.len()).next_power_of_two();
    let from = (source as f64 - 20_000.0) / (source as f64 * fir.up as f64) * size as f64;
    spectrum(fir, size)[from.ceil() as usize..].iter().fold(f64::MIN, |a, &b| a.max(b))
}

#[test]
fn images_of_the_audio_band() {
    // Published: 97.3 and 121.1 dB for the two shortest; for the others only "at least 144 to 164 dB".
    for (name, want) in [("lobe-1k", -97.3), ("lobe-4k", -121.1), ("lobe-16k", -145.1), ("lobe-64k", -169.3), ("lobe-128k", -181.3), ("hann-16k", -198.8)] {
        let got = audio_images(&by_name(name).design(44100, 705600).unwrap(), 44100);
        println!("{name}: {got:.1} dB");
        assert!((got - want).abs() < 0.15, "{name}: {got}");
    }
}

/// Two stages against one: a tone near the top of the band and its images, 44.1 -> 48 kHz.
#[test]
fn two_stages_are_as_good_as_one() {
    let design = by_name("lobe-1k");
    let one = design.design(44100, 48000).unwrap();
    let two = design.stages(44100, 48000).unwrap();
    assert_eq!(two.len(), 2);
    let single = |hz: f64| gain(&one, hz, 44100.0 * one.up as f64);
    let pair = |hz: f64| gain(&two[0], hz, 88200.0) * gain(&two[1], hz, 88200.0 * two[1].up as f64);
    assert!((pair(19_997.0) - 1.0).abs() < 1e-4 && (single(19_997.0) - 1.0).abs() < 1e-4);
    for k in 1..6 {
        for hz in [44100.0 * k as f64 - 19_997.0, 44100.0 * k as f64 + 19_997.0] {
            assert!(pair(hz) <= single(hz) * 1.001 + 1e-13, "{hz}: {:.1} dB, one stage {:.1} dB", db(pair(hz)), db(single(hz)));
        }
    }
}
