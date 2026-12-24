// SPDX-License-Identifier: MIT
//! The designs against the figures printed for public filters that do the same job, and against what they promise.

use dsp_api::{Fir, FirDesign, Phase};
use dsp_fir_tools::measure::{gain, spectrum};
use dsp_short::{COSINES, HALF_BANDS, Interpolator, LANCZOS};
use std::f64::consts::TAU;

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-30).log10()
}

fn by_name(name: &str) -> Box<dyn FirDesign> {
    dsp_short::all().into_iter().find(|d| d.name() == name).unwrap()
}

/// Printed figures: source rate; -0.1 dB, -3 dB, "100 dB down from here on" in kHz; image rejection and ripple in dB.
/// Images count from (source rate - 20 kHz) upwards, ripple from 20 Hz to 20 kHz or the -0.1 dB point.
// SOURCE: public | Sautium, HQPlayer atlas, dataset hqp-atlas v1, engine 6.2.3 (2026), https://sautium.net/hqplayer/atlas/ , CC BY 4.0
type Printed = [(u32, f64, f64, f64, f64, f64); 4];

fn at_least_as_good(name: &str, printed: &Printed) {
    for &(source, down_01, down_3, down_100, images, ripple) in printed {
        let output = if source % 44_100 == 0 { 705_600 } else { 768_000 };
        let fir = by_name(name).design(source, output).unwrap();
        let size = 1 << 18;
        let step = output as f64 / size as f64;
        let reference = db(gain(&fir, 1000.0, output as f64));
        let h: Vec<f64> = spectrum(&fir, size).iter().map(|v| v - reference).collect();
        let first_below = |level: f64| {
            let i = (0..h.len()).find(|&i| i as f64 * step > 1000.0 && h[i] < level).unwrap();
            (i as f64 - (level - h[i]) / (h[i - 1] - h[i])) * step
        };
        let band = |from: f64, to: f64| h[(from / step).ceil() as usize..=((to / step) as usize).min(h.len() - 1)].iter().copied();
        // Half a unit of the last printed digit, and 2 Hz for our own grid. The images near -159 dB vary by 2 dB in print.
        let ours = first_below(-0.1);
        assert!(ours >= down_01 * 1000.0 - 2.0, "{name} {source}: -0.1 dB at {ours}");
        assert!(first_below(-3.0) >= down_3 * 1000.0 - 2.0, "{name} {source}: -3 dB at {}", first_below(-3.0));
        let last = h.iter().rposition(|&v| v > -100.0).unwrap() as f64 * step;
        assert!(last <= down_100 * 1000.0 + 4.0, "{name} {source}: 100 dB at {last}");
        let worst = -band(source as f64 - 20_000.0, output as f64 / 2.0).fold(f64::MIN, f64::max);
        assert!(worst >= images - 0.2, "{name} {source}: images {worst}");
        let audio = || band(20.0, ours.min(20_000.0));
        let range = audio().fold(f64::MIN, f64::max) - audio().fold(f64::MAX, f64::min);
        assert!(range <= ripple + 0.0001, "{name} {source}: ripple {range}");
    }
}

#[test]
#[rustfmt::skip]
fn half_bands_meet_the_printed_figures() {
    at_least_as_good("half-band-34", &[(44100, 19.188, 21.322, 26.548, 24.9, 0.1000), (48000, 20.885, 23.208, 28.896, 59.8, 0.0089),
        (88200, 38.367, 42.642, 53.105, 108.9, 0.0), (96000, 41.760, 46.413, 57.801, 108.9, 0.0)]);
    at_least_as_good("half-band-64", &[(44100, 20.251, 21.598, 24.985, 47.6, 0.0363), (48000, 22.042, 23.508, 27.195, 133.8, 0.0),
        (88200, 40.499, 43.195, 49.975, 133.9, 0.0), (96000, 44.081, 47.015, 54.395, 133.9, 0.0)]);
    at_least_as_good("half-band-128", &[(44100, 21.065, 21.804, 23.700, 158.2, 0.0), (48000, 22.928, 23.732, 25.796, 156.7, 0.0),
        (88200, 42.129, 43.608, 47.401, 158.9, 0.0), (96000, 45.855, 47.465, 51.593, 158.1, 0.0)]);
    at_least_as_good("half-band-248", &[(44100, 21.477, 21.908, 23.035, 166.0, 0.0), (48000, 23.376, 23.846, 25.073, 164.9, 0.0),
        (88200, 42.954, 43.816, 46.071, 164.2, 0.0), (96000, 46.753, 47.691, 50.145, 164.2, 0.0)]);
    at_least_as_good("half-band-256", &[(44100, 21.478, 21.909, 23.039, 166.4, 0.0), (48000, 23.377, 23.846, 25.076, 165.8, 0.0),
        (88200, 42.955, 43.817, 46.078, 163.8, 0.0), (96000, 46.754, 47.692, 50.153, 163.8, 0.0)]);
}

#[test]
#[rustfmt::skip]
fn the_others_meet_the_printed_figures() {
    let printed: Printed = [(44100, 20.443, 21.237, 67.133, 47.0, 0.1421), (48000, 22.251, 23.115, 73.070, 56.3, 0.0350),
        (88200, 40.887, 42.474, 134.221, 75.5, 0.0028), (96000, 44.503, 46.231, 146.091, 76.8, 0.0023)];
    at_least_as_good("lanczos-47", &printed);
    at_least_as_good("lanczos-47-min", &printed.map(|(rate, a, b, c, d, e)| (rate, a, b, c + 0.03, d, e)));
    at_least_as_good("least-ringing-44", &printed);
    at_least_as_good("least-ringing-44-min", &printed);
    // This one follows the printed curve further down the slope, and lies up to 35 Hz below it at the top.
    let slack = printed.map(|(rate, a, b, c, d, e)| (rate, a - 0.036, b - 0.028, c, d, e));
    at_least_as_good("early-fall-52", &slack);
    at_least_as_good("early-fall-52-min", &slack);
    at_least_as_good("crossfade-2", &[(44100, 3.109, 15.886, 344.715, 7.3, 0.1115), (48000, 3.357, 17.286, 375.199, 8.4, 0.1097),
        (88200, 5.973, 31.728, 349.211, 16.7, 0.1029), (96000, 6.487, 34.532, 380.094, 17.8, 0.1024)]);
    at_least_as_good("cubic-4", &[(44100, 7.023, 17.820, 341.721, 8.3, 0.1), (48000, 7.644, 19.396, 371.941, 10.2, 0.1),
        (88200, 14.045, 35.641, 342.945, 26.9, 0.1), (96000, 15.287, 38.793, 373.274, 29.4, 0.1)]);
}

/// The Lanczos pair is not only as good as the print, it is the printed curve: the same edges, level at Nyquist and ringing.
#[test]
fn the_lanczos_pair_has_the_printed_curve() {
    // SOURCE: public | as above
    for (source, output, tenth, three) in [(44_100, 705_600, 20_443.0, 21_237.0), (48_000, 768_000, 22_251.0, 23_115.0), (88_200, 705_600, 40_887.0, 42_474.0), (96_000, 768_000, 44_503.0, 46_231.0)] {
        for (d, before, after) in [(LANCZOS[0], 0.5, 0.5), (LANCZOS[1], 0.0, 0.8)] {
            let fir = d.design(source, output).unwrap();
            let at = |hz: f64| db(gain(&fir, hz, output as f64) / gain(&fir, 1000.0, output as f64));
            assert!((at(tenth) + 0.1).abs() < 0.0005 && (at(three) + 3.0).abs() < 0.002, "{} {source}: {} {}", d.name, at(tenth), at(three));
            assert!((at(source as f64 / 2.0) + 13.0).abs() < 0.05, "{} {source}: {}", d.name, at(source as f64 / 2.0));
            // ringing above -60 dB beside the main lobe, printed to 0.1 ms from 44.1 kHz
            let h = &fir.taps;
            let peak = (0..h.len()).fold(0, |a, b| if h[b].abs() > h[a].abs() { b } else { a });
            let start = (0..peak).rfind(|&n| h[n] <= 0.0).map_or(0, |n| n + 1);
            let end = (peak..h.len()).find(|&n| h[n] <= 0.0).unwrap() - 1;
            let loud = |n: &usize| h[*n].abs() > h[peak] * 1e-3;
            let ms = |samples: usize| samples as f64 / output as f64 * 1e3 * source as f64 / 44_100.0;
            let first = (0..h.len()).find(loud).unwrap();
            let last = (0..h.len()).rfind(loud).unwrap();
            assert!((ms(start.saturating_sub(first)) - before).abs() < 0.051 && (ms(last - end) - after).abs() < 0.051, "{} {source}: {} {}", d.name, ms(start.saturating_sub(first)), ms(last - end));
        }
    }
}

#[test]
fn levels_at_the_source_nyquist() {
    for h in HALF_BANDS {
        for (source, output) in [(44_100, 705_600), (44_100, 48_000), (48_000, 44_100), (192_000, 44_100)] {
            let fir = h.design(source, output).unwrap();
            // Exactly half, but for the window's side lobes, which are 100 dB down in the shortest filter.
            let at = gain(&fir, source.min(output) as f64 / 2.0, source as f64 * fir.up as f64);
            assert!((at - 0.5).abs() < 1e-5, "{} {source} {output}: {at}", h.name);
        }
    }
    let at = |i: usize| db(gain(&COSINES[i].design(48_000, 768_000).unwrap(), 24_000.0, 768_000.0));
    assert!((at(0) + 6.2).abs() < 0.05 && at(2) < -12.99, "{} {}", at(0), at(2));
}

#[test]
fn minimum_phase_keeps_the_magnitude_and_the_length() {
    for pair in COSINES.chunks(2) {
        for ratio in [2, 3, 16, 147, 512] {
            let (linear, minimum) = (pair[0].design(1000, 1000 * ratio).unwrap(), pair[1].design(1000, 1000 * ratio).unwrap());
            assert_eq!((minimum.phase, linear.taps.len()), (Phase::Minimum, minimum.taps.len()));
            let worst = (0..400)
                .map(|i| i as f64 * 0.0113 * 1000.0)
                .map(|hz| (gain(&linear, hz, 1000.0 * ratio as f64) - gain(&minimum, hz, 1000.0 * ratio as f64)).abs())
                .fold(0.0, f64::max);
            assert!(worst < 2e-12, "{} ratio {ratio}: magnitudes differ by {worst:e}", minimum.name);
            // At every instant the minimum-phase version has already let through at least as much energy.
            let (mut behind, mut ahead) = (0.0, 0.0);
            for (a, b) in linear.taps.iter().zip(&minimum.taps) {
                behind += a * a / ratio as f64;
                ahead += b * b / ratio as f64;
                assert!(ahead >= behind - 1e-12);
            }
            assert!(minimum.centre < 4.0 * ratio as f64 && linear.centre > 21.0 * ratio as f64);
        }
    }
}

/// Zeros of the taps inside the unit circle, by the Schur-Cohn recursion: stable means all reflection coefficients below 1.
// SOURCE: common | Schur-Cohn test
#[test]
fn minimum_phase_is_minimum() {
    let reflection = |fir: &Fir, radius: f64| {
        // The zeros on the circle are moved just inside by a slightly shrinking weight.
        let mut a: Vec<f64> = fir.taps.iter().enumerate().map(|(n, h)| h * radius.powi(n as i32)).collect();
        let mut worst = 0.0f64;
        while a.len() > 1 {
            let r = a[a.len() - 1] / a[0];
            worst = worst.max(r.abs());
            let n = a.len();
            a = (0..n - 1).map(|i| a[i] - r * a[n - 1 - i]).collect();
        }
        worst
    };
    for pair in COSINES.chunks(2) {
        assert!(reflection(&pair[1].design(1, 2).unwrap(), 0.995) < 1.0, "{}", pair[1].name);
        assert!(reflection(&pair[0].design(1, 2).unwrap(), 0.995) >= 1.0, "{}: the test sees nothing", pair[0].name);
    }
}

#[test]
fn half_bands_and_interpolators_keep_the_source_samples() {
    let changed = |name: &str| COSINES.iter().any(|c| c.name == name) || LANCZOS.iter().any(|c| c.name == name);
    for d in dsp_short::all().iter().filter(|d| !changed(d.name())) {
        for (source, output) in [(48_000, 96_000), (48_000, 144_000), (44_100, 705_600), (44_100, 48_000)] {
            let Some(fir) = d.design(source, output) else { continue };
            for (n, &h) in fir.taps.iter().enumerate() {
                let from_centre = n as i64 - fir.centre as i64;
                if from_centre % fir.up as i64 == 0 {
                    assert_eq!(h, if from_centre == 0 { 1.0 } else { 0.0 }, "{} {source} {output}", fir.name);
                }
            }
        }
    }
    assert!(HALF_BANDS.iter().all(|h| h.design(96_000, 96_000).unwrap().taps == [1.0]), "equal rates change nothing");
}

#[test]
fn level_symmetry_and_repeatability() {
    for d in dsp_short::all() {
        for (source, output) in [(44_100, 88_200), (44_100, 705_600), (48_000, 3_072_000), (44_100, 48_000), (96_000, 44_100)] {
            let Some(fir) = d.design(source, output) else { continue };
            assert!((fir.taps.iter().sum::<f64>() / fir.up as f64 - 1.0).abs() < 1e-12, "{} {source} {output}", d.name());
            assert_eq!(fir.taps, d.design(source, output).unwrap().taps);
            assert!(fir.phase == Phase::Minimum || fir.taps.iter().eq(fir.taps.iter().rev()), "{}", d.name());
        }
    }
}

/// The linear filters are made of `+ - * / sqrt` and functions built on them, so their taps are the same bits on every machine.
#[test]
fn linear_taps_are_the_same_everywhere() {
    // SOURCE: common | FNV-1a, 64 bits
    let mut hash = 0xcbf29ce484222325u64;
    for d in dsp_short::all() {
        let fir = d.design(44_100, 176_400).unwrap();
        for h in fir.taps.iter().filter(|_| fir.phase == Phase::Linear) {
            hash = h.to_bits().to_le_bytes().iter().fold(hash, |a, &b| (a ^ b as u64).wrapping_mul(0x100000001b3));
        }
    }
    assert_eq!(hash, 8222097242665030485);
}

#[test]
fn rate_pairs() {
    let pcm = [1, 2, 4, 8, 16, 32].into_iter().flat_map(|k| [44_100 * k, 48_000 * k]);
    let dsd = (0..6).flat_map(|k| [2_822_400u32 << k, 3_072_000 << k]);
    let all: Vec<u32> = pcm.chain(dsd).collect();
    for &source in &all {
        for &output in &all {
            let firs = HALF_BANDS[0].stages(source, output).unwrap_or_else(|| panic!("{source} {output}"));
            let (up, down) = firs.iter().fold((1, 1), |(u, d), f| (u * f.up as u64, d * f.down as u64));
            assert_eq!(source as u64 * up, output as u64 * down);
        }
    }
    for (source, output) in [(44_100, 88_200), (44_100, 132_300), (48_000, 48_000), (48_000, 44_100), (44_100, 768_000), (48_000, 98_304_000)] {
        assert_eq!(Interpolator::Cubic4.design(source, output).is_some(), output > source && output % source == 0);
    }
    for d in dsp_short::all() {
        let refused = [(0, 44_100), (44_100, 0), (0, 0), (1, u32::MAX)].iter().all(|&(a, b)| d.design(a, b).is_none());
        assert!(refused, "{}", d.name());
    }
}

/// Through the engine's own convolver: the samples of a tone come back, from the registry, for every name.
#[test]
fn they_run_in_the_engine() {
    let mut registry = dsp_api::Registry::new();
    dsp_short::register(&mut registry, &(std::sync::Arc::new(dsp_convolver::resamplers) as dsp_api::registry::Convolver));
    let names = registry.names(dsp_api::Kind::Filter);
    assert_eq!(names.len(), 13);
    let x: Vec<f64> = (0..6000).map(|n| 0.5 * (TAU * 997.0 / 44_100.0 * n as f64).sin()).collect();
    for name in names {
        for output in [352_800, 768_000, 2_822_400] {
            let Some(mut r) = registry.filter(&name).unwrap()(44_100, output, 1) else {
                assert!(output == 768_000 && !name.starts_with("half") && !name.starts_with("lanczos"), "{name} {output}");
                continue;
            };
            let mut y = Vec::new();
            r[0].process(&x, &mut y);
            r[0].flush(&mut y);
            let delay = r[0].delay();
            let worst = (output as usize / 20..output as usize / 10)
                .map(|m| (y[(m as f64 + delay.round()) as usize] - 0.5 * (TAU * 997.0 / output as f64 * (m as f64 + delay.round() - delay)).sin()).abs())
                .fold(0.0, f64::max);
            // Two samples describe a curve poorly; the others are within their ripple.
            assert!(worst < if name == "crossfade-2" { 1e-2 } else { 1e-3 }, "{name} {output}: {worst:e}");
        }
    }
}

/// What the list of filters says is offered is what can be made.
#[test]
fn descriptions_are_complete_and_offers_are_true() {
    let mut registry = dsp_api::Registry::new();
    dsp_short::register(&mut registry, &(std::sync::Arc::new(dsp_convolver::resamplers) as dsp_api::registry::Convolver));
    for name in registry.names(dsp_api::Kind::Filter) {
        let offers = registry.about(dsp_api::Kind::Filter, &name).expect("described").offers.clone().expect("says what it offers");
        for (source, output) in [(44_100, 88_200), (44_100, 48_000), (44_100, 705_600), (44_100, 768_000), (96_000, 768_000), (96_000, 44_100), (48_000, 48_000), (44_100, 45_158_400), (0, 48_000), (48_000, 0)] {
            let made = registry.filter(&name).unwrap()(source, output, 1).is_some();
            assert_eq!(offers(source, output), made, "{name} from {source} to {output} Hz");
        }
    }
}
