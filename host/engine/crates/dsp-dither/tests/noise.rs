// SPDX-License-Identifier: MIT
//! The noise: its spectrum against the prediction, its level against the published measurements, and what a quiet input does.

use dsp_dither::design::{Noise, error_filter, shelf};
use dsp_dither::{Mode, quantiser};
use rustfft::{FftPlanner, num_complex::Complex};

const RATES: [u32; 12] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000, 705_600, 768_000, 1_411_200, 1_536_000];
const SHAPERS: [Mode; 10] = [
    Mode::Shelf1, Mode::Peak1, Mode::Slope4, Mode::Fir4, Mode::Shelf5, Mode::Deep5, Mode::Shelf9, Mode::Deep9, Mode::Slope15, Mode::Slope5,
];

/// Output minus input, in steps of a 20-bit word.
fn error(mode: Mode, rate: u32, input: impl Fn(usize) -> f64, len: usize) -> Vec<f64> {
    let x: Vec<f64> = (0..len).map(input).collect();
    let mut words = vec![0; len];
    quantiser(mode, rate, 20, 11, 0).unwrap().process(&x, &mut words);
    x.iter().zip(&words).map(|(x, &w)| w as f64 / 4096.0 - x * 524_288.0).collect()
}

/// Averaged power spectrum, scaled so that white noise of variance 1/4 reads 1.
fn spectrum(signal: &[f64], size: usize) -> Vec<f64> {
    let fft = FftPlanner::new().plan_fft_forward(size);
    // SOURCE: common | Blackman-Harris window, 4 terms, side lobes at -92 dB
    let window: Vec<f64> = (0..size)
        .map(|n| {
            let a = std::f64::consts::TAU * n as f64 / size as f64;
            0.35875 - 0.48829 * a.cos() + 0.14128 * (2.0 * a).cos() - 0.01168 * (3.0 * a).cos()
        })
        .collect();
    let norm = window.iter().map(|w| w * w).sum::<f64>() / 4.0;
    let mut total = vec![0.0; size / 2];
    let mut count = 0.0;
    for start in (0..signal.len() + 1 - size).step_by(size / 2) {
        let mut block: Vec<Complex<f64>> = signal[start..start + size].iter().zip(&window).map(|(s, w)| Complex::new(s * w, 0.0)).collect();
        fft.process(&mut block);
        total.iter_mut().zip(&block).for_each(|(t, b)| *t += b.norm_sqr());
        count += 1.0;
    }
    total.iter().map(|t| t / norm / count).collect()
}

fn db(power: f64) -> f64 {
    10.0 * power.log10()
}

fn tone(n: usize) -> f64 {
    0.5 * (n as f64 * 0.0911).sin()
}

#[test]
fn spectrum_is_as_predicted() {
    const SIZE: usize = 4096;
    for (mode, rate) in [
        (Mode::Tri, 44_100), (Mode::Bell, 96_000), (Mode::Tilt, 88_200), (Mode::Shelf1, 192_000), (Mode::Slope4, 88_200),
        (Mode::Slope4, 352_800), (Mode::Shelf5, 352_800), (Mode::Shelf9, 88_200), (Mode::Shelf9, 176_400), (Mode::Slope15, 705_600),
        (Mode::Gaussian, 96_000), (Mode::Peak1, 176_400), (Mode::Fir4, 88_200), (Mode::Deep5, 352_800), (Mode::Deep9, 176_400), (Mode::Slope5, 705_600),
    ] {
        let noise = Noise::new(mode, rate);
        for measured in [spectrum(&error(mode, rate, |_| 0.0, 1 << 20), SIZE), spectrum(&error(mode, rate, tone, 1 << 20), SIZE)] {
            // 32 bands; in each the mean power, so that the zeros do not dominate
            for band in 0..32 {
                let bins = band * 64 + 4..(band + 1) * 64;
                let count = bins.len() as f64;
                let found = bins.clone().map(|k| measured[k]).sum::<f64>() / count;
                let expected = bins.map(|k| noise.density(k as f64 / SIZE as f64 * rate as f64)).sum::<f64>() / count;
                assert!((db(found) - db(expected)).abs() < 0.35, "{mode:?} {rate} band {band}: {:.2} against {:.2}", db(found), db(expected));
            }
        }
    }
}

/// In-band noise relative to TPDF, no worse than the published curves at the rates advised for each shaper.
/// Where they come from: docs/dsp/dither-notes.md "Beside the published curves".
#[test]
fn beats_the_published_curves() {
    for (mode, rate, published) in [
        (Mode::Slope4, 88_200, -4.9),     // NS4, Archimago 2019
        (Mode::Slope4, 192_000, -6.3),    // NS4, Archimago 2022
        (Mode::Shelf5, 352_800, -9.1),    // NS5, Archimago 2019
        (Mode::Shelf9, 192_000, 3.8),     // NS9, Archimago 2022
        (Mode::Shelf9, 352_800, -12.4),   // NS9, Archimago 2019
        (Mode::Slope15, 705_600, -48.1),  // the published curve, GoldenSound 2022 to 2024
        (Mode::Slope15, 352_800, -29.7),  // the same curve at half the rate
        (Mode::Fir4, 88_200, -4.9),
        (Mode::Deep5, 352_800, -9.1),
        (Mode::Deep9, 192_000, 3.8),
    ] {
        const SIZE: usize = 8192;
        let measured = spectrum(&error(mode, rate, tone, 1 << 21), SIZE);
        let last = (20_000.0 / rate as f64 * SIZE as f64) as usize;
        // the first bins hold what the window leaks from the edge of DC; skip them
        let found = db(measured[4..last].iter().sum::<f64>() / (last - 4) as f64);
        assert!(found < published, "{mode:?} at {rate}: {found:.1} dB, published {published:.1}");
    }
}

/// 65 seconds at 768 kHz of a full-scale sine: nothing builds up.
#[test]
fn long_run_does_not_drift() {
    const BLOCK: usize = 100_000;
    let x: Vec<f64> = (0..BLOCK).map(|n| (n as f64 * std::f64::consts::TAU / 1000.0).sin() * 0.9999).collect();
    let mut words = vec![0; BLOCK];
    let mut q = quantiser(Mode::Slope15, 768_000, 20, 0, 0).unwrap();
    let mut powers = Vec::new();
    for _ in 0..500 {
        q.process(&x, &mut words);
        powers.push(x.iter().zip(&words).map(|(x, &w)| (w as f64 / 4096.0 - x * 524_288.0).powi(2)).sum::<f64>() / BLOCK as f64);
    }
    let mean = |p: &[f64]| p.iter().sum::<f64>() / p.len() as f64;
    assert!((mean(&powers[..50]) / mean(&powers[450..]) - 1.0).abs() < 0.01);
}

#[test]
fn every_filter_is_stable_and_minimum_phase() {
    for mode in SHAPERS {
        for rate in RATES.into_iter().filter(|r| *r >= mode.lowest_rate()) {
            let filter = error_filter(mode, rate);
            for s in &filter {
                // SOURCE: common | the stability triangle of a second-order section
                assert!(s.a[1] < 0.9999 && s.a[0].abs() < 1.0 + s.a[1], "{mode:?} {rate}: {s:?}");
                assert!(s.b[1].abs() <= 1.0 && s.b[0].abs() <= 1.0 + s.b[1], "{mode:?} {rate}: a zero outside the unit circle");
            }
            // the sum of |h| bounds the output error: 1.5 steps times this
            let mut memory = vec![[0.0; 2]; filter.len()];
            let mut sum = 0.0;
            for n in 0..100_000 {
                let mut v = if n == 0 { 1.0 } else { 0.0 };
                for (s, m) in filter.iter().zip(&mut memory) {
                    let out: f64 = v + m[0];
                    *m = [s.b[0] * v - s.a[0] * out + m[1], s.b[1] * v - s.a[1] * out];
                    v = out;
                }
                sum += v.abs();
            }
            assert!(sum < 11.0, "{mode:?} {rate}: {sum}");
        }
    }
}

#[test]
fn design_repeats_bit_for_bit_and_meets_its_gain() {
    for order in 1..=15 {
        for gain in [1.05, 2.0, 3.0] {
            let filter = shelf(order, 0.03, gain);
            assert_eq!(filter, shelf(order, 0.03, gain));
            let at_nyquist: f64 = filter.iter().map(|s| s.power(0.5)).product();
            assert!((at_nyquist.sqrt() / gain - 1.0).abs() < 1e-12);
        }
    }
}

/// With proper dither the mean output equals the input, however small, and the noise power does not depend on it.
#[test]
fn dither_is_exact_at_every_input_level() {
    const LEN: usize = 400_000;
    for (mode, power) in [(Mode::Tri, 0.25), (Mode::Bell, 1.0 / 3.0), (Mode::Tilt, 0.25), (Mode::Gaussian, 0.65 * 0.65 + 1.0 / 12.0)] {
        for offset in [0.0, 0.1, 0.25, 0.5, 0.77] {
            let e = error(mode, 96_000, |_| (3.0 + offset) / 524_288.0, LEN);
            let mean = e.iter().sum::<f64>() / LEN as f64;
            let square = e.iter().map(|e| e * e).sum::<f64>() / LEN as f64;
            assert!(mean.abs() < 0.004, "{mode:?} {offset}: mean {mean}"); // 4 sigma
            assert!((square / power - 1.0).abs() < 0.01, "{mode:?} {offset}: power {square}");
        }
    }
}

/// Constant inputs are the classic trigger of idle tones: no line may stand out of the noise.
#[test]
fn no_idle_tones() {
    const SIZE: usize = 4096;
    for (mode, rate) in [(Mode::Tri, 44_100), (Mode::Shelf1, 192_000), (Mode::Slope4, 88_200), (Mode::Shelf5, 352_800), (Mode::Shelf9, 176_400), (Mode::Slope15, 705_600),
        (Mode::Peak1, 176_400), (Mode::Fir4, 88_200), (Mode::Deep5, 352_800), (Mode::Deep9, 176_400), (Mode::Slope5, 705_600)] {
        let noise = Noise::new(mode, rate);
        for steps in [0.0, 1.0 / 256.0, 0.5, 1.0 / 3.0] {
            let measured = spectrum(&error(mode, rate, |_| steps / 524_288.0, 1 << 20), SIZE);
            for (k, &power) in measured.iter().enumerate().skip(4) {
                let around = |d: f64| noise.density((k as f64 + d) / SIZE as f64 * rate as f64);
                let expected = (-3..=3).map(|d| around(d as f64)).fold(0.0, f64::max).max(1e-8); // the zeros are narrower than a bin
                assert!(db(power / expected) < 2.0, "{mode:?} at {steps} step: {:.1} dB above its noise in bin {k}", db(power / expected));
            }
        }
    }
}

/// `slope-5` against the 13 published readings of the shaper it copies in shape (GoldenSound, head-fi post 17974612, 2024; +-2 dB).
#[test]
fn slope_5_follows_the_published_curve() {
    let noise = Noise::new(Mode::Slope5, 705_600);
    let khz = [22.0, 30.0, 44.1, 60.0, 88.2, 100.0, 120.0, 145.0, 176.0, 200.0, 250.0, 300.0, 345.0];
    let published = [-35.7, -28.6, -18.0, -11.1, -1.1, 3.0, 9.7, 16.3, 13.2, 10.8, 9.0, 8.1, 7.4];
    for (k, level) in khz.into_iter().zip(published) {
        assert!((db(noise.density(k * 1e3)) - level).abs() < 1.1, "{k} kHz");
    }
}
