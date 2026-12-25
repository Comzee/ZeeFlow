// SPDX-License-Identifier: MIT
//! Better than `declip`, and nothing where nothing was wrong.
mod common;
use common::*;
use dsp_rebuild_peaks::RebuildPeaks;
use dsp_source_care::declip::Declip;
use std::f64::consts::PI;

const RATE: u32 = 44_100;

/// Error on the damaged samples: in the file, after `declip`, after this.
fn compare(kind: &str, how: &str, over: f64, seed: u64) -> [f64; 3] {
    let (t, y) = spoil(&music(kind, seed, RATE, 5.0), how, over);
    let (a, b) = (aligned(&mut Declip::new(RATE), &y), rebuilt(RATE, &y));
    let e = [error(&y, &t, &y), error(&a, &t, &y), error(&b, &t, &y)];
    println!("{kind:10} {how} +{over} dB: file {:6.1}, declip {:6.1}, rebuild-peaks {:6.1} dB", e[0], e[1], e[2]);
    e
}

fn better_than_declip(how: &str, kinds: &[&str]) {
    let mut sums = [0.0; 3];
    for kind in kinds {
        for over in [1.0, 3.0, 6.0] {
            let e = compare(kind, how, over, 1);
            assert!(e[2] <= e[0] + 1e-9, "{kind}, {how}, {over} dB: worse than the file");
            assert!(e[2] <= e[1] + 1.5 || e[2] < -40.0, "{kind}, {how}, {over} dB: worse than declip");
            for i in 0..3 { sums[i] += e[i] / (3 * kinds.len()) as f64 }
        }
    }
    println!("{how}, mean: file {:.1}, declip {:.1}, rebuild-peaks {:.1} dB", sums[0], sums[1], sums[2]);
    assert!(sums[2] < sums[1] - 3.0);
}

#[test]
fn hard_tops() {
    better_than_declip("hard", &KINDS);
}

#[test]
fn round_tops() {
    better_than_declip("soft", &KINDS);
}

/// Turned down, with the low end cut and the treble taken off a little: no top is level any more.
#[test]
fn filtered_after_clipping() {
    for kind in ["plucked", "strings", "bass"] {
        let (t, y) = spoil(&music(kind, 2, RATE, 5.0), "hard", 6.0);
        let filter = |x: &[f64]| {
            let g = (-2.0 * PI * 10.0 / RATE as f64).exp();
            let (mut a, mut b) = (0.0, 0.0);
            let mut z: Vec<f64> = x.iter().map(|v| { b = g * (b + v - a); a = *v; 0.7 * b }).collect();
            to_16_bit(&mut z);
            z
        };
        let (t, y) = (filter(&t), filter(&y));
        let (e, f) = (error(&y, &t, &y), error(&rebuilt(RATE, &y), &t, &y));
        println!("{kind}: {e:.1} before, {f:.1} after");
        assert!(f < e - 3.0, "{kind}");
    }
}

/// Cut, equalised so that some of it goes over full scale, and cut there again: both ceilings are found.
#[test]
fn cut_twice() {
    for kind in ["plucked", "strings", "speech"] {
        let (t, y) = spoil(&music(kind, 6, RATE, 5.0), "hard", 6.0);
        // treble from 6 kHz up by 1.6 dB, bass under 60 Hz down by 1.4 dB: first-order shelves, the same for the truth
        let shelves = |x: &[f64]| -> Vec<f64> {
            let (mut a, mut b) = (0.0, 0.0);
            x.iter().map(|v| { a += 0.575 * (v - a); b += 0.0085 * (v - b); v + 0.2 * (v - a) - 0.15 * b }).collect()
        };
        let (t, mut y) = (shelves(&t), shelves(&y));
        y.iter_mut().for_each(|v| *v = v.clamp(-1.0, 1.0));
        to_16_bit(&mut y);
        let again = y.iter().filter(|v| v.abs() > 0.9999).count();
        assert!(again >= 10, "{kind}: cut again at {again} samples only, this shows nothing");
        let (before, after) = (error(&y, &t, &y), error(&rebuilt(RATE, &y), &t, &y));
        println!("{kind}: {before:.1} -> {after:.1} dB, {again} samples cut twice");
        assert!(after < before - 6.0, "{kind}: {before:.1} -> {after:.1} dB");
    }
}

/// Samples below the ceiling come out bit for bit, down to one step below it, those at it only larger.
#[test]
fn what_was_not_cut_stays_bit_for_bit() {
    for rate in [22_050, 44_100, 96_000, 384_000] {
        let (_, mut y) = spoil(&music("plucked", 4, rate, 3.0), "hard", 6.0);
        let top = y.iter().fold(0.0f64, |a, v| a.max(v.abs()));
        // some of the last samples before a flat top: kept, and as near to it as 16 bits allow
        for i in (1..y.len()).step_by(97) { if y[i] == top && y[i - 1] < top { y[i - 1] = top - 1.0 / 32768.0 } }
        let z = rebuilt(rate, &y);
        let mut changed = 0;
        for (i, (z, y)) in z.iter().zip(&y).enumerate() {
            if y.abs() < top { assert!(z.to_bits() == y.to_bits(), "{rate} Hz, sample {i}: {y} became {z}") }
            changed += (z != y) as usize;
        }
        assert!(changed > 200, "{rate} Hz: {changed}");
    }
}

/// The same with a kept sample one step under the ceiling before every single top.
#[test]
fn shoulders_of_exact_tops_are_kept() {
    for (rate, hz) in [(44_100, [440.0, 1000.0, 2500.0]), (44_100, [997.0, 1503.0, 3107.0]), (96_000, [1500.0, 2210.0, 3170.0]), (192_000, [701.0, 1900.0, 5003.0])] {
        let tone = |hz: f64, i: usize| (2.0 * PI * hz * i as f64 / rate as f64).sin();
        let mut y: Vec<f64> = (0..5 * rate as usize).map(|i| (0.4 * tone(hz[0], i) + 0.35 * tone(hz[1], i) + 0.3 * tone(hz[2], i)).clamp(-0.75, 0.75)).collect();
        to_16_bit(&mut y);
        for i in 1..y.len() { if y[i].abs() == 0.75 && y[i - 1].abs() < 0.75 { y[i - 1] = y[i] - y[i].signum() / 32768.0 } }
        let z = rebuilt(rate, &y);
        let wrong = z.iter().zip(&y).filter(|(z, y)| y.abs() < 0.75 && z != y).count();
        let changed = z.iter().zip(&y).filter(|(z, y)| z != y).count();
        assert!(wrong == 0 && changed > 1000, "{rate} Hz: {wrong} kept samples of {changed} changed");
    }
}

/// Twenty-four sounds with nothing to repair, many of them flat because they were made so.
#[test]
fn nothing_where_nothing_was_wrong() {
    let n = 5 * RATE as usize;
    let mut sounds: Vec<(String, Vec<f64>)> = Vec::new();
    for (i, kind) in KINDS.iter().enumerate() { sounds.push((format!("{kind}, at full scale"), music(kind, 20 + i as u64, RATE, 5.0))) }
    let hz = |f: f64, i: usize| (2.0 * PI * f * i as f64 / RATE as f64).sin();
    let tune = |i: usize| [110.0, 146.8, 164.8, 220.0, 130.8, 98.0][i / 11_025 % 6];
    let ring = |i: usize| (-((i % 11_025) as f64) / 9000.0).exp();
    let mut add = |name: &str, f: &mut dyn FnMut(usize) -> f64| sounds.push((name.into(), (0..n).map(f).collect()));
    add("sine", &mut |i| 0.99 * hz(997.0, i));
    add("low sine", &mut |i| 0.99 * hz(40.0, i));
    add("square", &mut |i| 0.8 * hz(110.3, i).signum());
    add("square tune that rings out", &mut |i| 0.8 * hz(tune(i), i).signum() * ring(i));
    add("pulse", &mut |i| if hz(tune(i), i) > 0.7 { 0.6 } else { -0.25 });
    add("trapezoid", &mut |i| (2.5 * hz(130.8, i).asin() * 2.0 / PI).clamp(-0.8, 0.8));
    add("clipped oscillator", &mut |i| (1.6 * hz(tune(i), i)).clamp(-0.9, 0.9));
    let mut rng = Rng(1);
    add("white noise", &mut |_| 0.2 * rng.gauss());
    let mut rng = Rng(2);
    add("even noise", &mut |_| 0.9 * rng.even());
    let mut held = 0.0;
    let mut rng = Rng(3);
    add("samples and holds", &mut |i| { if i % 50 == 0 { held = 0.8 * rng.even() } held });
    let guitar = music("rock", 31, RATE, 5.0);
    let plain = music("chords", 32, RATE, 5.0);
    add("fuzz guitar", &mut |i| (12.0 * plain[i]).clamp(-0.85, 0.85));
    add("valve guitar", &mut |i| 0.9 * (10.0 * plain[i]).tanh());
    let mut low = [0.0; 2];
    add("distorted guitar behind a loudspeaker", &mut |i| { low[0] += 0.4 * ((10.0 * plain[i]).tanh() - low[0]); low[1] += 0.4 * (low[0] - low[1]); 0.8 * low[1] });
    add("eight bits", &mut |i| (0.9 * guitar[i] * 127.0).round() / 128.0);
    // turned down where it is loud, slowly: a limiter with a look ahead cuts nothing
    let mut gain = 1.0f64;
    add("limited", &mut |i| { let need = guitar[i..(i + 60).min(n)].iter().fold(0.97f64, |a, v| a.max(2.0 * v.abs())); gain = (gain + 2e-4).min(0.97 / need); (2.0 * gain * guitar[i]).clamp(-0.97, 0.97) });
    add("very quiet", &mut |i| 1e-3 * plain[i]);
    assert!(sounds.len() >= 24);
    let mut wrong = Vec::new();
    for (name, mut x) in sounds {
        to_16_bit(&mut x);
        let z = rebuilt(RATE, &x);
        if !same(&x, &z) { wrong.push(format!("{name}: {} samples", z.iter().zip(&x).filter(|(a, b)| a != b).count())) }
    }
    assert!(wrong.is_empty(), "false repairs: {wrong:?}");
}

/// Voices nobody clipped have peaks that look bent by up to half a decibel. So a bend that small is left alone, and a larger one is not.
#[test]
fn a_slight_curve_proves_nothing() {
    let bent = |kind: &str, by: f64| {
        let mut y = music(kind, 7, RATE, 5.0);
        let top = y.iter().fold(0.0f64, |a, v| a.max(v.abs()));
        y.iter_mut().for_each(|v| { let u = *v / top; *v = 0.95 * (u - by * u.powi(5)) / (1.0 - by) });
        to_16_bit(&mut y);
        let mut p = RebuildPeaks::new(RATE);
        aligned(&mut p, &y);
        (p.tally().changed, p.evidence().lift[2])
    };
    for kind in ["chords", "strings", "plucked"] {
        let (slight, more) = (bent(kind, 0.06), bent(kind, 0.12));
        println!("{kind}: bent by 0.5 dB {slight:?}, by 1.1 dB {more:?}");
        // without the rule 27 000 to 163 000 samples change here
        assert!(slight.0 == 0, "{kind}: {slight:?}");
        assert!(more.0 > 10_000, "{kind}: {more:?}");
    }
}

/// Each decision comes with how well it is supported, and doubt is counted.
#[test]
fn it_says_why() {
    let run = |x: &[f64]| { let mut p = RebuildPeaks::new(RATE); aligned(&mut p, x); (p.tally(), p.evidence()) };
    let (_, y) = spoil(&music("speech", 5, RATE, 5.0), "hard", 6.0);
    let (tally, _) = run(&y);
    assert!(tally.cut > 5 && tally.changed > 100 && tally.rise > 1.2 && tally.rise <= 2.0, "{tally:?}");
    let square: Vec<f64> = (0..5 * RATE as usize).map(|i| if (i / 200) % 2 == 0 { 0.8 } else { -0.8 }).collect();
    let (tally, evidence) = run(&square);
    assert!(tally.changed == 0 && tally.doubted > 5 && evidence.confidence == 0.0, "{tally:?} {evidence:?}");
}
