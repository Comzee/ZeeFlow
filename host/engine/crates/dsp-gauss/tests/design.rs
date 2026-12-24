// SPDX-License-Identifier: MIT
//! The designs: against their formula, against the published measurements, and against themselves.

use dsp_api::{Fir, FirDesign, Phase};
use dsp_fir_tools::measure;
use dsp_gauss::{FILTERS, find, gaussian::normal_tail};

/// Magnitude of `fir` at `x` source Nyquists, 1 being flat.
fn magnitude(fir: &Fir, x: f64) -> f64 {
    measure::gain(fir, x, 2.0 * fir.up as f64)
}

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-30).log10()
}

/// The first frequency, in Nyquists, where the response is down by `level` dB.
fn point(fir: &Fir, level: f64) -> f64 {
    let (mut low, mut high) = (0.5, 1.2);
    for _ in 0..40 {
        let middle = (low + high) / 2.0;
        if db(magnitude(fir, middle)) > -level { low = middle } else { high = middle }
    }
    low
}

/// What is printed for 44.1 -> 705.6, 48 -> 768, 88.2 -> 705.6 and 96 -> 768 kHz: kHz at -0.1, -3 and -100 dB, and dB at the
/// source Nyquist (0: a bound).
// SOURCE: public | Sautium, HQPlayer atlas, dataset hqp-atlas v1, 2026-11-19, CC BY 4.0, https://sautium.net/hqplayer/atlas/
const PRINTED: [(&str, [[f64; 4]; 4]); 11] = [
    ("bell-short", [[19.587, 20.679, 23.721, 25.6], [21.319, 22.508, 25.819, 25.6], [39.170, 41.357, 47.448, 25.6], [42.635, 45.015, 51.644, 25.6]]),
    ("bell-medium", [[19.796, 20.340, 21.855, 125.7], [21.547, 22.139, 23.788, 125.7], [39.592, 40.680, 43.711, 125.6], [43.094, 44.278, 47.576, 125.6]]),
    ("bell-long", [[20.012, 20.392, 21.450, 0.0], [21.782, 22.196, 23.347, 0.0], [40.025, 40.784, 42.900, 0.0], [43.564, 44.391, 46.694, 0.0]]),
    ("bell-xlong-low", [[20.450, 20.498, 20.629, 0.0], [22.259, 22.310, 22.454, 0.0], [40.900, 40.995, 41.259, 0.0], [44.517, 44.620, 44.908, 0.0]]),
    ("bell-xlong-full", [[21.731, 21.779, 21.911, 0.0], [23.653, 23.705, 23.848, 0.0], [43.463, 43.558, 43.821, 0.0], [47.306, 47.410, 47.697, 0.0]]),
    ("bell-gentle-linear", GENTLE),
    ("bell-gentle-blend", GENTLE),
    ("bell-gentle-minimum", GENTLE),
    ("bell-half", [[21.483, 21.914, 23.112, 6.0], [23.383, 23.852, 25.156, 6.0], [42.966, 43.827, 46.225, 6.0], [46.766, 47.703, 50.313, 6.0]]),
    ("bell-half-short", [[21.213, 21.849, 23.618, 6.0], [23.089, 23.781, 25.707, 6.0], [42.426, 43.697, 47.239, 6.0], [46.178, 47.562, 51.416, 6.0]]),
    ("bell-clean", [[18.128, 19.097, 21.796, 118.5], [19.731, 20.786, 23.723, 118.5], [26.828, 30.735, 41.619, 147.8], [29.200, 33.453, 45.300, 147.8]]),
];
const GENTLE: [[f64; 4]; 4] = [[17.626, 18.369, 20.440, 0.0], [19.185, 19.994, 22.247, 0.0], [35.251, 36.738, 40.881, 0.0], [38.368, 39.987, 44.497, 0.0]];

#[test]
fn edges_lie_at_the_published_places() {
    for (name, rows) in PRINTED {
        for ((source, output), [p01, p3, p100, nyquist]) in [(44_100, 705_600), (48_000, 768_000), (88_200, 705_600), (96_000, 768_000)].into_iter().zip(rows) {
            let fir = find(name).unwrap().design(source, output).unwrap();
            let khz = source as f64 / 2000.0;
            for (level, printed) in [(0.1, p01), (3.0, p3), (100.0, p100)] {
                let ours = point(&fir, level) * khz;
                assert!((ours / printed - 1.0).abs() < 4e-5, "{name} {source}: {ours:.4} kHz at -{level} dB, printed {printed}");
            }
            let ours = -db(magnitude(&fir, 1.0));
            assert!(if nyquist == 0.0 { ours > 150.0 } else { (ours - nyquist).abs() < 0.11 }, "{name} {source}: {ours:.2} dB at Nyquist");
        }
    }
}

/// Ringing of the three phases above -60, -100 and -140 dB, before and after the main lobe, ms, for 44.1 -> 705.6 kHz.
// SOURCE: public | HQPlayer atlas v1 as above
#[test]
fn ringing_is_the_published_one() {
    for (name, before, after) in [
        ("bell-gentle-linear", [0.8, 1.3, 1.7], [0.8, 1.3, 1.7]),
        ("bell-gentle-blend", [0.5, 1.0, 1.4], [1.0, 1.6, 2.0]),
        ("bell-gentle-minimum", [0.0, 0.0, 0.0], [1.8, 2.5, 2.9]),
    ] {
        let g = measure::figures(&find(name).unwrap().design(44_100, 705_600).unwrap(), 44_100);
        for (ours, printed) in g.before.iter().chain(&g.after).zip(before.iter().chain(&after)) {
            assert!((ours - printed).abs() < 0.05, "{name}: {:?} {:?}", g.before, g.after);
        }
    }
}

#[test]
fn magnitude_follows_the_formula_and_images_are_gone() {
    for f in &FILTERS {
        let fir = f.design(44_100, 176_400).unwrap();
        let bell = f.bell(44_100, 176_400);
        let deepest = (0..256)
            .map(|i| i as f64 / 64.0)
            .map(|x| (magnitude(&fir, x) - bell.response(x)).abs())
            .fold(0.0, f64::max);
        // On a very steep edge the formula itself is only as good as the rounding of `x - cut`.
        let limit = if f.minimum > 0.0 { -255.0 } else { -285.0 + db((bell.sigma / 32.0).max(1.0)) };
        assert!(db(deepest) < limit, "{}: {:.1} dB off the formula", f.name, db(deepest));
    }
}

#[test]
fn normal_tail_matches_tabled_values() {
    // SOURCE: own | mpmath, 40 digits: erfc(z / sqrt 2) / 2
    for (z, exact) in [
        (0.5, 0.3085375387259869),
        (2.4, 0.008197535924596131),
        (2.6, 0.004661188023718748),
        (7.0, 1.279812543885835e-12),
        (20.0, 2.7536241186062337e-89),
    ] {
        assert!((normal_tail(z) / exact - 1.0).abs() < 1e-14, "{z}");
        assert!((normal_tail(-z) - (1.0 - exact)).abs() < 1e-15);
    }
}

#[test]
fn every_filter_offers_its_rates_and_no_others() {
    let offered = |name: &str, a, b| find(name).unwrap().design(a, b).is_some();
    for f in &FILTERS {
        assert!(offered(f.name, 44_100, 705_600) && offered(f.name, 48_000, 48_000), "{}", f.name);
        assert!(!offered(f.name, 0, 48_000) && !offered(f.name, 48_000, 0));
        let across = f.name != "bell-short";
        assert_eq!(offered(f.name, 44_100, 48_000), across, "{}", f.name);
        assert_eq!(offered(f.name, 96_000, 44_100), across && f.name != "bell-clean", "{}", f.name);
    }
}

#[test]
fn taps_are_scaled_symmetric_and_repeatable() {
    for f in &FILTERS {
        for output in [88_200, 352_800] {
            let fir = f.design(44_100, output).unwrap();
            assert!((fir.taps.iter().sum::<f64>() / fir.up as f64 - 1.0).abs() < 1e-13, "{}", f.name);
            assert_eq!(fir.taps, f.design(44_100, output).unwrap().taps);
            if fir.phase == Phase::Linear {
                assert!(fir.taps.iter().eq(fir.taps.iter().rev()), "{}", f.name);
                assert_eq!(fir.centre, (fir.taps.len() - 1) as f64 / 2.0);
            }
        }
    }
}

#[test]
fn half_band_filters_keep_every_source_sample() {
    for name in ["bell-half", "bell-half-short"] {
        let fir = find(name).unwrap().design(48_000, 384_000).unwrap();
        let centre = fir.centre as usize;
        for (i, &h) in fir.taps.iter().enumerate() {
            if i % 8 == centre % 8 {
                assert!(if i == centre { (h - 1.0).abs() < 1e-15 } else { h == 0.0 }, "{name} tap {i}: {h}");
            }
        }
    }
}

#[test]
fn minimum_phase_has_nothing_before_the_peak() {
    let fir = find("bell-gentle-minimum").unwrap().design(96_000, 768_000).unwrap();
    let peak = (0..fir.taps.len()).max_by(|&a, &b| fir.taps[a].abs().total_cmp(&fir.taps[b].abs())).unwrap();
    let lobe = fir.taps[..peak].iter().rposition(|h| h.signum() != fir.taps[peak].signum()).unwrap();
    let early = fir.taps[..=lobe].iter().fold(0.0f64, |m, h| m.max(h.abs()));
    assert!(db(early / fir.taps[peak]) < -140.0, "{:.1} dB", db(early / fir.taps[peak]));
    let linear = find("bell-gentle-linear").unwrap().design(96_000, 768_000).unwrap();
    assert!(fir.centre < linear.centre / 10.0);
}

#[test]
fn all_rates_run_in_small_stages() {
    let sources = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000, 705_600, 768_000];
    let mut outputs = sources.to_vec();
    outputs.extend([1_411_200, 1_536_000]);
    outputs.extend((0..6).flat_map(|i| [2_822_400 << i, 3_072_000 << i]));
    let filter = find("bell-gentle-linear").unwrap();
    let mut most = 0;
    for a in sources {
        for &b in &outputs {
            let stages = filter.stages(a, b).unwrap_or_else(|| panic!("{a} -> {b}"));
            let ratio: f64 = stages.iter().map(|f| f.up as f64 / f.down as f64).product();
            assert!((ratio * a as f64 / b as f64 - 1.0).abs() < 1e-12, "{a} -> {b}");
            most = most.max(stages.iter().map(|f| f.taps.len()).sum());
        }
    }
    assert!(most < 1 << 20, "{most} taps");
}

/// The designs are made of `+ - * /` and square roots alone, so their taps are the same bits on every machine.
#[test]
fn taps_are_the_same_everywhere() {
    // SOURCE: common | FNV-1a, 64 bits
    let mut hash = 0xcbf29ce484222325u64;
    for f in &FILTERS {
        for h in f.design(44_100, 176_400).unwrap().taps {
            hash = h.to_bits().to_le_bytes().iter().fold(hash, |a, &b| (a ^ b as u64).wrapping_mul(0x100000001b3));
        }
    }
    assert_eq!(hash, 8948058365681398521);
}
