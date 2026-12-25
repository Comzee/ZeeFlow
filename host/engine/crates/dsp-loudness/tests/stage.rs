// SPDX-License-Identifier: MIT
//! What the stage does when nothing is wrong: the plain volume where it should be one, the curve below it, no clicks, no surprise by block size.
mod common;
use common::{Rng, level};
use dsp_api::{Level, Loudest, Process, VolumeStage};
use dsp_level::volume::Volume;
use dsp_loudness::{Curve, Stage};
use std::f64::consts::TAU;

fn noise(n: usize, seed: u64) -> Vec<f64> {
    let mut r = Rng(seed);
    (0..n).map(|_| 2.0 * r.unit() - 1.0).collect()
}
fn tone(hz: f64, rate: u32, n: usize) -> Vec<f64> {
    (0..n).map(|i| 0.5 * (TAU * hz * i as f64 / rate as f64).sin()).collect()
}

/// At and above the reference, and without one: the volume of dsp-level to the last bit, through any commands.
#[test]
fn above_the_reference_it_is_the_plain_volume_bit_for_bit() {
    for (seed, reference_db) in [(1, None), (2, Some(-30.0)), (3, Some(-300.0))] {
        let mut r = Rng(seed);
        let gain = |v: f64| if v == 0.0 { 1.0 } else { 10f64.powf(v / 20.0) };
        let (mut a, mut b) = (Stage::new(48_000), Volume::new(48_000, 1.0));
        a.jump(Level { volume_db: 0.0, reference_db, ceiling_db: 0.0 });
        for i in 0..400 {
            if r.below(3) == 0 {
                let v = if r.below(4) == 0 { 0.0 } else { -30.0 * r.unit() };
                a.set(Level { volume_db: v, reference_db, ceiling_db: 0.0 });
                b.set_gain(gain(v));
            }
            let x = noise(r.below(900), i + 7);
            let (mut p, mut q) = (x.clone(), x);
            a.process(&mut p);
            b.process(&mut q);
            assert!(p.iter().zip(&q).all(|(p, q)| p == q), "block {i}");
        }
    }
}

#[test]
fn at_full_volume_nothing_touches_the_samples() {
    let x = noise(10_000, 3);
    let mut y = x.clone();
    let mut s = Stage::new(44_100);
    s.jump(level(0.0, 0.0, 0.0));
    s.process(&mut y);
    assert_eq!(x, y);
    assert!(s.is_plain() && s.now().gain == 1.0);
}

/// The same commands at the same samples, in blocks of other lengths: the same bits.
#[test]
fn block_lengths_do_not_matter() {
    let n = 60_000;
    let x = noise(n, 9);
    let run = |seed: u64| {
        let mut r = Rng(seed);
        let mut s = Stage::new(44_100);
        s.jump(level(-20.0, -5.0, 0.0));
        let mut y = x.clone();
        // Commands at fixed places, with blocks of any length in between.
        for (k, part) in y.chunks_mut(1500).enumerate() {
            s.set(level(-(((k * 17) % 50) as f64), -5.0, 0.0));
            let mut rest = part;
            while !rest.is_empty() {
                let m = if seed == 0 { rest.len() } else { (1 + r.below(700)).min(rest.len()) };
                let (now, later) = rest.split_at_mut(m);
                s.process(now);
                rest = later;
            }
        }
        y
    };
    let whole = run(0);
    for seed in 1..6 {
        assert!(whole == run(seed), "seed {seed}");
    }
}

/// Measured with tones, against the analog filters written out here once more, by themselves.
#[test]
fn the_response_is_the_curve_at_every_rate() {
    let analog = |hz: f64, drop: f64| {
        // 1 + l / (1 + jx) + h (q^2 + 0.2 q), q = jy / (1 + jy)
        let (l, h) = ((0.23 * drop).min(10f64.powf(drop / 20.0) - 1.0), 0.09 * drop);
        let (x, y) = (hz / 30.0, hz / 8000.0);
        let (lr, li) = (l / (1.0 + x * x), -l * x / (1.0 + x * x));
        let (r, i) = (y * y / (1.0 + y * y), y / (1.0 + y * y));
        20.0 * (1.0 + lr + h * (r * r - i * i + 0.2 * r)).hypot(li + h * (2.0 * r * i + 0.2 * i)).log10()
    };
    let mut worst = 0.0f64;
    for rate in [44_100, 48_000, 96_000, 192_000, 705_600] {
        for drop in [5.0, 10.0, 20.0, 40.0] {
            for hz in [20.0, 50.0, 100.0, 315.0, 1000.0, 4000.0, 8000.0, 12_500.0, 16_000.0, 20_000.0] {
                let l = level(-10.0 - drop, -10.0, 0.0);
                let mut s = Stage::new(rate);
                s.jump(l);
                let n = rate as usize / 2;
                let mut y = tone(hz, rate, n);
                s.process(&mut y);
                // Whole periods at the end, against sine and cosine.
                let m = (((0.2 * hz).floor() / hz) * rate as f64).round() as usize;
                let (mut re, mut im) = (0.0, 0.0);
                for (i, v) in y.iter().enumerate().skip(n - m) {
                    let (sin, cos) = (TAU * hz * i as f64 / rate as f64).sin_cos();
                    re += v * cos;
                    im += v * sin;
                }
                let got = 20.0 * (re.hypot(im) * 2.0 / m as f64 / 0.5).log10() + 10.0 + drop;
                let told = 20.0 * Curve::new(rate).response(hz, l).log10() + 10.0 + drop;
                assert!((got - told).abs() < 0.02, "{rate} Hz, {hz} Hz, {drop} dB down: {got} measured, {told} told");
                worst = worst.max((got - analog(hz, drop)).abs());
                assert!((got - analog(hz, drop)).abs() < 0.35, "{rate} Hz, {hz} Hz, {drop} dB down: {got}, analog {}", analog(hz, drop));
            }
        }
    }
    println!("largest distance from the analog curve: {worst:.2} dB");
}

/// Energy of `y` above `hz`, by a steep filter: what is heard as a click of a low tone whose level changes.
fn above(y: &[f64], hz: f64, rate: u32) -> f64 {
    let a = (-TAU * hz / rate as f64).exp();
    let mut y = y.to_vec();
    for _ in 0..8 {
        let (mut last, mut out) = (y[0], 0.0);
        for v in &mut y {
            out = a * (out + *v - last);
            last = *v;
            *v = out;
        }
    }
    // Behind the start of the tone itself.
    y[rate as usize / 2..].iter().fold(0.0f64, |m, v| m.max(v.abs()))
}

/// A tone at 50 Hz through a jump of 40 dB and back: no more above 1 kHz than -100 dB, and no more than the plain volume makes.
#[test]
fn no_clicks() {
    let rate = 48_000;
    let through = |reference_db: Option<f64>| {
        let mut s = Stage::new(rate);
        let l = |v| Level { volume_db: v, reference_db, ceiling_db: 0.0 };
        s.jump(l(-40.0));
        let mut y = tone(50.0, rate, 3 * rate as usize);
        for (part, v) in y.chunks_mut(rate as usize).zip([-40.0, 0.0, -40.0]) {
            s.set(l(v));
            s.process(part);
        }
        20.0 * above(&y, 1000.0, rate).log10()
    };
    let (plain, ours) = (through(None), through(Some(0.0)));
    println!("above 1 kHz, a 50 Hz tone at -6 dBFS, volume -40 to 0 dB and back: plain volume {plain:.1} dBFS, with loudness {ours:.1} dBFS");
    assert!(ours < -100.0 && ours < plain + 1.0);
}

/// Turned by a knob that sends a step every 10 ms, it follows and lands exactly on the last one.
#[test]
fn a_knob_ends_where_it_was_left() {
    let mut s = Stage::new(44_100);
    s.jump(level(-60.0, -10.0, 0.0));
    for i in 0..100 {
        s.set(level(-60.0 + 0.5 * i as f64, -10.0, 0.0));
        s.process(&mut [0.1; 441]);
    }
    s.set(level(-14.5, -10.0, 0.0));
    s.process(&mut vec![0.0; 44_100]);
    assert_eq!(s.now().gain, 10f64.powf(-14.5 / 20.0));
    let mut at_once = Stage::new(44_100);
    at_once.jump(level(-14.5, -10.0, 0.0));
    s.reset();
    let (mut a, mut b) = (noise(5000, 4), noise(5000, 4));
    s.process(&mut a);
    at_once.process(&mut b);
    assert_eq!(a, b);
}

/// What it says about the loudest sample of a block and of all to come, against the gain of every sample, while a knob goes up and down faster than
/// it follows: the loudest is then often neither at the start nor at the end.
#[test]
fn it_says_how_loud_it_is_and_will_be() {
    let mut r = Rng(11);
    let (mut a, mut b) = (Stage::new(32_000), Stage::new(32_000));
    let (mut told, mut between) = (a.coming(), 0);
    for _ in 0..3000 {
        if r.below(2) == 0 {
            let l = level(-50.0 * r.unit(), -10.0, -5.0);
            (a.set(l), b.set(l));
            told = a.coming();
        }
        let n = 1 + r.below(900);
        let whole = a.process(&mut vec![0.0; n]);
        let each: Vec<_> = (0..n).map(|_| b.process(&mut [0.0])).collect();
        let most = each.iter().fold(Loudest::default(), |m, l| m.or(*l));
        assert_eq!(whole, most);
        assert!(most.gain <= told.gain * (1.0 + 1e-12) && most.most <= told.most * (1.0 + 1e-12), "{most:?} came, {told:?} was told");
        between += (most.gain > 1.01 * each[0].gain.max(each[n - 1].gain)) as u32;
    }
    assert!(between > 20, "{between}");
    a.process(&mut vec![0.0; 32_000]);
    assert_eq!((a.coming(), a.now()), (a.now(), a.coming()));
}

/// Silence behind music dies away and becomes zeros, and a reset forgets it at once.
#[test]
fn silence_becomes_silence() {
    let mut s = Stage::new(44_100);
    s.jump(level(-40.0, 0.0, 0.0));
    let play = |s: &mut Stage, x: f64, n: usize| {
        let mut b = vec![x; n];
        s.process(&mut b);
        b
    };
    play(&mut s, 1.0, 20_000);
    let tail = play(&mut s, 0.0, 44_100);
    let late = (s.tail_s() * 44_100.0) as usize;
    assert!(tail[late..].iter().all(|x| x.abs() < 1e-8), "{:e}", tail[late]);
    play(&mut s, 0.0, 44_100);
    assert!(play(&mut s, 0.0, 100).iter().all(|x| *x == 0.0));
    play(&mut s, 1.0, 1000);
    s.reset();
    assert!(play(&mut s, 0.0, 100).iter().all(|x| *x == 0.0));
}

/// One channel silent stays silent; a mono track is the same in both.
#[test]
fn channels_know_nothing_of_each_other() {
    let mut r = dsp_api::Registry::new();
    dsp_loudness::register(&mut r);
    let make = r.volume_stage().unwrap();
    let setup = |rate_hz| dsp_api::Setup { rate_hz, bits: 32, channels: 2 };
    assert!(make(&setup(8_000)).is_none());
    let mut lanes = make(&setup(192_000)).unwrap();
    assert_eq!(lanes.len(), 2);
    lanes.iter_mut().for_each(|s| s.jump(level(-30.0, 0.0, 0.0)));
    let (mut a, mut b) = (noise(5000, 1), vec![0.0; 5000]);
    lanes[0].process(&mut a);
    lanes[1].process(&mut b);
    assert!(b.iter().all(|x| *x == 0.0) && a.iter().any(|x| *x != 0.0));
    lanes.iter_mut().for_each(|s| s.reset());
    let (mut a, mut b) = (noise(5000, 1), noise(5000, 1));
    lanes[0].process(&mut a);
    lanes[1].process(&mut b);
    assert_eq!(a, b);
}
