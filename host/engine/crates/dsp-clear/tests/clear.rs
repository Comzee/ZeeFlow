// SPDX-License-Identifier: MIT
use dsp_api::{FirDesign, Kind, Quantiser, Registry, Setup};
use dsp_clear::{Clear, Clear24, Clear24Even, ClearHires, shaper::{Deep, EVEN_HEAD, Even, HEAD, noise_gain}};
use dsp_fir_tools::measure::{figures, gain};
use rustfft::{FftPlanner, num_complex::Complex};
use std::sync::Arc;

#[test]
fn the_filter_has_the_figures_of_its_page() {
    for (source, output) in [(44_100u32, 705_600u32), (48_000, 768_000), (88_200, 705_600), (44_100, 176_400)] {
        let fir = Clear.design(source, output).unwrap();
        let k = source as f64 / 44_100.0;
        let f = figures(&fir, source);
        for (got, want) in [f.edges[0], f.edges[1], f.edges[3]].into_iter().zip([21_190.6, 21_403.3, 21_936.9]) {
            assert!((got - want * k).abs() < 1.0 * k, "{source}: {got} Hz, not {}", want * k);
        }
        for (got, want) in f.before.into_iter().chain(f.after).zip([1.92, 3.41, 4.90, 1.92, 3.41, 4.90]) {
            assert!((got * k - want).abs() < 0.02, "{source}: {got} ms");
        }
        assert!((f.delay_ms * k - 60.0).abs() < 1e-9);
        // Direct sums, crowded towards the edge where the lobes are highest.
        let (half, top) = (source as f64 / 2.0, output as f64 / 2.0);
        let level = |hz: f64| gain(&fir, hz, output as f64);
        let images = (0..=200).map(|i| level(half + (top - half) * (i as f64 / 200.0).powi(3))).fold(0.0, f64::max);
        let off = (0..=50).map(|i| (level(i as f64 * 400.0 * k) - 1.0).abs()).fold(0.0, f64::max);
        println!("{source} -> {output}: images {:.0} dB, off by {:.0} dB", 20.0 * images.log10(), 20.0 * off.log10());
        assert!(images < 1e-15 && off < 1e-15);
        // It only falls: never above 0 dB.
        let fall: Vec<f64> = (0..=60).map(|i| level((20_900.0 + 20.0 * i as f64) * k)).collect();
        assert!(fall.windows(2).all(|w| w[1] <= w[0] + 1e-14) && fall[0] <= 1.0 + 1e-14);
    }
}

#[test]
fn the_filter_for_hires_files_keeps_44_khz_and_closes_at_half_the_rate() {
    for (source, output) in [(88_200u32, 705_600u32), (96_000, 768_000), (176_400, 705_600)] {
        let fir = ClearHires.design(source, output).unwrap();
        let k = source as f64 / 88_200.0;
        let f = figures(&fir, source);
        for (got, want) in [f.edges[0], f.edges[1], f.edges[3]].into_iter().zip([44_019.6, 44_038.6, 44_086.4]) {
            assert!((got - want * k).abs() < 1.0 * k, "{source}: {got} Hz, not {}", want * k);
        }
        for (got, want) in f.before.into_iter().chain(f.after).zip([3.48, 29.49, 42.03, 3.48, 29.49, 42.03]) {
            // At a ratio of 4 the taps lie up to 22 degrees beside the crests, 0.7 dB; near the peak that is 8 % of the time.
            assert!((got * k - want).abs() < (0.08 * want).min(0.3), "{source}: {got} ms");
        }
        let (half, top) = (source as f64 / 2.0, output as f64 / 2.0);
        let level = |hz: f64| gain(&fir, hz, output as f64);
        let images = (0..=120).map(|i| level(half + (top - half) * (i as f64 / 120.0).powi(3))).fold(0.0, f64::max);
        let off = (0..=50).map(|i| (level(i as f64 * 800.0 * k) - 1.0).abs()).fold(0.0, f64::max);
        assert!(images < 1e-15 && off < 1e-15, "{source}: {images:e} {off:e}");
        let fall: Vec<f64> = (0..=60).map(|i| level((43_985.0 + 2.0 * i as f64) * k)).collect();
        assert!(fall.windows(2).all(|w| w[1] <= w[0] + 1e-14) && fall[0] <= 1.0 + 1e-14);
    }
}

#[test]
fn it_goes_down_too_and_to_any_rate() {
    for (source, output) in [(192_000u32, 44_100u32), (44_100, 48_000), (96_000, 48_000), (44_100, 768_000)] {
        let stages = dsp_fir_tools::stages::stages(&Clear, source, output).unwrap();
        let steep = stages.iter().find(|f| f.name == "clear").unwrap();
        assert!(!stages.is_empty() && stages.len() <= 2 && steep.taps.iter().all(|t| t.is_finite()));
    }
    assert_eq!(Clear.design(44_100, 44_100).unwrap().taps, [1.0]);
    assert!(Clear.design(0, 44_100).is_none());
}

/// Noise in dB against a full-scale sine, from 20 Hz to `top`.
fn noise(words: &[i32], input: &[f64], top: f64, head: f64) -> f64 {
    let n = words.len();
    let scale = (8_388_607.0 - head) / 8_388_608.0;
    // SOURCE: common | Kaiser window; beta 32 hides nothing above -300 dB
    let window: Vec<f64> = (0..n).map(|i| dsp_fir_tools::exact::bessel_i0(32.0 * (1.0 - (2.0 * i as f64 / (n - 1) as f64 - 1.0).powi(2)).max(0.0).sqrt())).collect();
    let energy: f64 = window.iter().map(|v| v * v).sum();
    let mut x: Vec<_> = words.iter().zip(input).zip(&window).map(|((w, x), v)| Complex::new(((*w >> 8) as f64 / 8_388_608.0 - x * scale) * v, 0.0)).collect();
    FftPlanner::new().plan_fft_forward(n).process(&mut x);
    let bin = |hz: f64| (hz / 705_600.0 * n as f64) as usize;
    10.0 * (x[bin(20.0)..bin(top)].iter().map(|v| v.norm_sqr()).sum::<f64>() * 4.0 / n as f64 / energy).log10()
}

#[test]
fn the_shaper_leaves_287_db_in_the_audio_band_whatever_plays() {
    let n = 1 << 18;
    let tone = |hz: f64, level: f64| (0..n).map(|i| level * (std::f64::consts::TAU * (hz * i as f64 / 705_600.0).fract()).sin()).collect::<Vec<_>>();
    for (what, input) in [("silence", vec![0.0; n]), ("997 Hz at 0 dBFS", tone(997.0, 1.0)), ("19 kHz at 0 dBFS", tone(19_000.0, 1.0)), ("-300 dBFS", tone(997.0, 1e-15)), ("half a step", vec![0.5 / 8_388_608.0; n])] {
        let mut words = vec![0; n];
        Clear24::new(705_600, 24, 1, 0).unwrap().process(&input, &mut words);
        let (band, all) = (noise(&words, &input, 20_000.0, HEAD), noise(&words, &input, 352_000.0, HEAD));
        println!("{what}: {band:.1} dBFS to 20 kHz, {all:.1} in all");
        // The difference of words and input is itself rounded in 64 bits: about -327 dBFS.
        assert!(band < -282.0 && (all + 126.0).abs() < 0.3, "{what}: {band:.1}, {all:.1}");
    }
}

#[test]
fn the_even_shaper_leaves_208_db_and_no_more_in_all_than_slope_5() {
    let n = 1 << 18;
    let tone = |hz: f64, level: f64| (0..n).map(|i| level * (std::f64::consts::TAU * (hz * i as f64 / 705_600.0).fract()).sin()).collect::<Vec<_>>();
    for (what, input) in [("silence", vec![0.0; n]), ("997 Hz at 0 dBFS", tone(997.0, 1.0)), ("19 kHz at 0 dBFS", tone(19_000.0, 1.0)), ("half a step", vec![0.5 / 8_388_608.0; n])] {
        let mut words = vec![0; n];
        Clear24Even::new(705_600, 24, 1, 0).unwrap().process(&input, &mut words);
        let (band, all) = (noise(&words, &input, 20_000.0, EVEN_HEAD), noise(&words, &input, 352_000.0, EVEN_HEAD));
        println!("{what}: {band:.1} dBFS to 20 kHz, {all:.1} in all");
        assert!(band < -207.0 && (all + 132.0).abs() < 0.3, "{what}: {band:.1}, {all:.1}");
    }
    let slope_5 = dsp_dither::design::Noise::new(dsp_dither::Mode::Slope5, 705_600);
    for khz in [1.0, 3.0, 5.0, 10.0, 15.0, 19.9, 22.0, 25.0, 30.0, 40.0, 50.0, 70.0, 100.0, 120.0, 140.0, 149.0] {
        let (ours, other) = (10.0 * noise_gain::<Even>(khz / 705.6).log10(), 10.0 * slope_5.density(khz * 1000.0).log10());
        assert!(ours < other + 0.1, "{khz} kHz: {ours} against {other}");
    }
    for khz in 150..=352 {
        assert!(10.0 * noise_gain::<Even>(khz as f64 / 705.6).log10() < 14.0);
    }
}

#[test]
fn up_to_150_khz_it_is_no_louder_than_slope_5() {
    let slope_5 = dsp_dither::design::Noise::new(dsp_dither::Mode::Slope5, 705_600);
    for khz in [0.5, 1.0, 3.0, 5.0, 10.0, 15.0, 19.9, 22.0, 25.0, 30.0, 40.0, 50.0, 70.0, 100.0, 120.0, 140.0, 149.0] {
        let (ours, other) = (10.0 * noise_gain::<Deep>(khz / 705.6).log10(), 10.0 * slope_5.density(khz * 1000.0).log10());
        println!("{khz} kHz: {ours:.1} dB, slope-5 {other:.1}");
        assert!(ours < other + 0.1, "{khz} kHz: {ours} against {other}");
    }
}

#[test]
fn hard_input_does_no_harm() {
    let step = |i: usize| if i / 3528 % 2 == 0 { 1.0 } else { -1.0 };
    let mut state = 7u64;
    let mut random = || { state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407); (state >> 11) as f64 / (1u64 << 52) as f64 - 1.0 };
    let n = 300_000;
    let mut inputs: Vec<Vec<f64>> = vec![(0..n).map(step).collect(), (0..n).map(|_| random()).collect(), (0..n).map(|i| 3.0 * step(i)).collect(), vec![1.0; n], vec![-1.0; n]];
    let broken = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, 5e-324, 0.5];
    inputs.push((0..n).map(|i| if i < n / 2 { broken[i % 6] } else { 0.5 * step(i) }).collect());
    for bits in [16, 20, 24, 32] {
        let top = (1u64 << (bits - 1)) as f64;
        for (k, input) in inputs.iter().enumerate() {
            let (mut q, mut words) = (Clear24::new(768_000, bits, 1, 1).unwrap(), vec![0; n]);
            q.process(input, &mut words);
            for (x, w) in input.iter().zip(&words) {
                let (x, w) = (if x.is_nan() { 0.0 } else { x.clamp(-1.0, 1.0) } * (top - 1.0 - HEAD), (*w >> (32 - bits)) as f64);
                assert!((w - x).abs() <= 21.0, "input {k}, {bits} bits: {} steps off", w - x);
            }
            let mut even = vec![0; n];
            Clear24Even::new(768_000, bits, 1, 1).unwrap().process(input, &mut even);
            for (x, w) in input.iter().zip(&even) {
                let x = if x.is_nan() { 0.0 } else { x.clamp(-1.0, 1.0) } * (top - 1.0 - EVEN_HEAD);
                assert!(((*w >> (32 - bits)) as f64 - x).abs() <= 12.5, "even, input {k}, {bits} bits");
            }
            assert!(words.iter().chain(&even).all(|w| *w as u32 & ((1u64 << (32 - bits)) - 1) as u32 == 0));
        }
    }
}

/// The same words from any block size, from the start after a reset, and on every machine (the sum is pinned).
#[test]
fn the_words_do_not_depend_on_blocks_or_machine() {
    let input: Vec<f64> = (0..100_000).map(|i| ((i as i64 * 7919 % 20_011) - 10_005) as f64 / 16_384.0).collect();
    let mut q = Clear24::new(705_600, 24, 1, 0).unwrap();
    let mut whole = vec![0; input.len()];
    q.process(&input, &mut whole);
    q.reset();
    let mut pieces = vec![0; input.len()];
    input.chunks(777).zip(pieces.chunks_mut(777)).for_each(|(x, y)| q.process(x, y));
    assert!(whole == pieces);
    let mut other = vec![0; input.len()];
    Clear24::new(705_600, 24, 1, 1).unwrap().process(&input, &mut other);
    assert!(whole != other, "each channel has its own dither");
    // SOURCE: common | FNV-1a
    let sum = whole.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, w| (h ^ *w as u32 as u64).wrapping_mul(0x100_0000_01b3));
    assert_eq!(sum, PINNED, "the words changed: {sum:#x}");
}
const PINNED: u64 = 0x2914_4194_b89c_71a5;

#[test]
fn both_are_offered_where_they_work() {
    let mut r = Registry::new();
    dsp_clear::register(&mut r, &(Arc::new(dsp_convolver::resamplers) as dsp_api::registry::Convolver));
    for rate_hz in [352_800, 384_000, 705_600, 768_000] {
        for name in ["clear-24", "clear-24-even"] {
            let made = r.quantiser(name).unwrap()(&Setup { rate_hz, bits: 24, channels: 2 });
            assert_eq!(made.is_some(), rate_hz >= 705_600);
            assert_eq!(r.about(Kind::Quantiser, name).unwrap().offers.as_ref().unwrap()(rate_hz, rate_hz), made.is_some());
        }
    }
    assert!(Clear24::new(705_600, 15, 1, 0).is_none() && Clear24::new(705_600, 33, 1, 0).is_none());
    assert_eq!(r.filter("clear").unwrap()(44_100, 705_600, 2).unwrap().len(), 2);
    assert_eq!(r.filter("clear-hires").unwrap()(88_200, 705_600, 2).unwrap().len(), 2);
}
