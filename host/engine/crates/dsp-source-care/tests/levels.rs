// SPDX-License-Identifier: MIT
//! The published compliance cases for loudness and true peak, and direct calculation where there are none.
//! SOURCE: public | EBU Tech 3341 (2023), Table 1; EBU Tech 3342 (2023), Table 1
mod common;
use common::*;
use dsp_source_care::dsp::db;
use dsp_source_care::loudness::Loudness;
use dsp_source_care::meter::{marks, LevelMeter, Mark, Spectrogram, Word};
use dsp_source_care::scan::{Album, Scan};
use dsp_source_care::truepeak::TruePeak;
use std::f64::consts::PI;

const FS: usize = 48_000;

/// Segments of a 1 kHz tone: (seconds, dBFS).
fn tones(parts: &[(f64, f64)]) -> Vec<f64> {
    let mut x: Vec<f64> = Vec::new();
    for &(s, level) in parts {
        let from = x.len();
        x.extend((from..from + (s * FS as f64).round() as usize).map(|i| 10f64.powf(level / 20.0) * (2.0 * PI * 1000.0 * i as f64 / FS as f64).sin()));
    }
    x
}

fn stereo(x: &[f64]) -> Loudness {
    let mut l = Loudness::new(FS as u32, &[1.0, 1.0]);
    x.chunks(777).for_each(|b| l.push(&[b, b]));
    l
}

fn near(what: &str, got: f64, want: f64, within: f64) {
    println!("{what}: {got:.3}, wanted {want}");
    assert!((got - want).abs() <= within, "{what}: {got}, wanted {want}");
}

const OFF: f64 = -300.0;

#[test]
fn ebu_3341_loudness_cases() {
    for (case, level) in [(1, -23.0), (2, -33.0)] {
        let l = stereo(&tones(&[(20.0, level)]));
        for v in [l.momentary(), l.short_term(), l.integrated().unwrap()] {
            near(&format!("case {case}"), v, level, 0.1);
        }
    }
    near("case 3", stereo(&tones(&[(10.0, -36.0), (60.0, -23.0), (10.0, -36.0)])).integrated().unwrap(), -23.0, 0.1);
    near("case 4", stereo(&tones(&[(10.0, -72.0), (10.0, -36.0), (60.0, -23.0), (10.0, -36.0), (10.0, -72.0)])).integrated().unwrap(), -23.0, 0.1);
    near("case 5", stereo(&tones(&[(20.0, -26.0), (20.1, -20.0), (20.0, -26.0)])).integrated().unwrap(), -23.0, 0.1);
    let mut l = Loudness::new(FS as u32, &Loudness::weights(5));
    let (front, centre, back) = (tones(&[(20.0, -28.0)]), tones(&[(20.0, -24.0)]), tones(&[(20.0, -30.0)]));
    l.push(&[&front, &front, &centre, &back, &back]);
    near("case 6", l.integrated().unwrap(), -23.0, 0.1);
}

#[test]
fn ebu_3341_window_cases() {
    // 9 and 12: constant after the first window, at every step
    for (case, parts, times, skip, short) in [(9, [(1.34, -20.0), (1.66, -30.0)], 5, 3.0, true), (12, [(0.18, -20.0), (0.22, -30.0)], 25, 1.0, false)] {
        let x = tones(&parts.repeat(times));
        let mut l = Loudness::new(FS as u32, &[1.0, 1.0]);
        let mut worst = 0.0f64;
        for (i, b) in x.chunks(FS / 100).enumerate() {
            l.push(&[b, b]);
            if (i + 1) as f64 >= skip * 100.0 {
                worst = worst.max((if short { l.short_term() } else { l.momentary() } + 23.0).abs());
            }
        }
        near(&format!("case {case}, largest deviation"), worst, 0.0, 0.1);
    }
    for i in 0..20 {
        let k = i as f64;
        near("case 10", stereo(&tones(&[(k * 0.15, OFF), (3.0, -23.0), (1.0, OFF)])).max_short_term(), -23.0, 0.1);
        near("case 11", stereo(&tones(&[(k * 0.15, OFF), (3.0, -38.0 + k), (3.0 - k * 0.15, OFF)])).max_short_term(), -38.0 + k, 0.1);
        near("case 13", stereo(&tones(&[(k * 0.02, OFF), (0.4, -23.0), (1.0, OFF)])).max_momentary(), -23.0, 0.1);
        near("case 14", stereo(&tones(&[(k * 0.02, OFF), (0.4, -38.0 + k), (0.4 - k * 0.02, OFF)])).max_momentary(), -38.0 + k, 0.1);
    }
}

#[test]
fn ebu_3342_range_cases() {
    for (case, levels, want) in [(1, vec![-20.0, -30.0], 10.0), (2, vec![-20.0, -15.0], 5.0), (3, vec![-40.0, -20.0], 20.0), (4, vec![-50.0, -35.0, -20.0, -35.0, -50.0], 15.0)] {
        let parts: Vec<_> = levels.iter().map(|&l| (20.0, l)).collect();
        near(&format!("range case {case}"), stereo(&tones(&parts)).range().unwrap(), want, 1.0);
    }
}

fn true_peak(x: &[f64]) -> f64 {
    let mut t = TruePeak::new();
    t.push(x);
    t.finish();
    t.peak()
}

#[test]
fn ebu_3341_true_peak_cases() {
    let taper = |mut x: Vec<f64>| {
        let n = x.len();
        for i in 0..FS / 100 {
            x[i] *= i as f64 / (FS / 100) as f64;
            x[n - 1 - i] *= i as f64 / (FS / 100) as f64;
        }
        x
    };
    let check = |case: usize, x: Vec<f64>, want: f64| {
        let got = db(true_peak(&x));
        println!("true peak case {case}: {got:.3} dBTP, wanted {want}");
        assert!(got <= want + 0.2 && got >= want - 0.4);
    };
    for (case, parts, amp, phase, want) in [(15, 4.0, 0.5, 0.0, -6.0), (16, 4.0, 0.5, 45.0, -6.0), (17, 6.0, 0.5, 60.0, -6.0), (18, 8.0, 0.5, 67.5, -6.0), (19, 4.0, 1.41, 45.0, 3.0)] {
        check(case, taper((0..FS / 2).map(|i| amp * (2.0 * PI * i as f64 / parts + f64::to_radians(phase)).sin()).collect()), want);
    }
    // 20 to 23: at 4 times the rate, one period of fs/4 at twice the amplitude inside fs/6
    let n = 4 * FS / 2;
    let start = 24 * 1000;
    let high: Vec<f64> = (0..n).map(|i| {
        let j = i as i64 - start;
        if (0..16).contains(&j) { (2.0 * PI * j as f64 / 16.0).sin() } else { 0.5 * (2.0 * PI * (if j < 0 { j } else { j - 16 }) as f64 / 24.0).sin() }
    }).collect();
    let high = taper(high);
    let h = dsp_source_care::dsp::lowpass(801, 0.118, 100.0);
    for offset in 0..4 {
        let low = (0..n / 4 - 1).map(|i| h.iter().enumerate().map(|(k, c)| c * high.get((4 * i + offset + 400).wrapping_sub(k)).copied().unwrap_or(0.0)).sum()).collect();
        check(20 + offset, low, 0.0);
    }
}

#[test]
fn true_peak_equals_a_fine_search() {
    // band-limited noise bursts and music; the curve computed 512 times per sample from a much longer sinc
    let mut rng = Rng(31);
    let noise: Vec<f64> = (0..4000).map(|_| rng.gauss() * 0.2).collect();
    let h = dsp_source_care::dsp::lowpass(201, 0.21, 100.0);
    let soft: Vec<f64> = (0..4000).map(|n| h.iter().enumerate().map(|(k, c)| c * noise.get(n - k.min(n)).copied().unwrap_or(0.0)).sum()).collect();
    let halved = halve(&music(88_200, 1.0, 21), 0.44, 0.499);
    for (name, x) in [("noise to 0.42 fs", soft), ("music", halved)] {
        let mut order: Vec<usize> = (300..x.len() - 300).collect();
        order.sort_by(|&a, &b| (x[b].abs() + x[b + 1].abs()).total_cmp(&(x[a].abs() + x[a + 1].abs())));
        let mut best = 0.0f64;
        for &n in &order[..60] {
            for p in 0..512 {
                let t = p as f64 / 512.0;
                let v = dot2((-299i64..=300).map(|k| (x[(n as i64 + k) as usize], dsp_source_care::dsp::sinc(t - k as f64) * dsp_source_care::dsp::kaiser((t - k as f64) / 300.0, 12.0))));
                best = best.max(v.abs());
            }
        }
        let got = true_peak(&x);
        println!("{name}: {:.4} dB, fine search {:.4} dB, samples {:.4} dB", db(got), db(best), db(x.iter().fold(0.0, |m, v| v.abs().max(m))));
        assert!((db(got) - db(best)).abs() < 0.01);
    }
}

#[test]
fn an_album_is_its_tracks_in_a_row() {
    let (a, b) = (music(44_100, 9.0, 1), music(44_100, 12.0, 2).iter().map(|v| v * 0.3).collect::<Vec<_>>());
    let mut album = Album::default();
    for x in [&a, &b] {
        let mut s = Scan::new(44_100, 1);
        s.push(&[x]);
        let (r, l) = s.finish();
        album.add(&r, &l);
    }
    let mut whole = Loudness::new(44_100, &[1.0]);
    whole.push(&[&[a, b].concat()]);
    // the windows across the joint are missing
    near("album loudness", album.integrated_lufs().unwrap(), whole.integrated().unwrap(), 0.1);
    near("album range", album.range_lu().unwrap(), whole.range().unwrap(), 1.0);
}

#[test]
fn a_scan_reports_plain_facts() {
    let x: Vec<f64> = sine(FS as u32, 997.0, 0.5, 10 * FS).iter().map(|v| ((v + 0.01) * 8_388_608.0).round() / 8_388_608.0).collect();
    let mut s = Scan::new(FS as u32, 2);
    x.chunks(1001).for_each(|b| s.push(&[b, b]));
    let (r, _) = s.finish();
    println!("{r:#?}");
    near("true peak", r.true_peak_db, db(0.51), 0.001);
    near("RMS", r.rms_db, 10.0 * (0.125f64 + 0.0001).log10(), 0.001);
    near("loudest 50 ms", r.peak_rms_db, r.rms_db, 0.05);
    near("offset", r.dc, 0.01, 1e-5);
    assert!(r.word_bits == Some(24) && r.frames == x.len() as u64 && r.incidents == 0 && !r.needs_apodizing() && r.clipped_runs == 0);
    near("gain to -18 LUFS", r.gain_db(-18.0, -1.0).unwrap(), -18.0 - r.integrated_lufs.unwrap(), 1e-12);
    near("gain held by the peak", r.gain_db(0.0, -1.0).unwrap(), -1.0 - r.true_peak_db, 1e-12);
    let (none, _) = Scan::new(44_100, 2).finish();
    assert!(none.integrated_lufs.is_none() && none.incidents == 0);
    let mut s = Scan::new(44_100, 1);
    s.push(&[&[f64::NAN, 1e300, 0.1]]);
    assert_eq!((s.finish().0.bad_samples), 2);
}

#[test]
fn meters_read_a_sine() {
    let mut m = LevelMeter::new(48_000);
    m.push(&sine(48_000, 1000.0, 1.0, 144_000));
    near("hold", m.levels().hold_db, 0.0, 1e-9);
    near("swing", m.levels().swing_db, 0.0, 1e-9);
    near("RMS", m.levels().rms_db, -3.0103, 0.001);
    let offset: Vec<f64> = sine(48_000, 1000.0, 0.25, 480_000).iter().map(|v| v + 0.5).collect();
    m.push(&offset);
    near("hold with offset", m.levels().hold_db, db(0.75), 1e-6);
    near("swing with offset", m.levels().swing_db, db(0.25), 1e-6);
    // 1.5 s hold, then 20 dB in 1.7 s
    m.push(&vec![0.0; 48_000 * 32 / 10]);
    near("after 3.2 s of silence", m.levels().hold_db, db(0.75) - 20.0, 0.2);
}

#[test]
fn spectrogram_shows_300_db() {
    let mut s = Spectrogram::new(192_000, Word::Float64);
    let hz = s.bin_hz(192_000) * 1000.0;
    let x: Vec<f64> = (0..65_536).map(|i| (2.0 * PI * (i * 1000 % 16_384) as f64 / 16_384.0).sin()).collect();
    let mut last = Vec::new();
    let mut columns = 0;
    x.chunks(999).for_each(|b| s.push(b, |c| { last = c.to_vec(); columns += 1; }));
    let far = last.iter().enumerate().filter(|(i, _)| i.abs_diff(1000) > 60).map(|(_, v)| *v).fold(-400.0, f32::max);
    println!("{hz:.1} Hz: {:.4} dB; elsewhere at most {far:.1} dB; {columns} columns", last[1000]);
    assert!(last[1000].abs() < 1e-3 && far < -290.0 && columns == 16);
    assert!(s.shade(0.0) == 1.0 && s.shade(-300.0) == 0.0);
    assert_eq!(marks(192_000), [Mark::Base(24_000.0), Mark::Multiple(48_000.0), Mark::Multiple(96_000.0)]);
    assert!(Spectrogram::new(44_100, Word::Int(16)).floor_db() < -96.0);
}
