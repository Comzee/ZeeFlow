// SPDX-License-Identifier: MIT
//! The noise of the running code: its size and shape, the same for any music, no tones, and less than the shapers it stands beside.

use dsp_api::Quantiser;
use dsp_clear::Clear24Even;
use dsp_dither::{Mode, design::Section};
use dsp_ladder::{Kind, LIFT, lift, quantiser, shapes::SHAPES};
use rustfft::{FftPlanner, num_complex::Complex};
use std::f64::consts::TAU;

/// What the words add to the music, in steps; the mean and the tone's own line are taken off.
fn noise(q: &mut dyn Quantiser, x: &[f64], skip: usize) -> Vec<f64> {
    let mut words = vec![0; x.len()];
    q.process(x, &mut words);
    let (steps, x) = (2f64.powi(q.bits() as i32 - 1), &x[skip..]);
    let mut e: Vec<f64> = words[skip..].iter().zip(x).map(|(w, x)| *w as f64 / 2f64.powi(32 - q.bits() as i32) - x * steps).collect();
    // Weighed with a window: at a hard edge the loud ultrasonic noise leaks into the fit, 1e-5 steps, which is more than the noise at 1 kHz.
    let window: Vec<f64> = (0..x.len()).map(|n| (std::f64::consts::PI * (n as f64 + 0.5) / x.len() as f64).sin().powi(6)).collect();
    let mean = |v: &dyn Fn(usize) -> f64| window.iter().enumerate().map(|(n, w)| w * v(n)).sum::<f64>() / window.iter().sum::<f64>();
    let (of_e, of_x) = (mean(&|n| e[n]), mean(&|n| x[n]));
    let own = mean(&|n| (x[n] - of_x).powi(2));
    let part = if own > 1e-20 { mean(&|n| (e[n] - of_e) * (x[n] - of_x)) / own } else { 0.0 };
    e.iter_mut().zip(x).for_each(|(e, x)| *e -= of_e + part * (x - of_x));
    e
}

fn power(e: &[f64]) -> f64 {
    e.iter().map(|e| e * e).sum::<f64>() / e.len() as f64
}

fn db(p: f64) -> f64 {
    10.0 * p.log10()
}

const FFT: usize = 1 << 14;

/// Mean power of each line of a spectrum; all lines together make the power of the signal.
// SOURCE: common | Welch's method; a Hann window squared leaks less than -170 dB beyond a few lines
fn spectrum(e: &[f64]) -> Vec<f64> {
    let window: Vec<f64> = (0..FFT).map(|n| (std::f64::consts::PI * n as f64 / FFT as f64).sin().powi(6)).collect();
    let size: f64 = window.iter().map(|w| w * w).sum();
    let fft = FftPlanner::new().plan_fft_forward(FFT);
    let (mut sum, mut count) = (vec![0.0; FFT / 2 + 1], 0.0);
    for block in e.windows(FFT).step_by(FFT / 2) {
        let mut line: Vec<_> = block.iter().zip(&window).map(|(e, w)| Complex::new(e * w, 0.0)).collect();
        fft.process(&mut line);
        for (k, s) in sum.iter_mut().enumerate() {
            *s += line[k].norm_sqr() * if k == 0 || k == FFT / 2 { 1.0 } else { 2.0 };
        }
        count += 1.0;
    }
    sum.iter().map(|s| s / count / size / FFT as f64).collect()
}

fn band(lines: &[f64], rate: u32, from: f64, to: f64) -> f64 {
    let hz = rate as f64 / FFT as f64;
    lines.iter().enumerate().filter(|(k, _)| (from..to).contains(&(*k as f64 * hz))).map(|(_, p)| p).sum()
}

fn tone(rate: u32, level_db: f64, hz: f64, n: usize) -> Vec<f64> {
    (0..n).map(|n| 10f64.powf(level_db / 20.0) * (TAU * hz * n as f64 / rate as f64).sin()).collect()
}

/// What the formula says: 1/6 step^2 at every frequency and what the second dither adds, times the filter.
#[test]
fn the_noise_is_the_filter_times_one_sixth() {
    for s in &SHAPES {
        let x = tone(s.rate_hz, -20.0, 997.0, 400_000 + s.rate_hz as usize / 5);
        let e = noise(quantiser(Kind::Lifted, s.rate_hz, 20, 1, 0).unwrap().as_mut(), &x, s.rate_hz as usize / 5);
        let lines = spectrum(&e);
        let second: f64 = if s.rate_hz < 100_000 { 0.25 } else { 0.0625 };
        let dither = 1.0 / 6.0 + second.powi(2) / 12.0;
        let filter = |f: f64| s.b.iter().zip(&s.a).map(|(b, a)| Section { b: *b, a: *a }.power(f)).product::<f64>();
        let hz = s.rate_hz as f64;
        for (from, to) in [(500.0, 5e3), (5e3, 1e4), (1e4, 2e4), (2e4, 0.25 * hz), (0.25 * hz, 0.4 * hz), (0.4 * hz, 0.5 * hz)] {
            if to <= from {
                continue;
            }
            let steps = 400;
            let want = (0..steps).map(|i| filter((from + (to - from) * (i as f64 + 0.5) / steps as f64) / hz)).sum::<f64>() / steps as f64 * dither * (to - from) / (hz / 2.0);
            let got = band(&lines, s.rate_hz, from, to);
            let few = (4.0 * (to - from) / hz * e.len() as f64).sqrt();               // the fewer lines, the more it scatters
            assert!((db(got) - db(want)).abs() < 0.3 + 26.0 / few, "{} Hz, {from:.0} to {to:.0}: {:.2} dB, not {:.2}", s.rate_hz, db(got), db(want));
        }
    }
}

/// Rounding with one step of even dither has the right mean for any input. Its power depends on the place between two words; the loop's
/// memory and the second dither hide that place. Constants at, near and between whole steps, tones from silence to full scale.
#[test]
fn the_noise_does_not_follow_the_music() {
    for kind in [Kind::Quiet, Kind::Lifted] {
        for s in &SHAPES {
            let (skip, n) = (s.rate_hz as usize / 5, 200_000);
            let mut gain = 0.0; // power of the filter
            let mut m = [[0.0; 2]; 4];
            for i in 0..20_000 {
                let mut v = if i == 0 { 1.0 } else { 0.0 };
                for ((b, a), m) in s.b.iter().zip(&s.a).zip(&mut m) {
                    let out = v + m[0];
                    (m[0], m[1], v) = (b[0] * v - a[0] * out + m[1], b[1] * v - a[1] * out, out);
                }
                gain += v * v;
            }
            let want = db(gain / 6.0);
            // Where a whole step lies: a constant that comes out as itself shows the scale and the lift.
            let mean = |c: f64| {
                let mut words = vec![0; skip + n];
                quantiser(kind, s.rate_hz, 16, 1, 0).unwrap().process(&vec![c; skip + n], &mut words);
                words[skip..].iter().map(|w| (w >> 16) as f64).sum::<f64>() / n as f64
            };
            let scale = ((mean(0.5) - mean(-0.5)) * 1.0).round();
            let place = ((mean(0.25) + mean(-0.25)) / 2.0).floor() + 0.381_966_011_250_105;
            let (mut low, mut high) = (f64::MAX, f64::MIN);
            for i in 0..11 {
                let x: Vec<f64> = match i {
                    0..8 => vec![(100.0 + [0.0, 0.001, 0.003, 0.01, 0.03, 0.1, 0.25, 0.5][i] - place) / scale; skip + n],
                    _ => tone(s.rate_hz, [-90.0, -40.0, 0.0][i - 8], 997.0, skip + n),
                };
                let p = db(power(&noise(quantiser(kind, s.rate_hz, 16, 1, 0).unwrap().as_mut(), &x, skip))) - want;
                (low, high) = (low.min(p), high.max(p));
            }
            println!("{kind:?} {}: {want:.2} dB, {low:+.2} to {high:+.2} dB", s.rate_hz);
            let room = if s.rate_hz < 50_000 { 0.8 } else { 0.25 };
            assert!(low > -room && high < 0.25, "{kind:?} {}: the noise moves from {low:.2} to {high:.2} dB", s.rate_hz);
        }
    }
}

/// A tone far under one step comes through at its own level, with no line beside it.
#[test]
fn a_tone_under_one_step_is_kept_and_nothing_is_added() {
    for s in SHAPES.iter().filter(|s| s.rate_hz <= 768_000) {
        let n = 1 << 19;
        let k = (1000.0 * n as f64 / s.rate_hz as f64).round();
        let skip = s.rate_hz as usize / 5;
        let step = 0.3 / 32768.0;
        let x: Vec<f64> = (0..n + skip).map(|i| step * (TAU * k * i as f64 / n as f64).sin()).collect();
        let mut words = vec![0; x.len()];
        quantiser(Kind::Lifted, s.rate_hz, 16, 3, 0).unwrap().process(&x, &mut words);
        let line = |j: f64| {
            let (mut re, mut im) = (0.0, 0.0);
            for (i, w) in words[skip..].iter().enumerate() {
                let (sin, cos) = (TAU * ((k * j * (i + skip) as f64) % n as f64) / n as f64).sin_cos();
                re += (*w >> 16) as f64 * sin;
                im += (*w >> 16) as f64 * cos;
            }
            (re.hypot(im) * 2.0 / n as f64, re)
        };
        // One line of the noise is about sqrt(4 x 1/6 x filter / n): 0.002 steps where the filter is 1.
        assert!((line(1.0).0 - 0.3).abs() < 0.008, "{}: {} steps, not 0.3", s.rate_hz, line(1.0).0);
        for j in [2.0, 3.0, 5.0] {
            assert!(line(j).0 < 0.008, "{}: harmonic {j}: {}", s.rate_hz, line(j).0);
        }
    }
}

/// A pause of the music that is not digital silence: a small constant. Every line of the spectrum is the filter's, and none stands out.
#[test]
fn a_constant_makes_no_tone() {
    for s in &SHAPES {
        for c in [2e-9, 1.0 / 3.0 / 32768.0, 0.1] {
            let skip = s.rate_hz as usize / 5;
            let e = noise(quantiser(Kind::Lifted, s.rate_hz, 16, 1, 0).unwrap().as_mut(), &vec![c; skip + 500_000], skip);
            let lines = spectrum(&e);
            let want: Vec<f64> = (0..lines.len()).map(|k| {
                let f = k as f64 / FFT as f64;
                s.b.iter().zip(&s.a).map(|(b, a)| Section { b: *b, a: *a }.power(f)).product::<f64>() / 6.0 / (FFT / 2) as f64
            }).collect();
            // Each line is a mean of 60 looks, half of them overlapping: 0.6 dB of spread. The window blurs over five lines on each side.
            let stands = (12..lines.len() - 12).map(|k| lines[k] / want[k - 5..=k + 5].iter().fold(0.0, |a: f64, b| a.max(*b))).fold(0.0, f64::max);
            assert!(db(stands) < 3.5, "{} Hz, {c}: a line {:.1} dB over the noise", s.rate_hz, db(stands));
        }
    }
}

/// Threshold of hearing in dB SPL.
// SOURCE: public | ISO 389-7:2005, Table 1, as printed in docs/research/dsp/05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md
fn threshold(hz: f64) -> f64 {
    const T: [(f64, f64); 17] = [(20.0, 78.5), (50.0, 44.0), (100.0, 26.5), (200.0, 14.4), (500.0, 4.4), (1e3, 2.4), (2e3, -1.3), (3e3, -5.8), (4e3, -5.4), (6e3, 4.3), (8e3, 12.6),
        (1e4, 13.9), (12.5e3, 12.3), (14e3, 18.4), (16e3, 40.2), (18e3, 73.2), (2e4, 90.0)];
    let hz = hz.clamp(20.0, 2e4);
    let i = T.iter().rposition(|t| t.0 <= hz).unwrap().min(T.len() - 2);
    T[i].1 + (T[i + 1].1 - T[i].1) * (hz / T[i].0).ln() / (T[i + 1].0 / T[i].0).ln()
}

/// Full scale in dB SPL up to which every hearing band from 200 Hz to 17 kHz of the noise of 16-bit words is under the threshold.
fn silent_to(lines: &[f64], rate: u32) -> f64 {
    (0..90).map(|i| 200.0 * 85f64.powf(i as f64 / 89.0)).map(|c| {
        let half = (24.7 * (4.37 * c / 1000.0 + 1.0) / 2.0).max(rate as f64 / FFT as f64);
        let width = 2.0 * half / (24.7 * (4.37 * c / 1000.0 + 1.0));
        threshold(c) - db(band(lines, rate, c - half, c + half) / width * 2f64.powi(-30) * 2.0)
    }).fold(f64::MAX, f64::min)
}

/// The promise of the page: less noise to the ear and less in all than what stood there, at every rate, with silence and with music.
#[test]
fn it_beats_the_shapers_it_stands_beside() {
    for (rate, old, at_least) in [(44_100, "slope-4", 9.0), (48_000, "slope-4", 9.0), (88_200, "slope-4", 9.0), (96_000, "slope-4", 9.0), (176_400, "shelf-9", 12.0), (192_000, "shelf-9", 12.0),
        (352_800, "shelf-5", 10.0), (384_000, "shelf-5", 10.0), (705_600, "slope-15", 12.0), (768_000, "slope-15", 12.0), (705_600, "clear-24-even", 1.0), (768_000, "clear-24-even", 0.0)] {
        let skip = rate as usize / 5;
        let x = tone(rate, -60.0, 997.0, skip + 600_000);
        let mut before: Box<dyn Quantiser> = if old == "clear-24-even" { Box::new(Clear24Even::new(rate, 16, 1, 0).unwrap()) } else { dsp_dither::quantiser(Mode::from_name(old).unwrap(), rate, 16, 1, 0).unwrap() };
        let e = [noise(before.as_mut(), &x, skip), noise(quantiser(Kind::Lifted, rate, 16, 1, 0).unwrap().as_mut(), &x, skip)];
        let lines = e.each_ref().map(|e| spectrum(e));
        let ear = lines.each_ref().map(|l| silent_to(l, rate));
        let all = e.each_ref().map(|e| db(power(e)));
        let ultra = lines.each_ref().map(|l| db(band(l, rate, 2e4, 1e5)));
        println!("{rate} {old}: silent to {:.1} dB SPL, now {:.1}; in all {:.1}, now {:.1}; 20 to 100 kHz {:.1}, now {:.1}", ear[0], ear[1], all[0], all[1], ultra[0], ultra[1]);
        assert!(ear[1] > ear[0] + at_least, "{rate} {old}: to the ear");
        assert!(all[1] < all[0] - 1.3, "{rate} {old}: in all");
        assert!(ultra[1] < ultra[0] - 0.7, "{rate} {old}: 20 to 100 kHz");
    }
}

/// A ladder with a wrong half-scale switch and nothing else: the plainest reason for the lift.
#[test]
fn quiet_music_no_longer_crosses_the_half_scale_switch() {
    for s in &SHAPES {
        for bits in [16, 18, 20] {
            let x = tone(s.rate_hz, -60.0, 997.0, s.rate_hz as usize / 2);
            let turns = |kind| {
                let mut words = vec![0; x.len()];
                quantiser(kind, s.rate_hz, bits, 1, 0).unwrap().process(&x, &mut words);
                words[s.rate_hz as usize / 10..].windows(2).filter(|w| (w[0] < 0) != (w[1] < 0)).count()
            };
            assert!(turns(Kind::Quiet) > 400, "a tone crosses the middle twice in each wave");
            assert_eq!(turns(Kind::Lifted), 0, "{} Hz, {bits} bits", s.rate_hz);
        }
    }
    assert!((20.0 * LIFT.log10() + 57.7).abs() < 0.01);
    assert_eq!([16, 20, 21, 24].map(lift), [LIFT, LIFT, LIFT / 2.0, LIFT / 2.0]);
}

/// The words themselves, so that a change of the code cannot pass unseen. The same on every machine: only + - * / and rounding.
#[test]
fn the_words_are_pinned() {
    let mut sum = 0xcbf2_9ce4_8422_2325u64;
    for kind in [Kind::Quiet, Kind::Lifted] {
        for s in &SHAPES {
            let x: Vec<f64> = (0..40_000).map(|n| if n < 30_000 { ((n * 7919 % 10_007) as f64 / 10_007.0 - 0.5) * 0.1 } else { 0.0 }).collect();
            let mut words = vec![0; x.len()];
            quantiser(kind, s.rate_hz, 18, 5, 1).unwrap().process(&x, &mut words);
            words.iter().for_each(|w| sum = (sum ^ *w as u32 as u64).wrapping_mul(0x0000_0100_0000_01b3));
        }
    }
    assert_eq!(sum, PINNED, "{sum:#x}");
}
const PINNED: u64 = 0xd143_5bc6_dbce_9b25;

#[test]
fn both_are_in_the_registry() {
    let mut r = dsp_api::Registry::new();
    dsp_ladder::register(&mut r);
    for name in ["ladder-quiet", "ladder-lifted"] {
        let about = r.about(dsp_api::Kind::Quantiser, name).unwrap();
        for rate_hz in [44_100, 50_000, 768_000] {
            let made = r.quantiser(name).unwrap()(&dsp_api::Setup { rate_hz, bits: 16, channels: 2 });
            assert_eq!(made.is_some(), rate_hz != 50_000);
            assert_eq!(about.offers.as_ref().unwrap()(rate_hz, rate_hz), made.is_some());
            assert!(made.is_none_or(|m| m.len() == 2));
        }
    }
}
