// SPDX-License-Identifier: MIT
//! What the filters do, against the published figures of filters that do the same job.
// SOURCE: public | Sautium, HQPlayer atlas, dataset hqp-atlas v1, 2026-11-19, CC BY 4.0, https://sautium.net/hqplayer/atlas/

use dsp_api::{Fir, FirDesign, Phase};
use dsp_classic_sinc::{ALL, ClassicSinc, low_pass};
use dsp_fir_tools::measure::{figures, gain};

fn by_name(name: &str) -> ClassicSinc {
    *ALL.iter().find(|d| d.name == name).unwrap()
}

/// Name; source and output rate; in Hz the -0.1 dB and -3 dB points and the last frequency above -100 dB; ringing before and
/// after the main lobe above -60, -100, -140 dB in ms.
type Row = (&'static str, u32, u32, [f64; 3], [f64; 3], [f64; 3]);
#[rustfmt::skip]
const PUBLISHED: [Row; 28] = [
    ("balanced-linear", 44100, 705600, [19778.0, 20717.0, 23180.0], [0.6, 0.9, 1.1], [0.6, 0.9, 1.1]),
    ("balanced-linear", 96000, 768000, [43052.0, 45097.0, 50462.0], [0.3, 0.4, 0.5], [0.3, 0.4, 0.5]),
    ("balanced-minimum", 44100, 705600, [19778.0, 20717.0, 23180.0], [0.0, 0.0, 0.0], [1.3, 1.8, 2.0]),
    ("balanced-minimum", 96000, 768000, [43052.0, 45097.0, 50462.0], [0.0, 0.0, 0.0], [0.6, 0.8, 0.9]),
    ("quick-linear", 44100, 705600, [18456.0, 20004.0, 24065.0], [0.4, 0.6, 0.7], [0.4, 0.6, 0.7]),
    ("quick-linear", 96000, 768000, [40174.0, 43545.0, 52392.0], [0.2, 0.3, 0.3], [0.2, 0.3, 0.3]),
    ("quick-minimum", 44100, 705600, [18456.0, 20004.0, 24065.0], [0.0, 0.0, 0.0], [0.8, 1.0, 1.2]),
    ("quick-minimum", 96000, 768000, [40174.0, 43545.0, 52392.0], [0.0, 0.0, 0.0], [0.4, 0.5, 0.6]),
    ("closed-linear", 44100, 705600, [19808.0, 20338.0, 21730.0], [1.0, 1.6, 2.0], [1.0, 1.6, 2.0]),
    ("closed-linear", 96000, 768000, [43118.0, 44273.0, 47305.0], [0.4, 0.7, 0.9], [0.4, 0.7, 0.9]),
    ("closed-intermediate", 44100, 705600, [19808.0, 20338.0, 21730.0], [0.6, 1.3, 1.9], [1.3, 2.0, 2.4]),
    ("closed-intermediate", 96000, 768000, [43118.0, 44273.0, 47305.0], [0.3, 0.6, 0.9], [0.6, 0.9, 1.1]),
    ("closed-minimum", 44100, 705600, [19808.0, 20338.0, 21730.0], [0.0, 0.0, 0.0], [2.4, 3.1, 3.7]),
    ("closed-minimum", 96000, 768000, [43118.0, 44273.0, 47305.0], [0.0, 0.0, 0.0], [1.1, 1.4, 1.7]),
    ("crisp-linear", 44100, 705600, [20117.0, 20794.0, 22448.0], [0.8, 1.2, 1.3], [0.8, 1.2, 1.3]),
    ("crisp-linear", 96000, 768000, [43791.0, 45266.0, 48868.0], [0.3, 0.5, 0.6], [0.3, 0.5, 0.6]),
    ("steep-linear", 44100, 705600, [21507.0, 21722.0, 22291.0], [2.0, 3.8, 5.0], [2.0, 3.8, 5.0]),
    ("steep-linear", 96000, 768000, [46818.0, 47285.0, 48524.0], [0.9, 1.8, 2.3], [0.9, 1.8, 2.3]),
    ("steep-minimum", 44100, 705600, [21507.0, 21722.0, 22291.0], [0.0, 0.0, 0.0], [6.0, 8.1, 9.6]),
    ("steep-minimum", 96000, 768000, [46818.0, 47285.0, 48524.0], [0.0, 0.0, 0.0], [2.7, 3.7, 4.4]),
    ("deep-linear", 44100, 705600, [20080.0, 20565.0, 21853.0], [1.1, 1.8, 2.3], [1.1, 1.8, 2.3]),
    ("deep-linear", 96000, 768000, [43711.0, 44768.0, 47571.0], [0.5, 0.8, 1.0], [0.5, 0.8, 1.0]),
    ("deep-minimum", 44100, 705600, [20080.0, 20565.0, 21853.0], [0.0, 0.0, 0.0], [2.8, 3.6, 4.2]),
    ("deep-minimum", 96000, 768000, [43711.0, 44768.0, 47571.0], [0.0, 0.0, 0.0], [1.3, 1.7, 1.9]),
    ("gentle-linear", 44100, 705600, [16738.0, 18425.0, 22546.0], [0.3, 0.5, 0.5], [0.3, 0.5, 0.5]),
    ("gentle-linear", 96000, 768000, [36430.0, 40108.0, 49089.0], [0.2, 0.2, 0.2], [0.2, 0.2, 0.2]),
    ("gentle-minimum", 44100, 705600, [16738.0, 18425.0, 22546.0], [0.0, 0.0, 0.0], [0.6, 0.8, 0.9]),
    ("gentle-minimum", 96000, 768000, [36430.0, 40108.0, 49089.0], [0.0, 0.0, 0.0], [0.3, 0.4, 0.4]),
];

#[test]
fn published_edges_and_ringing() {
    let mut outside = 0;
    for (name, source, output, edges, before, after) in PUBLISHED {
        let design = by_name(name);
        let f = figures(&design.design(source, output).unwrap(), source);
        assert!(f.lobes < -design.response.depth + if design.phase == Phase::Linear { 0.0 } else { 3.0 }, "{name}: {}", f.lobes);
        println!("{name} {source} {f:.2?}");
        for ((got, want), within) in [f.edges[0], f.edges[1], f.edges[3]].into_iter().zip(edges).zip([2.5, 1.5, 2.5]) {
            assert!((got - want).abs() < within, "{name} {source}: {got} Hz, published {want}");
        }
        for (got, want) in f.before.into_iter().chain(f.after).zip(before.into_iter().chain(after)) {
            outside += ((got - want).abs() > 0.0505) as u32; // printed to 0.1 ms
            assert!((got - want).abs() < 0.12, "{name} {source}: {got} ms, published {want}");
        }
    }
    println!("{outside} of 168 ringing figures differ from the print");
    assert_eq!(outside, 0);
}

/// The second length of each response has the same edges, and the depth it is there for.
#[test]
fn second_lengths() {
    for d in ALL.iter().filter(|d| d.name.contains("-trim-") || d.name.contains("-long-")) {
        let first = by_name(&d.name.replace("-trim-", "-").replace("-long-", "-"));
        let [f, g] = [*d, first].map(|d| figures(&d.design(44_100, 705_600).unwrap(), 44_100));
        println!("{} {f:.2?}", d.name);
        assert!((0..2).all(|i| (f.edges[i] - g.edges[i]).abs() < 40.0) && (f.edges[3] - g.edges[3]).abs() < 90.0, "{}", d.name);
        assert!(f.lobes < -d.response.depth + if d.phase == Phase::Linear { 0.0 } else { 3.0 }, "{}: {}", d.name, f.lobes);
    }
}

#[test]
fn other_phases_keep_the_magnitude() {
    let mut out: f64 = 0.0;
    for d in ALL.iter().filter(|d| d.phase != Phase::Linear) {
        for (source, output) in [(44_100, 705_600), (96_000, 48_000)] {
            let fir = d.design(source, output).unwrap();
            let steps = fir.up.max(fir.down);
            let taps = d.response.length as u64 * steps as u64;
            let sampled = low_pass::sampled(d.response.taper.values::<f64>(taps), d.response.cut, taps, steps);
            let scale = fir.up as f64 / sampled.iter().sum::<f64>();
            let linear = Fir { taps: sampled.iter().map(|t| t * scale).collect(), ..fir.clone() }; // what was turned
            let table_hz = source as f64 * fir.up as f64;
            let worst = (0..=200).map(|k| k as f64 / 200.0 * source.min(output) as f64).map(|hz| (gain(&fir, hz, table_hz) - gain(&linear, hz, table_hz)).abs()).fold(0.0, f64::max);
            println!("{} {source} -> {output}: {:.0} dB", d.name, 20.0 * worst.log10());
            out = out.max(worst);
        }
    }
    assert!(out < 1e-6); // -120 dB
}
