// SPDX-License-Identifier: MIT
//! What the filters do, against the published figures of filters that do the same job. The adaptive ones are in their clean state.
// SOURCE: public | Sautium, HQPlayer atlas, dataset hqp-atlas v1, 2026-11-19, CC BY 4.0, https://sautium.net/hqplayer/atlas/

use dsp_api::{FirDesign, Phase};
use dsp_fir_tools::measure::{figures, gain};
use dsp_plateau::{ALL, Plateau};

fn by_name(name: &str) -> Plateau {
    *ALL.iter().find(|d| d.name == name).unwrap()
}

/// Name; source and output rate; in Hz the -0.1 dB and -3 dB points and the last frequency above -100 dB; ringing before and
/// after the main lobe above -60, -100, -140 dB in ms.
type Row = (&'static str, u32, u32, [f64; 3], [f64; 3], [f64; 3]);
#[rustfmt::skip]
const PUBLISHED: [Row; 22] = [
    ("plateau-sharp", 44100, 705600, [20593.0, 20898.0, 21724.0], [1.3, 3.5, 4.4], [1.3, 3.5, 4.4]),
    ("plateau-sharp", 88200, 705600, [41187.0, 41796.0, 43448.0], [0.6, 1.7, 2.2], [0.6, 1.7, 2.2]),
    ("plateau-gentle", 44100, 705600, [19467.0, 20564.0, 23508.0], [0.4, 1.0, 1.2], [0.4, 1.0, 1.2]),
    ("plateau-gentle", 88200, 705600, [38934.0, 41127.0, 47016.0], [0.2, 0.5, 0.6], [0.2, 0.5, 0.6]),
    ("plateau-medium", 44100, 705600, [19737.0, 20283.0, 21749.0], [0.8, 2.0, 2.4], [0.8, 2.0, 2.4]),
    ("plateau-medium", 88200, 705600, [39473.0, 40566.0, 43499.0], [0.4, 1.0, 1.2], [0.4, 1.0, 1.2]),
    ("plateau-long", 44100, 705600, [20081.0, 20385.0, 21211.0], [1.3, 3.5, 4.4], [1.3, 3.5, 4.4]),
    ("plateau-long", 88200, 705600, [40162.0, 40771.0, 42423.0], [0.6, 1.7, 2.2], [0.6, 1.7, 2.2]),
    ("plateau-steep", 44100, 705600, [20459.0, 20497.0, 20600.0], [5.3, 22.7, 32.7], [5.3, 22.7, 32.7]),
    ("plateau-steep", 88200, 705600, [40917.0, 40993.0, 41199.0], [2.6, 11.3, 16.3], [2.6, 11.3, 16.3]),
    ("plateau-full", 44100, 705600, [21740.0, 21778.0, 21881.0], [5.1, 22.4, 32.6], [5.1, 22.4, 32.6]),
    ("plateau-full", 88200, 705600, [43480.0, 43556.0, 43762.0], [2.6, 11.2, 16.3], [2.6, 11.2, 16.3]),
    ("plateau-early-linear", 44100, 705600, [17740.0, 18350.0, 20005.0], [0.7, 1.8, 2.2], [0.7, 1.8, 2.2]),
    ("plateau-early-linear", 88200, 705600, [35480.0, 36700.0, 40010.0], [0.3, 0.9, 1.1], [0.3, 0.9, 1.1]),
    ("plateau-early-mixed", 44100, 705600, [17740.0, 18350.0, 20005.0], [0.4, 1.5, 2.2], [1.0, 2.2, 2.9]),
    ("plateau-early-mixed", 88200, 705600, [35480.0, 36700.0, 40010.0], [0.2, 0.8, 1.1], [0.5, 1.1, 1.5]),
    ("plateau-early-minimum", 44100, 705600, [17740.0, 18350.0, 20005.0], [0.0, 0.0, 0.0], [2.5, 3.6, 4.2]),
    ("plateau-early-minimum", 88200, 705600, [35480.0, 36700.0, 40010.0], [0.0, 0.0, 0.0], [1.3, 1.8, 2.1]),
    ("tidy-plateau", 44100, 705600, [18149.0, 19034.0, 21422.0], [0.5, 1.3, 1.5], [0.5, 1.3, 1.5]),
    ("tidy-plateau", 88200, 705600, [26924.0, 30482.0, 40093.0], [0.2, 0.3, 0.4], [0.2, 0.3, 0.4]),
    ("tidy-steep", 44100, 705600, [18466.0, 19173.0, 21038.0], [0.8, 1.3, 1.5], [0.8, 1.3, 1.5]),
    ("tidy-steep", 88200, 705600, [28196.0, 31041.0, 38547.0], [0.2, 0.3, 0.4], [0.2, 0.3, 0.4]),
];

#[test]
fn published_edges_and_ringing() {
    let mut outside = 0;
    for (name, source, output, edges, before, after) in PUBLISHED {
        let f = figures(&by_name(name).design(source, output).unwrap(), source);
        println!("{name} {source} {f:.2?}");
        for (got, want) in [f.edges[0], f.edges[1], f.edges[3]].into_iter().zip(edges) {
            assert!((got - want).abs() < 2.5, "{name} {source}: {got} Hz, published {want}"); // printed to 1 Hz
        }
        for (got, want) in f.before.into_iter().chain(f.after).zip(before.into_iter().chain(after)) {
            outside += ((got - want).abs() > 0.0505) as u32; // printed to 0.1 ms
            assert!((got - want).abs() < 0.2, "{name} {source}: {got} ms, published {want}");
        }
    }
    println!("{outside} of 132 ringing figures differ from the print");
}

/// The ramp filters have the edges of the plateau filters, and 245 dB of depth.
#[test]
fn ramp_beside_plateau() {
    for d in ALL.iter().filter(|d| d.name.starts_with("ramp-")) {
        let [f, g] = [*d, by_name(&d.name.replace("ramp-", "plateau-"))].map(|d| figures(&d.design(44_100, 705_600).unwrap(), 44_100));
        println!("{} {f:.2?}", d.name);
        assert!([0, 1, 3].iter().all(|&i| (f.edges[i] - g.edges[i]).abs() < 60.0), "{}", d.name);
        assert!(f.lobes < -245.0, "{}: {}", d.name, f.lobes);
    }
}

#[test]
fn other_phases_keep_the_magnitude() {
    let mut worst = (-400.0, -400.0);
    for name in ["plateau-early-minimum", "plateau-early-mixed", "ramp-early-minimum", "ramp-early-mixed"] {
        for (source, output) in [(44_100, 705_600), (96_000, 48_000)] {
            let (fir, linear) = (by_name(name).design(source, output).unwrap(), by_name(&format!("{}linear", &name[..name.rfind('-').unwrap() + 1])).design(source, output).unwrap());
            let table_hz = source as f64 * fir.up as f64;
            let off = |from: f64, to: f64| {
                let hz = |k: i32| (from + (to - from) * k as f64 / 400.0) * source.min(output) as f64;
                20.0 * (0..=400).map(hz).map(|hz| (gain(&fir, hz, table_hz) - gain(&linear, hz, table_hz)).abs()).fold(1e-20, f64::max).log10()
            };
            let (pass, stop) = (off(0.0, 0.4), off(0.4, 1.0));
            println!("{name} {source} -> {output}: {pass:.0} dB below 0.4 of the lower rate, {stop:.0} dB above");
            // the linear filter is the mean of the turned taps and their mirror image, which differs a little on the slope, most at 2x
            assert!(fir.phase != Phase::Linear);
            worst = (f64::max(worst.0, pass), f64::max(worst.1, stop));
        }
    }
    assert!(worst.0 < -130.0 && worst.1 < -80.0, "{worst:?}");
}
