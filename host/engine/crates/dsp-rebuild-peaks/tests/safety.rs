// SPDX-License-Identifier: MIT
//! It must never be dangerous. Whatever goes in, each sample comes out on its own side, no smaller, and at most twice as large; what is broken comes
//! out as silence.
mod common;
use common::*;
use dsp_api::Process;
use dsp_rebuild_peaks::RebuildPeaks;
use std::f64::consts::PI;

const LOUDEST: f64 = 16.0;

/// The promise, sample by sample. Returns how many were changed.
fn keeps_its_promise(name: &str, rate: u32, x: &[f64]) -> usize {
    let z = rebuilt(rate, x);
    let mut changed = 0;
    for (i, (z, x)) in z.iter().zip(x).enumerate() {
        let x = if x.abs() <= LOUDEST { *x } else { 0.0 };
        assert!(z.is_finite(), "{name}, {rate} Hz, sample {i}: {x} became {z}");
        assert!(if x == 0.0 { *z == 0.0 } else { *z / x >= 1.0 && *z / x <= 2.0 + 1e-12 }, "{name}, {rate} Hz, sample {i}: {x} became {z}");
        changed += (*z != x) as usize;
    }
    changed
}

/// Everything that could tempt it to go too far.
fn nasty(rate: u32) -> Vec<(&'static str, Vec<f64>)> {
    let n = 5 * rate as usize;
    let mut rng = Rng(5);
    let hz = |f: f64, i: usize| (2.0 * PI * f * i as f64 / rate as f64).sin();
    let mut all: Vec<(&str, Vec<f64>)> = Vec::new();
    let mut add = |name, f: &mut dyn FnMut(usize) -> f64| all.push((name, (0..n).map(f).collect()));
    add("silence", &mut |_| 0.0);
    add("full scale, still", &mut |_| 1.0);
    add("alternating", &mut |i| if i % 2 == 0 { 1.0 } else { -1.0 });
    add("noise clipped by 20 dB", &mut |_| (3.0 * rng.gauss()).clamp(-0.9, 0.9));
    let mut rng = Rng(6);
    add("noise clipped by 6 dB", &mut |_| (0.6 * rng.gauss()).clamp(-0.9, 0.9));
    add("low tone clipped by 30 dB", &mut |i| (30.0 * hz(31.0, i)).clamp(-0.99, 0.99));
    add("swelling tone, clipped", &mut |i| (3.0 * i as f64 / n as f64 * hz(441.0, i)).clamp(-0.99, 0.99));
    add("beats, clipped", &mut |i| (1.4 * (hz(200.0, i) + hz(203.0, i))).clamp(-0.99, 0.99));
    add("beats, round", &mut |i| (1.4 * (hz(200.0, i) + hz(203.0, i))).tanh());
    add("one side clipped", &mut |i| (hz(110.0, i) * (1.2 + hz(0.7, i)) + 0.3 * hz(330.0, i)).max(-0.7));
    let mut rng = Rng(7);
    add("large steps", &mut |i| if (i / 40) % 2 == 0 { 0.98 } else { 0.98 * (0.5 + 0.5 * rng.even()) });
    let mut rng = Rng(8);
    add("random words", &mut |_| (rng.next() >> 11) as f64 / (1u64 << 52) as f64 - 1.0);
    add("a click in silence", &mut |i| if i == n / 2 { 1.0 } else { 0.0 });
    add("over full scale", &mut |i| (9.0 * hz(150.0, i) * (1.0 + 0.4 * hz(0.9, i))).clamp(-8.0, 8.0));
    // bursts of clipped music with silence between: long gaps next to nothing
    let (_, y) = spoil(&music("bass", 3, rate, 5.0), "hard", 12.0);
    all.push(("bass clipped by 12 dB, in pieces", y.iter().enumerate().map(|(i, v)| if (i / 3000) % 3 == 0 { *v } else { 0.0 }).collect()));
    all
}

#[test]
fn never_more_than_twice_a_sample_and_never_on_the_other_side() {
    for (name, x) in nasty(44_100) {
        println!("{name}: {} of {} samples changed", keeps_its_promise(name, 44_100, &x), x.len());
    }
}

#[test]
fn the_same_at_other_rates() {
    for rate in [8_000, 96_000, 192_000] {
        for (name, x) in nasty(rate).into_iter().filter(|(n, _)| ["noise clipped by 6 dB", "beats, clipped", "beats, round", "bass clipped by 12 dB, in pieces"].contains(n)) {
            keeps_its_promise(name, rate, &x);
        }
    }
}

/// Broken samples are silence, they spoil nothing but the look at their surroundings, and leave nothing behind.
#[test]
fn broken_samples_do_no_harm() {
    for rate in [44_100, 176_400] {
        let (_, good) = spoil(&music("chords", 1, rate, 9.0), "hard", 6.0);
        let mut bad = good.clone();
        let broken = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, 1e6, -17.0, f64::MIN_POSITIVE / 4.0];
        for (i, v) in broken.into_iter().enumerate() { bad[rate as usize + 37 * i] = v }
        for i in 0..2000 { bad[2 * rate as usize + i] = f64::NAN }
        assert!(keeps_its_promise("broken samples", rate, &bad) > 100, "{rate} Hz: gave up for good");
        let (a, b) = (rebuilt(rate, &good), rebuilt(rate, &bad));
        // two windows of analysis later nothing of it is left but the trust in what was found
        let from = 8 * rate as usize;
        let off = a[from..].iter().zip(&b[from..]).fold(0.0f64, |m, (a, b)| m.max((a - b).abs()));
        assert!(off < 0.02, "{rate} Hz: still {off} away long after");
    }
}

/// Nothing builds up over time: silence behind loud, repaired music is silence from its first sample on.
#[test]
fn silence_after_loud_music_is_silence() {
    let (_, mut y) = spoil(&music("rock", 2, 44_100, 6.0), "hard", 6.0);
    let n = y.len();
    y.resize(n + 4 * 44_100, 0.0);
    let z = rebuilt(44_100, &y);
    assert!(z[n..].iter().all(|v| *v == 0.0));
}

#[test]
fn a_reset_forgets_everything() {
    for rate in [44_100, 192_000] {
        let (_, y) = spoil(&music("speech", 1, rate, 3.0), "soft", 6.0);
        let mut p = RebuildPeaks::new(rate);
        let first = aligned(&mut p, &y);
        let mut half = y[..y.len() / 2 + 77].to_vec(); // stopped in the middle of a block
        p.process(&mut half);
        p.reset();
        assert!(same(&first, &aligned(&mut p, &y)), "{rate} Hz");
    }
}
