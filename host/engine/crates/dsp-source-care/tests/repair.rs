// SPDX-License-Identifier: MIT
mod common;
use common::*;
use dsp_api::Process;
use dsp_source_care::clip::PileUp;
use dsp_source_care::declip::{Declip, PeakLift};
use dsp_source_care::dsp::{db, db_power};
use dsp_source_care::edge_repair::EdgeRepair;

/// Error against the original, dB, over the samples a test picks.
fn error(y: &[f64], x: &[f64], pick: impl Fn(usize) -> bool) -> f64 {
    let (mut e, mut p) = (0.0, 0.0);
    for i in (0..x.len()).filter(|&i| pick(i)) {
        e += (y[i] - x[i]).powi(2);
        p += x[i] * x[i];
    }
    db_power(e / p)
}

fn peak(x: &[f64]) -> f64 {
    x.iter().fold(0.0, |m: f64, v| m.max(v.abs()))
}

fn round16(x: &[f64]) -> Vec<f64> {
    x.iter().map(|v| (v * 32768.0).round() / 32768.0).collect()
}

#[test]
fn declipping_comes_nearer_to_the_original() {
    for rate in [44_100, 96_000] {
        // a bass note under the music gives the tops the length they have in real clipped masters
        let bass = sine(rate, 55.0, 0.5, 20 * rate as usize);
        let x: Vec<f64> = music(rate, 20.0, 8).iter().zip(&bass).map(|(a, b)| a + b).collect();
        for over in [3.0, 6.0, 9.0] {
            let ceiling = peak(&x) * 10f64.powf(-over / 20.0);
            let cut = round16(&x.iter().map(|v| v.clamp(-ceiling, ceiling)).collect::<Vec<_>>());
            let y = aligned(Declip::new(rate), &cut);
            let clipped = |i: usize| x[i].abs() > ceiling;
            let (before, after) = (error(&cut, &x, clipped), error(&y, &x, clipped));
            let touched = (0..x.len()).filter(|&i| y[i] != cut[i] && cut[i].abs() < ceiling - 3.0 / 32768.0).count();
            println!("{rate} Hz, {over} dB over: {} samples cut, error {before:.1} -> {after:.1} dB, {touched} others touched", (0..x.len()).filter(|&i| clipped(i)).count());
            assert!(after <= before + 1e-9 && touched == 0);
            // at 3 dB too few tops are three samples long to prove a ceiling: then the file stays as it is
            assert!(over < 6.0 || after < before - 0.5);
            assert!(peak(&y) <= 2.001 * ceiling);
        }
    }
}

#[test]
fn clean_files_pass_unchanged() {
    let x = round16(&halve(&music(88_200, 10.0, 3), CLOSED.0, CLOSED.1));
    assert!(aligned(Declip::new(44_100), &x) == x);
    assert!(aligned(EdgeRepair::new(44_100, 22_050.0).unwrap(), &x) == x);
    let mut p = PileUp::new(44_100);
    p.push(&x);
    assert!(p.limiting().is_none());
}

#[test]
fn a_dithered_sine_at_a_high_rate_passes_unchanged() {
    // its top is as flat as three samples can be without having been cut
    let mut rng = Rng(8);
    let x: Vec<f64> = sine(384_000, 997.0, 0.9999, 768_000).iter()
        .map(|v| ((v * 32768.0 + 0.5 * (rng.even() + rng.even())).round() / 32768.0).min(32767.0 / 32768.0)).collect();
    assert!(aligned(Declip::new(384_000), &x) == x);
}

#[test]
fn a_ceiling_that_the_music_passes_is_none() {
    // the quiet beginning was cut at 0.2, the rest is whole and louder
    let quiet: Vec<f64> = music(96_000, 6.0, 8).iter().map(|v| v.clamp(-0.2, 0.2)).collect();
    let loud: Vec<f64> = music(96_000, 6.0, 9).iter().map(|v| 1.3 * v).collect();
    let x = round16(&[quiet, loud].concat());
    let y = aligned(Declip::new(96_000), &x);
    let changed = |r: std::ops::Range<usize>| r.filter(|&i| x[i] != y[i]).count();
    assert!(changed(0..576_000) > 100 && changed(578_000..x.len()) == 0, "{} {}", changed(0..576_000), changed(578_000..x.len()));
}

#[test]
fn edge_repair_empties_the_top_only_at_incidents() {
    let x = halve(&music(88_200, 10.0, 4), FOLDS.0, FOLDS.1);
    let mut repair = EdgeRepair::new(44_100, 22_050.0).unwrap();
    let mut y = x.clone();
    y.resize(x.len() + repair.delay(), 0.0);
    repair.process(&mut y);
    y.drain(..repair.delay());
    let mut top = dsp_source_care::dsp::lowpass(801, 0.4805, 100.0); // what is left above 21.2 kHz
    top.iter_mut().for_each(|t| *t = -*t);
    top[400] += 1.0;
    let high = |x: &[f64]| -> Vec<f64> { (0..x.len() - 801).map(|i| top.iter().zip(&x[i..]).map(|(a, b)| a * b).sum()).collect() };
    let (hx, hy) = (high(&x), high(&y));
    // hits at every quarter second, 40 ms after the start of each
    let at_hits = |h: &[f64]| (4..36).map(|k| power(&h[k * 11_025 - 400..k * 11_025])).sum::<f64>();
    // the hits die away within 150 ms: 30 to 60 ms before the next one nothing may be touched
    assert!((4..36).all(|k| (k * 11_025 - 2600..k * 11_025 - 1300).all(|i| x[i] == y[i])));
    let changed = x.iter().zip(&y).filter(|(a, b)| a != b).count() as f64 / x.len() as f64;
    let gain = db_power(at_hits(&hy) / at_hits(&hx));
    println!("{} incidents, top at the hits {gain:.0} dB, {:.0} % of the samples touched", repair.repaired(), 100.0 * changed);
    assert!((36..=42).contains(&repair.repaired()) && gain < -30.0 && changed < 0.7);
}

#[test]
fn peak_lift_undoes_part_of_a_limiter() {
    // ducks of 3 ms around every peak over the ceiling
    let x = music(44_100, 30.0, 9);
    let ceiling = 0.62 * peak(&x);
    let mut gain = vec![1.0f64; x.len()];
    for (i, v) in x.iter().enumerate().filter(|(_, v)| v.abs() > ceiling) {
        for j in i.saturating_sub(64)..(i + 65).min(x.len()) {
            let w = 0.5 + 0.5 * (std::f64::consts::PI * (j as f64 - i as f64) / 64.0).cos();
            gain[j] = gain[j].min(1.0 - w * (1.0 - ceiling / v.abs()));
        }
    }
    let limited: Vec<f64> = x.iter().zip(&gain).map(|(v, g)| v * g).collect();
    let mut p = PileUp::new(44_100);
    p.push(&limited);
    let what = p.limiting().expect("the crowd at the ceiling is there");
    let y = aligned(PeakLift::new(44_100, what), &limited);
    let ducked = |i: usize| gain[i] < 0.999;
    let (before, after) = (error(&limited, &x, ducked), error(&y, &x, ducked));
    println!("ceiling {:.2} dB (true {:.2}), lift {:.2} dB, error {before:.1} -> {after:.1} dB", db(what.ceiling), db(ceiling), what.mean_excess_db);
    assert!((db(what.ceiling) - db(ceiling)).abs() < 0.06 && after < before - 0.3);
}

#[test]
fn repeating_sounds_carry_no_limiter_mark() {
    let marked = |x: &[f64]| {
        let mut p = PileUp::new(44_100);
        p.push(x);
        p.limiting().is_some()
    };
    assert!(!marked(&sine(44_100, 997.0, 0.9, 1_323_000)) && !marked(&sine(44_100, 50.0, 0.9, 1_323_000)));
    // a drum machine: the same kick and hat every half second, for a minute
    let mut rng = Rng(3);
    let hat: Vec<f64> = (0..2000).map(|i| 0.05 * rng.gauss() * (-i as f64 / 400.0).exp()).collect();
    let drums: Vec<f64> = (0..60 * 44_100).map(|i| {
        let (n, t) = (i % 22_050, (i % 22_050) as f64 / 44_100.0);
        let kick = 0.8 * (2.0 * std::f64::consts::PI * (48.0 * t + 2.7 * (1.0 - (-t / 0.03).exp()))).sin() * (-t / 0.12).exp();
        kick + hat.get((n + 11_025) % 22_050).unwrap_or(&0.0)
    }).collect();
    assert!(!marked(&drums));
    // a synthesizer: every peak the same but for its sign
    let saw: Vec<f64> = (0..1_323_000).map(|i| 0.4 * (2.0 * (i as f64 * 110.0 / 44_100.0).fract() - 1.0)).collect();
    let square: Vec<f64> = (0..1_323_000).map(|i| if (i as f64 * 50.0 / 44_100.0).fract() < 0.5 { 0.5 } else { -0.5 }).collect();
    assert!(!marked(&saw) && !marked(&square));
}

#[test]
fn a_clipped_file_is_not_called_limited() {
    let bass = sine(44_100, 55.0, 0.5, 20 * 44_100);
    let x: Vec<f64> = music(44_100, 20.0, 8).iter().zip(&bass).map(|(a, b)| a + b).collect();
    let ceiling = 0.4 * peak(&x);
    let cut: Vec<f64> = x.iter().map(|v| v.clamp(-ceiling, ceiling)).collect();
    let mut p = PileUp::new(44_100);
    p.push(&cut);
    assert!(p.limiting().is_some(), "the crowd of peaks alone would mislead");
    let mut s = dsp_source_care::scan::Scan::new(44_100, 1);
    s.push(&[&cut]);
    let report = s.finish().0;
    assert!(report.clipped_runs > 10 && report.limiting.is_none());
}

#[test]
fn a_full_band_that_folds_nothing_is_not_repaired() {
    let hi = music(88_200, 12.0, 14);
    for ((pass, stop), folds) in [(FOLDS, true), ((0.485, 0.4995), false), (CLOSED, false)] {
        let x = halve(&hi, pass, stop);
        let mut s = dsp_source_care::scan::Scan::new(44_100, 1);
        s.push(&[&x]);
        assert_eq!(s.finish().0.folded_edge(), folds.then_some(22_050.0));
    }
}

#[test]
fn an_edge_outside_the_file_is_refused() {
    assert!(EdgeRepair::new(44_100, 24_000.0).is_none() && EdgeRepair::new(44_100, f64::NAN).is_none() && EdgeRepair::new(96_000, 22_050.0).is_some());
}

#[test]
fn repairs_are_well_behaved() {
    let x = music(44_100, 2.0, 5);
    let ceiling = 0.4 * peak(&x);
    let cut: Vec<f64> = x.iter().map(|v| v.clamp(-ceiling, ceiling)).collect();
    well_behaved(|| Declip::new(44_100), &cut);
    well_behaved(|| EdgeRepair::new(44_100, 22_050.0).unwrap(), &x);
    well_behaved(|| PeakLift::new(44_100, dsp_source_care::clip::Limiting { ceiling, mean_excess_db: 1.0 }), &cut);
}
