// SPDX-License-Identifier: MIT
//! The noise: its spectrum against the prediction, its level against the published measurements, and what a quiet input does.

use dsp_dither::design::{Noise, error_filter, shelf};
use dsp_dither::{Mode, quantiser};
use rustfft::{Fft, FftDirection, algorithm::Radix4, num_complex::Complex};

const RATES: [u32; 12] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000, 705_600, 768_000, 1_411_200, 1_536_000];
const SHAPERS: [Mode; 14] = [
    Mode::Shelf1, Mode::Peak1, Mode::Slope4, Mode::Fir4, Mode::Shelf5, Mode::Deep5, Mode::Shelf9, Mode::Deep9, Mode::Slope15, Mode::Slope5,
    Mode::Rise1, Mode::Tilt4, Mode::Step5, Mode::Step9,
];
/// No distortion, but noise that moves with the signal; their prediction holds for a busy one.
const MOVING: [Mode; 5] = [Mode::Rect, Mode::WideRect, Mode::NarrowBell, Mode::Treble, Mode::Rise1];

/// Output minus input, in steps of a 20-bit word.
fn error(mode: Mode, rate: u32, input: impl Fn(usize) -> f64, len: usize) -> Vec<f64> {
    let x: Vec<f64> = (0..len).map(input).collect();
    let mut words = vec![0; len];
    quantiser(mode, rate, 20, 11, 0).unwrap().process(&x, &mut words);
    x.iter().zip(&words).map(|(x, &w)| w as f64 / 4096.0 - x * 524_288.0).collect()
}

/// Averaged power spectrum, scaled so that white noise of variance 1/4 reads 1.
fn spectrum(signal: &[f64], size: usize) -> Vec<f64> {
    // SOURCE: common | radix-4 FFT. Both test lengths are powers of two, so avoid compiling every planner backend.
    let fft = Radix4::<f64>::new(size, FftDirection::Forward);
    let mut scratch = vec![Complex::default(); fft.get_inplace_scratch_len()];
    let mut block = vec![Complex::default(); size];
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
        for ((bin, sample), w) in block.iter_mut().zip(&signal[start..]).zip(&window) {
            *bin = Complex::new(sample * w, 0.0);
        }
        fft.process_with_scratch(&mut block, &mut scratch);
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
        (Mode::Tilt4, 88_200), (Mode::Step5, 352_800), (Mode::Step9, 192_000),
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
            // SOURCE: common | convolution bound before clipping, sum of |h| times the maximum local error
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
    // the others keep the first promise only
    for mode in MOVING {
        for offset in [0.0, 0.1, 0.25, 0.5, 0.77] {
            let e = error(mode, 96_000, |_| (3.0 + offset) / 524_288.0, LEN);
            let mean = e.iter().sum::<f64>() / LEN as f64;
            assert!(mean.abs() < 0.004, "{mode:?} {offset}: mean {mean}");
        }
    }
}

/// Constant inputs are the classic trigger of idle tones: no line may stand out of the noise.
#[test]
fn no_idle_tones() {
    const SIZE: usize = 4096;
    for (mode, rate) in [(Mode::Tri, 44_100), (Mode::Shelf1, 192_000), (Mode::Slope4, 88_200), (Mode::Shelf5, 352_800), (Mode::Shelf9, 176_400), (Mode::Slope15, 705_600),
        (Mode::Peak1, 176_400), (Mode::Fir4, 88_200), (Mode::Deep5, 352_800), (Mode::Deep9, 176_400), (Mode::Slope5, 705_600),
        (Mode::Tilt4, 88_200), (Mode::Step5, 352_800), (Mode::Step9, 192_000)] {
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

/// Every option made to follow published curves, against our readings of them (design/published.csv; design/published.py says where they
/// are from): rms difference in dB. In the plot of 2022 the player was silent, in those of 2019 a tone played.
#[test]
fn followers_keep_to_the_published_curves() {
    for (mode, public, plot, rate, limit) in [
        (Mode::WideRect, "RPDF", "2019-88", 88_200, 0.5), (Mode::WideRect, "RPDF", "2022", 192_000, 0.2),
        (Mode::NarrowBell, "Gauss1", "2019-88", 88_200, 0.8), (Mode::NarrowBell, "Gauss1", "2022", 192_000, 0.4),
        (Mode::Treble, "shaped", "2019-88", 88_200, 1.2), (Mode::Treble, "shaped", "2022", 192_000, 0.9),
        (Mode::Rise1, "NS1", "2019-88", 88_200, 1.0),
        (Mode::Tilt4, "NS4", "2019-88", 88_200, 0.6), (Mode::Tilt4, "NS4", "2022", 192_000, 0.3),
        (Mode::Step5, "NS5", "2019-88", 88_200, 0.9), (Mode::Step5, "NS5", "2019-352", 352_800, 0.6), (Mode::Step5, "NS5", "2022", 192_000, 0.4),
        (Mode::Step9, "NS9", "2019-88", 88_200, 1.4), (Mode::Step9, "NS9", "2019-352", 352_800, 0.6), (Mode::Step9, "NS9", "2022", 192_000, 0.4),
        (Mode::Slope5, "LNS15", "2022", 192_000, 0.3), (Mode::Slope5, "LNS15", "2024", 705_600, 0.6),
    ] {
        const SIZE: usize = 4096;
        let level = if plot == "2022" { 0.0 } else { 1.0 };
        let measured = spectrum(&error(mode, rate, |n| level * tone(n), 1 << 21), SIZE);
        let (mut sum, mut count) = (0.0, 0.0);
        for line in include_str!("../design/published.csv").lines() {
            let f: Vec<&str> = line.split(',').collect();
            if (f[0], f[1]) != (plot, public) { continue }
            let (khz, published): (f64, f64) = (f[2].parse().unwrap(), f[3].parse().unwrap());
            // what the publisher's own DAC and ADC add, as in design/published.py
            let chain = match plot { "2019-88" => 10f64.powf((-19.3 + (khz - 20.0).max(0.0) * 0.22) / 10.0), "2019-352" => 0.05, _ => 0.0 };
            let bin = (khz * 1e3 / rate as f64 * SIZE as f64) as usize;
            let found = measured[bin - 3..=bin + 3].iter().sum::<f64>() / 7.0;
            sum += (db(found + chain) - published).powi(2);
            count += 1.0;
        }
        let rms = f64::sqrt(sum / count);
        assert!(rms < limit, "{mode:?} against {public}, {plot}: {rms:.2} dB");
    }
}

/// `rise-1` at the two ends of the 2019 plot of NS1, relative to triangular dither: quiet below, a steep peak at the top.
// SOURCE: public | Archimago, HQPlayer 3.25 measurements, 2019, 16-bit plots http://archimago.blogspot.com/2019/02/measurements-look-at-hqplayer-325.html
#[test]
fn rise_1_keeps_its_ultrasonic_peak() {
    for (khz, expected) in [(2.0, -8.5), (42.0, 13.6)] {
        let level = db(Noise::new(Mode::Rise1, 88_200).density(khz * 1000.0));
        assert!((level - expected).abs() < 1.0, "{khz} kHz: {level}");
    }
}

// SOURCE: own | docs/dsp/dither-notes.md "Dither levels" and "Alternating dither". Test both limiting input distributions.
#[test]
fn variable_dithers_match_busy_and_idle_floors() {
    const SIZE: usize = 4096;
    for mode in [Mode::WideRect, Mode::NarrowBell, Mode::Treble, Mode::Rise1] {
        let noise = Noise::new(mode, 192_000);
        let mut random = dsp_dither::dither::Xoshiro::new(19, 7);
        let x: Vec<_> = (0..1 << 20).map(|_| random.next() as i64 as f64 * 2f64.powi(-64)).collect();
        let busy = spectrum(&error(mode, 192_000, |i| x[i], x.len()), SIZE);
        let idle = spectrum(&error(mode, 192_000, |_| 0.0, x.len()), SIZE);
        for band in 0..16 {
            let bins = band * 128..(band + 1) * 128;
            let mean = |p: &[f64]| p[bins.clone()].iter().sum::<f64>() / bins.len() as f64;
            let predicted = bins.clone().map(|k| noise.density(k as f64 * 192_000.0 / SIZE as f64)).sum::<f64>() / bins.len() as f64;
            assert!(db(mean(&busy) / predicted).abs() < 0.25, "{mode:?} {band}");
            let quiet = match mode {
                Mode::WideRect => 2.0,
                Mode::NarrowBell => 10f64.powf(-2.76 / 10.0), // design/published.py part 1
                Mode::Treble => 0.09 * (3.0 * predicted - 1.0) / (1.0 + 0.09f64.powi(2)),
                Mode::Rise1 => {
                    assert_eq!(mean(&idle), 0.0);
                    continue;
                }
                _ => unreachable!(),
            };
            assert!(db(mean(&idle) / quiet).abs() < 0.35, "{mode:?} {band}");
        }
    }
}

// SOURCE: own | docs/dsp/dither-notes.md "Clipped crests". One extra bit at half gain gives the same unrestricted words.
#[test]
fn clipped_crests_have_less_audio_band_error() {
    const RATE: u32 = 705_600;
    const SIZE: usize = 8192;
    let x: Vec<_> = (0..1 << 18).map(|i| (i as f64 * std::f64::consts::TAU * 997.0 / RATE as f64).sin()).collect();
    let half: Vec<_> = x.iter().map(|v| 0.5 * v).collect();
    for mode in [Mode::Shelf9, Mode::Slope15, Mode::Slope5] {
        let in_band = |input: &[f64], bits: u32| {
            let mut words = vec![0; x.len()];
            quantiser(mode, RATE, bits, 1, 0).unwrap().process(input, &mut words);
            let e: Vec<_> = x.iter().zip(words).map(|(v, w)| (w >> (32 - bits)).clamp(-32768, 32767) as f64 - 32768.0 * v).collect();
            spectrum(&e, SIZE)[..SIZE * 20_000 / RATE as usize].iter().sum::<f64>()
        };
        let change = db(in_band(&x, 16) / in_band(&half, 17));
        assert!(change < -10.0, "{mode:?} {change}");
    }
}
