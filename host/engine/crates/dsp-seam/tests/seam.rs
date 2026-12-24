// SPDX-License-Identifier: MIT
//! Changes of the filter under running music.
use dsp_api::{Fir, Phase, Resampler};
use dsp_seam::{Next, Seam};
use std::f64::consts::{PI, TAU};

/// A windowed sinc that closes at `edge` times half the source rate.
fn low_pass(ratio: usize, half: usize, edge: f64) -> Fir {
    let c = (half * ratio) as f64;
    let mut taps: Vec<f64> = (0..=2 * half * ratio).map(|i| {
        let (t, w) = (i as f64 - c, TAU * i as f64 / (2.0 * c));
        let x = PI * edge * t / ratio as f64;
        (if t == 0.0 { 1.0 } else { x.sin() / x }) * (0.35875 - 0.48829 * w.cos() + 0.14128 * (2.0 * w).cos() - 0.01168 * (3.0 * w).cos())
    }).collect();
    let g = ratio as f64 / taps.iter().sum::<f64>();
    taps.iter_mut().for_each(|t| *t *= g);
    Fir { name: "test", up: ratio as u32, down: 1, taps, centre: c, phase: Phase::Linear }
}
fn filter(f: &Fir) -> Option<Box<dyn Resampler>> {
    dsp_convolver::resamplers(f, 1).unwrap().pop()
}
fn next(f: &Fir, fade: usize, reserve: usize) -> Next {
    Next::new(filter(f), f.up as usize, f.down as usize, fade, reserve)
}
/// The plain sum, with the delay taken off, as long as `x` times the ratio.
fn exact(f: &Fir, x: &[f64]) -> Vec<f64> {
    let (up, down, c) = (f.up as usize, f.down as i64, f.centre as i64);
    (0..(x.len() * up).div_ceil(f.down as usize) as i64).map(|m| {
        let m = m * down + c;
        let first = ((m - f.taps.len() as i64 + 1).max(0) as usize).div_ceil(up);
        let last = (m as usize / up).min(x.len() - 1);
        (first..=last).map(|i| x[i] * f.taps[m as usize - i * up]).sum()
    }).collect()
}
fn feed(s: &mut Seam, x: &[f64], piece: usize, y: &mut Vec<f64>) {
    for p in x.chunks(piece) { s.feed(p, y); }
}
fn worst(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    20.0 * a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(1e-300, f64::max).log10()
}
fn tone(n: usize, hz: f64, rate: f64) -> Vec<f64> {
    (0..n).map(|i| 0.5 * (TAU * hz * i as f64 / rate + 0.7).sin()).collect()
}

#[test]
fn without_a_change_it_is_the_filter() {
    let f = low_pass(4, 40, 0.9);
    let x = tone(3000, 1000.0, 44_100.0);
    for piece in [1, 7, 512, 3000] {
        let (mut s, mut y) = (Seam::new(next(&f, 0, 1000)), Vec::new());
        for _ in 0..2 {                                        // the second time after `end`
            y.clear();
            feed(&mut s, &x, piece, &mut y);
            s.end(&mut y);
            assert!(worst(&y, &exact(&f, &x)) < -280.0);
        }
    }
    let (mut s, mut y) = (Seam::new(Next::new(None, 1, 1, 0, 100)), Vec::new());
    feed(&mut s, &x, 77, &mut y);
    s.end(&mut y);
    assert!(y == x, "without a filter every sample is the source's own");
}

/// The same filter takes over from itself: nothing may change, at once or slowly, wherever it happens.
#[test]
fn the_same_filter_leaves_no_trace() {
    let f = low_pass(4, 60, 0.95);
    let x = tone(6000, 3100.0, 44_100.0);
    let want = exact(&f, &x);
    for fade in [0, 882] { for at in [1, 200, 2500] {
        let (mut s, mut y) = (Seam::new(next(&f, 0, 400)), Vec::new());
        feed(&mut s, &x[..at], 333, &mut y);
        assert!(s.change(next(&f, fade, 400)).is_ok());
        assert!(s.is_changing());
        feed(&mut s, &x[at..], 333, &mut y);
        s.end(&mut y);
        assert!(worst(&y, &want) < -270.0, "fade {fade} at {at}: {}", worst(&y, &want));
        assert!(s.take_retired().is_some());
    } }
}

/// Two tracks of different rates: the exact answer is the sum of both, each filtered by itself.
#[test]
fn tracks_of_two_rates_are_joined_exactly() {
    let (slow, fast) = (low_pass(16, 50, 0.95), low_pass(8, 80, 0.6));
    let (a, b) = (tone(2000, 440.0, 44_100.0), tone(4000, 440.0, 88_200.0));
    let mut want = exact(&slow, &[&a[..], &[0.0; 100]].concat());
    want.resize((a.len() * 16) + b.len() * 8, 0.0);
    let after = exact(&fast, &[&[0.0; 200][..], &b].concat());
    want[a.len() * 16 - 200 * 8..].iter_mut().zip(&after).for_each(|(w, x)| *w += x);
    let (mut s, mut y) = (Seam::new(next(&slow, 0, 1600)), Vec::new());
    feed(&mut s, &a, 500, &mut y);
    assert!(s.change(next(&fast, 0, 1600)).is_ok());
    feed(&mut s, &b, 500, &mut y);
    s.end(&mut y);
    let found = worst(&y, &want);
    println!("join of two rates: {found:.0} dB");
    assert!(found < -270.0);
}

/// Another filter under a tone. What it adds away from the tone, against the same change at once.
#[test]
fn another_filter_is_not_heard() {
    let (sharp, gentle) = (low_pass(4, 200, 0.95), low_pass(4, 16, 0.6));
    let x = tone(20_000, 1000.0, 44_100.0);
    let fault = |fade| {
        let (mut s, mut y) = (Seam::new(next(&sharp, 0, 3528)), Vec::new());
        feed(&mut s, &x[..10_003], 441, &mut y);
        assert!(s.change(next(&gentle, fade, 3528)).is_ok());
        if fade > 0 {
            assert!(s.change(next(&gentle, fade, 3528)).is_err(), "one change at a time");
        }
        feed(&mut s, &x[10_003..], 441, &mut y);
        s.end(&mut y);
        assert_eq!(y.len(), 80_000);
        // Both filters leave the tone alone, so the output must be the tone.
        let want = tone(80_000, 1000.0, 176_400.0).iter().enumerate().map(|(i, _)| 0.5 * (TAU * 1000.0 * i as f64 / 176_400.0 + 0.7).sin()).collect::<Vec<_>>();
        worst(&y[20_000..60_000], &want[20_000..60_000])
    };
    let (slow, hard) = (fault(882), fault(0));
    println!("sharp to gentle under a tone: {slow:.0} dB over 20 ms, {hard:.0} dB at once");
    assert!(slow < -100.0 && slow < hard - 20.0);
}

/// Everything adds up when changes, ends and restarts come at any moment.
#[test]
fn every_sample_is_accounted_for() {
    let filters = [low_pass(4, 20, 0.8), low_pass(4, 90, 0.95)];
    let mut r = 12345u32;
    let mut random = |n: u32| { r = r.wrapping_mul(1664525).wrapping_add(1013904223); (r >> 8) % n };
    let (mut s, mut fed) = (Seam::new(next(&filters[0], 0, 300)), 0);
    let mut y = Vec::new();
    for _ in 0..3000 {
        match random(20) {
            0 => { s.take_retired(); let _ = s.change(next(&filters[random(2) as usize], random(500) as usize, 300)); }
            1 => { s.end(&mut y); assert_eq!(y.len(), fed * 4); y.clear(); fed = 0; }
            2 if random(4) == 0 => { s.restart(); y.clear(); fed = 0; }
            _ => { let n = random(300) as usize; s.feed(&vec![1.0; n], &mut y); fed += n; assert!(y.len() <= fed * 4); }
        }
        assert!(y.iter().all(|v| v.abs() < 2.0));
    }
}

/// Between the families an input sample is no whole number of outputs. The same filter takes over from itself, wherever it happens.
#[test]
fn any_ratio_and_any_place() {
    for (up, down, half) in [(160, 147, 24), (147, 160, 24), (320, 147, 24), (1, 2, 60), (2560, 147, 8)] {
        let mut f = low_pass(up.max(down), half, 0.9);
        let g = up as f64 / f.taps.iter().sum::<f64>();
        f.taps.iter_mut().for_each(|t| *t *= g);
        (f.up, f.down) = (up as u32, down as u32);
        let x = tone(3000, 2100.0, 44_100.0);
        let want = exact(&f, &x);
        for (fade, at) in [(0, 1), (0, 1477), (441, 40), (441, 1500)] {
            let (mut s, mut y) = (Seam::new(next(&f, 0, 200)), Vec::new());
            feed(&mut s, &x[..at], 333, &mut y);
            assert!(s.change(next(&f, fade, 200)).is_ok());
            feed(&mut s, &x[at..], 100, &mut y);
            s.end(&mut y);
            assert!(worst(&y, &want) < -260.0, "{up}/{down}, fade {fade} at {at}: {}", worst(&y, &want));
        }
    }
}

/// A filter that rings ten times as long as the reserve: the fade waits until it can begin, and the old one rings out in full.
/// Then the output is the exact sum of both, each with its share of the music.
#[test]
fn long_ringing_is_kept() {
    let (long, short, reserve, fade) = (low_pass(4, 3000, 0.999), low_pass(4, 20, 0.7), 1200, 600);
    let mut r = 99u32;
    let x: Vec<f64> = (0..30_000).map(|_| { r = r.wrapping_mul(1664525).wrapping_add(1013904223); r as f64 / u32::MAX as f64 - 0.5 }).collect();
    let rings = long.centre as usize - long.taps.iter().position(|t| t.abs() > 1e-7).unwrap();
    for (a, b, wait) in [(&long, &short, 0), (&short, &long, (rings - reserve).div_ceil(4))] {
        let (mut s, mut y) = (Seam::new(next(a, 0, reserve)), Vec::new());
        feed(&mut s, &x[..12_000], 441, &mut y);
        assert!(s.change(next(b, fade, reserve)).is_ok());
        feed(&mut s, &x[12_000..], 441, &mut y);
        assert!(!s.is_changing());
        s.end(&mut y);
        let weight = |i: usize| { let t = (i as f64 - (12_000 + wait) as f64) / fade as f64; let t = t.clamp(0.0, 1.0); t * t * t * (t * (6.0 * t - 15.0) + 10.0) };
        let new: Vec<f64> = x.iter().enumerate().map(|(i, x)| x * weight(i)).collect();
        let old: Vec<f64> = x.iter().zip(&new).map(|(x, n)| x - n).collect();
        let want: Vec<f64> = exact(a, &old).iter().zip(&exact(b, &new)).map(|(a, b)| a + b).collect();
        println!("long ringing: {:.0} dB", worst(&y, &want));
        assert!(worst(&y, &want) < -130.0, "{}", worst(&y, &want));
    }
}

/// The retired filter is as good as new: back and forth without another design.
#[test]
fn back_and_forth() {
    let (a, b) = (low_pass(4, 40, 0.9), low_pass(4, 90, 0.95));
    let x = tone(20_000, 1000.0, 44_100.0);
    let (mut s, mut y, mut other) = (Seam::new(next(&a, 0, 800)), Vec::new(), Some(next(&b, 441, 800)));
    for part in x.chunks(2500) {
        if let Some(mut n) = other.take() {
            n.fade = 441;
            assert!(s.change(n).is_ok());
        }
        feed(&mut s, part, 441, &mut y);
        other = s.take_retired();
        assert!(other.is_some());
    }
    s.end(&mut y);
    let want: Vec<f64> = (0..80_000).map(|i| 0.5 * (TAU * 1000.0 * i as f64 / 176_400.0 + 0.7).sin()).collect();
    assert!(worst(&y[2000..78_000], &want[2000..78_000]) < -100.0, "{}", worst(&y[2000..78_000], &want[2000..78_000]));
    assert!(s.change(next(&a, 0, 799)).is_err(), "made with a smaller reserve");
}

/// Without a filter a broken sample becomes silence, and the samples beside it stay as they are; during a change too.
#[test]
fn broken_samples_do_not_pass_the_bypass() {
    let mut x = tone(6000, 1000.0, 44_100.0);
    let broken = [(100, f64::NAN), (101, f64::INFINITY), (102, f64::NEG_INFINITY), (103, 1e300), (104, 1e-310), (3100, f64::NAN), (3101, f64::INFINITY)];
    let mut want = x.clone();
    for (at, value) in broken {
        (x[at], want[at]) = (value, 0.0);
    }
    let (mut s, mut y) = (Seam::new(Next::new(None, 1, 1, 0, 100)), Vec::new());
    feed(&mut s, &x[..3000], 77, &mut y);
    assert!(s.change(Next::new(None, 1, 1, 441, 100)).is_ok());
    feed(&mut s, &x[3000..], 77, &mut y);
    s.end(&mut y);
    assert_eq!(y.len(), x.len());
    assert!(y[..3000] == want[..3000], "outside a change the good samples are the source's own");
    assert!(worst(&y, &want) < -300.0, "{}", worst(&y, &want));
}
