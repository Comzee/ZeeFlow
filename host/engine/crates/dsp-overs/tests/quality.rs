// SPDX-License-Identifier: MIT
//! What a listener gets: loud, clipped music below 20 kHz as it came, the same level, the same bass, the same places.
mod common;
use common::*;
use dsp_overs::limiter::{Settings, UltrasonicLimiter};
use std::f64::consts::{PI, TAU};

/// A clipped master at 44.1 kHz: a bass, a chord and noise, pushed until 1 % of its samples are cut off.
fn master(seed: u64, len: usize) -> Vec<f64> {
    let mut random = Random(seed);
    let noise = random.noise(len, 1.0);
    (0..len).map(|i| {
        let t = i as f64 / 44_100.0;
        let chord: f64 = [440.0, 554.4, 659.3, 1318.5, 5274.0].iter().map(|hz| (TAU * hz * t).sin()).sum();
        (0.35 * (TAU * 55.0 * t).sin() + 0.13 * chord + 0.35 * noise[i]).clamp(-1.0, 1.0)
    }).collect()
}

/// The samples between the samples: a windowed sinc, 48 to each side, flat to 19 kHz.
fn up(x: &[f64], times: usize) -> Vec<f64> {
    let taps: Vec<f64> = (0..96 * times + 1).map(|i| {
        let t = i as f64 / times as f64 - 48.0;
        let sinc = if t == 0.0 { 1.0 } else { (PI * t).sin() / (PI * t) };
        sinc * (0.5 + 0.5 * (PI * t / 48.0).cos())
    }).collect();
    (0..x.len() * times).map(|n| {
        (0..=96).filter_map(|k| {
            let at = (n / times + 48).checked_sub(k)?;
            let tap = (n + 48 * times).checked_sub(at * times)?;
            Some(x.get(at)? * taps.get(tap)?)
        }).sum()
    }).collect()
}

/// Level of what lies at `hz`, dB, against a sine of 1. The window lets nothing through from more than 200 Hz away.
fn at(x: &[f64], hz: f64, rate: f64) -> f64 {
    let n = x.len() as f64;
    let window = |i: f64| 0.35875 - 0.48829 * (TAU * i / n).cos() + 0.14128 * (2.0 * TAU * i / n).cos() - 0.01168 * (3.0 * TAU * i / n).cos();
    let (s, c) = x.iter().enumerate().fold((0.0, 0.0), |(s, c), (i, x)| {
        let (sin, cos) = (TAU * (hz * i as f64 % rate) / rate).sin_cos();
        (s + x * window(i as f64) * sin, c + x * window(i as f64) * cos)
    });
    20.0 * (2.0 * (s * s + c * c).sqrt() / (0.35875 * n)).max(1e-20).log10()
}

#[test]
fn below_20_khz_a_clipped_master_stays_as_it_is_at_its_full_level() {
    for (times, seed) in [(2, 1), (4, 2), (8, 3), (16, 4)] {
        let rate = 44_100.0 * times as f64;
        let x = up(&master(seed, 6000), times);
        let peak_db = 20.0 * largest(&x).log10();
        assert!((0.8..5.0).contains(&peak_db), "{peak_db}");
        let mut l = UltrasonicLimiter::new(rate as u32, 1, Settings::PCM);
        let mut y = x.clone();
        y.resize(x.len() + l.delay(), 0.0);
        l.process(&mut [&mut y]);
        assert!(largest(&y) <= 1.0);
        // A plain limiter would take all of `peak_db`.
        assert!(l.deepest_db() < 0.4 * peak_db, "{times}x: {} dB of {peak_db}", l.deepest_db());
        // The middle, where the level stands still: what was added, against the music.
        let (from, to) = (x.len() / 4, x.len() * 3 / 4);
        let (x, y) = (&x[from..to], &y[from + l.delay()..to + l.delay()]);
        let gain = x.iter().zip(y).map(|(x, y)| x * y).sum::<f64>() / x.iter().map(|x| x * x).sum::<f64>();
        let added: Vec<f64> = x.iter().zip(y).map(|(x, y)| y - gain * x).collect();
        let heard = (1..80).map(|k| at(&added, 250.0 * k as f64, rate)).fold(f64::MIN, f64::max);
        let above = (0..80).map(|k| at(&added, 21_000.0 + 250.0 * k as f64, rate)).fold(f64::MIN, f64::max);
        // The tones of the music are at -17 dB. Without a move of the level -82 dB or less is left; where it was down by 0.2 dB and returns, -69.
        assert!(heard < -65.0 && above > heard + 10.0, "{times}x: {heard:.1} dB below 20 kHz, {above:.1} dB above");
    }
}

#[test]
fn treble_does_not_move_the_bass_and_one_side_does_not_move_the_other() {
    // Bursts at 7 and 15 kHz that reach +1.6 dB on top of a bass; the right channel has the bass alone.
    let rate = 352_800.0;
    let n = 200_000;
    let bass = tone(n, 50.0, rate, 0.5, 0.0);
    let burst: Vec<f64> = tone(n, 7000.0, rate, 0.4, 0.0).iter().zip(tone(n, 15_000.0, rate, 0.3, 0.0)).enumerate()
        .map(|(i, (a, b))| (a + b) * (PI * (i % 40_000) as f64 / 8000.0).sin() * ((i % 40_000) < 8000) as u8 as f64).collect();
    let mut left: Vec<f64> = bass.iter().zip(&burst).map(|(a, b)| a + b).collect();
    let (music, mut right) = (left.clone(), bass.clone());
    assert!(largest(&left) > 1.15);
    let mut l = UltrasonicLimiter::new(rate as u32, 2, Settings::PCM);
    l.process(&mut [&mut left, &mut right]);
    let d = l.delay();
    // The common level gives way by no more than what a peak needs to be easy, 0.02 dB; the right channel sees nothing else.
    assert!(l.events() > 2 && l.deepest_db() <= 0.03, "{}", l.deepest_db());
    assert!(right[d..].iter().zip(&bass).all(|(y, x)| (y - x).abs() <= 0.0035 * x.abs()));
    let added: Vec<f64> = left[d..].iter().zip(&music).map(|(y, x)| y - x).collect();
    // Of a bass at -6 dB those 0.03 dB are -55 dB.
    assert!(at(&added, 50.0, rate) < -55.0 && largest(&left) <= 1.0, "{}", at(&added, 50.0, rate));
}

#[test]
fn a_lone_broken_sample_is_over_in_the_blink_of_an_eye() {
    for rate in [48_000u32, 352_800] {
        for broken in [1e300, -f64::MAX, 30.0, f64::NAN] {
            let n = rate as usize / 2;
            let x = tone(n, 440.0, rate as f64, 0.5, 0.0);
            let mut y = x.clone();
            y[n / 4] = broken;
            let mut l = UltrasonicLimiter::new(rate, 1, Settings::PCM);
            l.process(&mut [&mut y]);
            let d = l.delay();
            // 100 ms later the music is back, to a tenth of a dB; ahead of the smooth way down nothing has changed.
            let (before, after) = (n / 4 - rate as usize / 50, n / 4 + rate as usize / 10);
            assert!((0..before).all(|i| y[i + d] == x[i]), "{broken} at {rate} Hz");
            assert!((after..n - d).all(|i| (y[i + d] - x[i]).abs() <= 0.012 * x[i].abs() + 1e-12), "{broken} at {rate} Hz");
        }
    }
}

#[test]
fn between_the_samples_it_is_not_over_either() {
    // A DAC computes the points between the samples. From a clipped master a hard clip leaves it peaks of up to 1.5 dB at the low rates.
    for (times, seed) in [(2, 5), (4, 6), (8, 7), (2, 8), (4, 9)] {
        let x = up(&master(seed, 6000), times);
        let mut l = UltrasonicLimiter::new(44_100 * times as u32, 1, Settings::PCM);
        let mut y = x.clone();
        y.resize(x.len() + l.delay(), 0.0);
        l.process(&mut [&mut y]);
        let y = &y[l.delay()..];
        let over_db = |x: &[f64]| 20.0 * largest(&up_to_the_edge(&x[1000..x.len() - 1000], 4, 160)).log10();
        assert!(l.events() > 0 && over_db(&x) > 1.0);
        assert!(over_db(y) < 0.35, "{times}x: {:.2} dB between the samples, untouched {:.2}", over_db(y), over_db(&x));
    }
}

#[test]
fn the_pulses_stay_within_what_an_amplifier_can_take() {
    // Masters that are far too loud, so that pulses alone would have to be strong. 1.6 dB over the setting is for moments in which the work runs out.
    let mut most = f64::MIN;
    for (times, gain, seed) in [(2, 1.0, 1), (2, 1.6, 2), (4, 1.4, 3), (8, 1.0, 4), (8, 1.6, 5), (16, 1.3, 6), (16, 2.0, 7)] {
        let mut x = up(&master(seed, 6000), times);
        x.iter_mut().for_each(|x| *x *= gain);
        let mut l = UltrasonicLimiter::new(44_100 * times as u32, 1, Settings::PCM);
        l.process(&mut [&mut x]);
        let db = 10.0 * l.counters().ultrasound.log10();
        assert!(db < Settings::PCM.most_ultrasound_db + 1.6, "{times}x, {gain}: {db:.1} dBFS");
        most = most.max(db);
    }
    assert!(most > Settings::PCM.most_ultrasound_db - 3.0, "the test asks for too little: {most:.1}");
}
