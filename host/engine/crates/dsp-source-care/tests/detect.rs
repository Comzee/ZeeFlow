// SPDX-License-Identifier: MIT
mod common;
use common::*;
use dsp_source_care::band::Top;
use dsp_source_care::clip::ClipFinder;
use dsp_source_care::edge::{EdgeCounter, NEEDS_APODIZING};
use dsp_source_care::scan::{Report, Scan};

fn count(rate: u32, x: &[f64]) -> u64 {
    let mut c = EdgeCounter::new(rate);
    c.push(x, |_| {});
    c.total()
}

fn scan(rate: u32, x: &[f64]) -> Report {
    let mut s = Scan::new(rate, 1);
    x.chunks(10_000).for_each(|b| s.push(&[b]));
    s.finish().0
}

/// Doubles the rate with a steep filter closed just above the old edge.
fn double(x: &[f64]) -> Vec<f64> {
    let h = dsp_source_care::dsp::lowpass(601, 0.2535, 110.0);
    (0..2 * x.len()).map(|n| {
        h.iter().enumerate().filter(|(k, _)| (n + 300 + k) % 2 == 0).map(|(k, c)| {
            let i = (n + 300).wrapping_sub(k) / 2;
            if n + 300 >= k { 2.0 * c * x.get(i).copied().unwrap_or(0.0) } else { 0.0 }
        }).sum()
    }).collect()
}

#[test]
fn counts_what_a_folding_converter_leaves_and_nothing_else() {
    for rate in [44_100, 48_000] {
        // 12 s with 47 hits
        let hi = music(2 * rate, 12.0, 11);
        let folded = count(rate, &halve(&hi, FOLDS.0, FOLDS.1));
        let closed = count(rate, &halve(&hi, CLOSED.0, CLOSED.1));
        println!("{rate}: folding converter {folded}, closed one {closed}, of 47 hits");
        assert!((40..=50).contains(&folded) && closed == 0);
        assert!(folded > NEEDS_APODIZING);
    }
}

#[test]
fn finds_the_old_edge_in_an_upsampled_file() {
    let hi = music(88_200, 12.0, 12);
    let low = halve(&hi, FOLDS.0, FOLDS.1);
    let r = scan(88_200, &double(&low));
    println!("upsampled: {} at {} Hz, {:?}", r.incidents, r.incident_edge_hz, r.top);
    assert!(r.incidents >= 35 && r.incident_edge_hz == 22_050.0);
    assert_eq!(r.top, Top::Upsampled { from_hz: 44_100.0 });
    let clean = scan(88_200, &double(&halve(&hi, CLOSED.0, CLOSED.1)));
    assert_eq!(clean.incidents, 0);
}

#[test]
fn steady_noise_and_tones_are_no_incidents() {
    let mut rng = Rng(4);
    let n = 44_100 * 120;
    let white: Vec<f64> = (0..n).map(|_| 0.1 * rng.gauss()).collect();
    let dither: Vec<f64> = (0..n).map(|_| (0.5 * (rng.even() + rng.even())).round() / 32768.0).collect();
    let (a, b, c) = (count(44_100, &white), count(44_100, &dither), count(44_100, &sine(44_100, 21_900.0, 0.5, n / 4)));
    println!("two minutes of white noise {a}, of 16-bit dither {b}; tone at 21.9 kHz {c}");
    assert!(a <= 2 && b <= 2 && c <= 1);
}

#[test]
fn count_does_not_depend_on_blocks_and_survives_bad_input() {
    let mut x = halve(&music(88_200, 4.0, 5), FOLDS.0, FOLDS.1);
    let whole = count(44_100, &x);
    let mut c = EdgeCounter::new(44_100);
    let mut rng = Rng(1);
    for _ in 0..2 {
        c.reset();
        let mut at = 0;
        while at < x.len() {
            let n = ((rng.next() % 999) as usize).min(x.len() - at);
            c.push(&x[at..at + n], |_| {});
            at += n;
        }
        assert_eq!(c.total(), whole);
    }
    x[5000] = f64::NAN;
    x[5001] = f64::INFINITY;
    c.push(&x, |s| assert!(s.level_db.is_finite()));
    assert!(c.total() > whole);
}

#[test]
fn classes_of_the_top_band() {
    let hi = music(88_200, 12.0, 13);
    let top = |p: f64, s: f64| scan(44_100, &halve(&hi, p, s)).top;
    assert_eq!(top(FOLDS.0, FOLDS.1), Top::Open);
    assert_eq!(top(0.485, 0.4995), Top::Clean);
    assert!(matches!(top(0.36, 0.38), Top::Empty { above_hz } if (above_hz - 16_300.0).abs() < 500.0));
    assert_eq!(scan(88_200, &hi).top, Top::Extended);
    assert_eq!(scan(44_100, &vec![0.0; 200_000]).top, Top::Unknown);
    let mut rng = Rng(8);
    let noise: Vec<f64> = (0..441_000).map(|_| (0.5 * (rng.even() + rng.even())).round() / 32768.0).collect();
    assert_eq!(scan(44_100, &noise).top, Top::Unknown, "dither says nothing of the filter before it");
}

#[test]
fn clipping_is_found_and_natural_tops_are_not() {
    let x = music(44_100, 30.0, 6);
    let peak = x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let runs = |x: &[f64]| {
        let mut c = ClipFinder::new(44_100);
        c.push(x, |_| {});
        c.runs()
    };
    let round16 = |x: &[f64]| x.iter().map(|v| (v * 32768.0).round() / 32768.0).collect::<Vec<_>>();
    assert_eq!(runs(&x), 0);
    assert_eq!(runs(&round16(&x)), 0);
    for hz in [20.0, 50.0, 997.0] {
        assert_eq!(runs(&round16(&sine(44_100, hz, 0.9, 441_000))), 0, "{hz} Hz");
    }
    // a square wave is flat but not clipped
    let square: Vec<f64> = (0..44_100).map(|i| if i / 40 % 2 == 0 { 0.8 } else { -0.8 }).collect();
    assert_eq!(runs(&square), 0);
    let cut: Vec<f64> = x.iter().map(|v| v.clamp(-0.4 * peak, 0.4 * peak)).collect();
    // the truth: stretches of three or more samples over the ceiling
    let mut truth = 0;
    let mut len = 0;
    for v in x.iter().chain([&0.0]) {
        if v.abs() > 0.4 * peak { len += 1 } else { truth += (len >= 3) as u64; len = 0 }
    }
    let (plain, words) = (runs(&cut), runs(&round16(&cut)));
    println!("{truth} tops of 3 samples or more were cut; found {plain}, after rounding to 16 bits {words}");
    assert!(truth > 20 && plain * 100 >= truth * 90 && words * 100 >= truth * 90 && plain <= truth);
}

#[test]
fn flat_places_in_noise_are_no_clipping() {
    // three samples in a row are equal by chance, but not again and again at one level
    let mut rng = Rng(9);
    for rate in [44_100, 192_000, 768_000] {
        let x: Vec<f64> = sine(rate, 1000.0, 0.1, 6 * rate as usize).iter().map(|v| v + 0.003 * rng.gauss()).collect();
        let mut c = ClipFinder::new(rate);
        c.push(&x, |_| {});
        assert_eq!((c.runs(), c.samples(), c.is_proven()), (0, 0, false), "{rate}");
    }
}
