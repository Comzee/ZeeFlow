// SPDX-License-Identifier: MIT
//! The ratio: held for hours, and steered.

use dsp_api::Resampler;
use dsp_interpolate::{ClockFollower, FREE_RATIOS, FreeRatio};
use std::f64::consts::TAU;

/// A 1 kHz tone at 44.1 kHz repeats after 441 samples, so it can be played for hours without phase error.
fn tone_441() -> Vec<f64> {
    (0..441).map(|i| (TAU * i as f64 / 44.1).sin()).collect()
}

/// Plays the tone for `seconds` at 44.1 -> 48 kHz with a constant drift of `steps` / 65536 and returns the worst
/// error of the last outputs. The true phase at output i is i (1 + drift) / 48 cycles, kept in whole numbers.
fn error_after(seconds: usize, steps: i64) -> f64 {
    let period = tone_441();
    let block: Vec<f64> = period.iter().cycle().take(4410).copied().collect();
    let mut r = FreeRatio::new(FREE_RATIOS[0], 44100, 48000).unwrap();
    r.set_drift(steps as f64 / 65536.0, 0);
    let delay = r.delay() as i64;
    let mut out = Vec::with_capacity(r.max_output(4410));
    let mut count = 0i64;
    for _ in 0..seconds * 10 {
        out.clear();
        r.process(&block, &mut out);
        count += out.len() as i64;
    }
    // Output 0 lies `delay` nominal output periods before the music, whatever the drift.
    let cycle = 48 * 65536i64;
    (0..out.len() as i64)
        .map(|k| {
            let i = count - out.len() as i64 + k;
            let phase = (i * (65536 + steps) - delay * 65536).rem_euclid(cycle);
            (out[k as usize] - (TAU * phase as f64 / cycle as f64).sin()).abs()
        })
        .fold(0.0, f64::max)
}

/// An error e of a full-scale 1 kHz tone is a time error of e / (2 pi 1000) seconds.
fn assert_held(seconds: usize, steps: i64) {
    let error = error_after(seconds, steps);
    let ratio_error = error / (TAU * 1000.0) / seconds as f64;
    println!("drift {steps}/65536, {seconds} s: tone error {error:.1e}, so the ratio is right to {ratio_error:.1e}");
    assert!(ratio_error < 2e-16);
}

#[test]
fn the_ratio_is_held() {
    assert_held(1200, 0);
    assert_held(1200, 7);
    assert_held(600, -13);
}

/// Three hours; run it with `--ignored`.
#[test]
#[ignore = "ten seconds in a release build, minutes in a debug one"]
fn the_ratio_is_held_for_hours() {
    assert_held(3 * 3600, 0);
    assert_held(3 * 3600, 7);
}

#[test]
fn a_glide_bends_time_smoothly() {
    let mut r = FreeRatio::new(FREE_RATIOS[0], 44100, 48000).unwrap();
    let wave = |t: f64| (TAU * 9000.0 * t).sin();
    let one = 2f64.powi(64);
    // The inner stage reads the doubled stream; its place 0 is this far from source sample 0 (half lengths 80 and 9).
    let origin = -89.0;
    let (mut out, mut worst, mut n) = (Vec::new(), 0.0f64, 0);
    for block in 0..400_000 {
        if block == 20_000 {
            r.set_drift(300e-6, 48_000);
        }
        if block == 150_000 {
            r.set_drift(-500e-6, 96_000);
        }
        let place = r.position() as f64 / one;
        out.clear();
        r.process(&[wave(n as f64 / 44100.0)], &mut out);
        n += 1;
        if let (Some(&y), true) = (out.first(), n > 1000) {
            worst = worst.max((y - wave((place / 2.0 + origin) / 44100.0)).abs());
        }
    }
    println!("through two glides: worst error {:.1} dB", 20.0 * worst.log10());
    assert!(worst < 1e-8, "{worst:e}");
}

#[test]
fn drift_is_limited_and_survives_nonsense() {
    let mut r = FreeRatio::new(FREE_RATIOS[0], 48000, 44100).unwrap();
    for drift in [f64::NAN, f64::INFINITY, 1e300, -1e300, 0.05, -0.05] {
        r.set_drift(drift, 100);
        let mut out = Vec::with_capacity(r.max_output(10_000));
        r.process(&[0.5; 10_000], &mut out);
        assert!(out.len() <= r.max_output(10_000) && out.iter().all(|y| y.is_finite()));
    }
}

#[test]
fn follower_locks_two_clocks_together() {
    // A source 120 ppm fast that wanders by 20 ppm within a minute feeds a device that wants 480 samples every 10 ms.
    let mut r = FreeRatio::new(FREE_RATIOS[0], 44100, 48000).unwrap();
    let mut follower = ClockFollower::new(20.0);
    let wanted = 0.05 * 44100.0;
    let (mut arrived, mut taken, mut ready) = (wanted, 0u64, 0usize);
    let mut out = Vec::with_capacity(4096);
    let (mut worst_fill, mut worst_drift) = (0.0f64, 0.0f64);
    for tick in 0..24_000 {
        let true_drift = 120e-6 + 20e-6 * (TAU * tick as f64 / 6000.0).sin();
        arrived += 441.0 * (1.0 + true_drift);
        while ready < 480 {
            out.clear();
            r.process(&[0.0; 21], &mut out);
            taken += 21;
            ready += out.len();
        }
        ready -= 480;
        // The outputs still waiting count as music in the buffer.
        let fill = arrived.floor() - taken as f64 + ready as f64 * 44100.0 / 48000.0;
        let excess = (fill - wanted) / 44100.0;
        let drift = follower.update(excess, 0.01);
        r.set_drift(drift, 480);
        if tick > 6000 {
            worst_fill = worst_fill.max(excess.abs());
            worst_drift = worst_drift.max((drift - true_drift).abs());
        }
    }
    println!("buffer kept within {:.3} ms, drift known within {:.1} ppm", worst_fill * 1e3, worst_drift * 1e6);
    assert!(worst_fill < 1e-3 && worst_drift < 20e-6);
}
