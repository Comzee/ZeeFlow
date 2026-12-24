// SPDX-License-Identifier: MIT
//! Noise, distortion, headroom and safety.
use dsp_api::{Kind, Modulator, Registry};
use dsp_dsd_follow::{ALL, Follow, TWIN, Tables, Twin, shape, tables};
use dsp_dsd_meter::{Meter, signals::{silence, tone}};
use std::sync::Arc;

const DSD64: u32 = 2_822_400;

/// The figures of the page, with 2 dB of room for another seed or processor: silence, and 997 Hz at -1 dBFS.
#[test]
fn as_quiet_as_the_page_says() {
    // SOURCE: own | docs/dsp/dsd-follow.md, tables
    for (name, multiple, idle, loud) in [
        ("five-follow", 1, -128.8, -121.9), ("seven-follow", 1, -152.5, -144.3), ("seven-follow-wide", 1, -137.9, -129.9), ("seven-follow", 2, -161.3, -154.5),
        ("five-follow", 4, -159.5, -152.5), ("five-follow-deep", 4, -190.8, -183.8), ("seven-follow", 4, -168.1, -161.6), ("seven-follow-deep", 4, -195.7, -189.3), ("seven-follow-wide", 4, -154.0, -148.2),
    ] {
        let (t, m) = (tables(name, multiple * DSD64).unwrap(), Meter::new(multiple * DSD64));
        let make = || Box::new(Follow::new(t.clone(), 1)) as Box<dyn Modulator>;
        let (a, b) = (m.error(&m.run(&make, &silence(), 0)).audio(&[]), m.error(&m.run(&make, &tone(997.0, -1.0), 0)).audio(&[997.0]));
        assert!(a < idle + 2.0 && b < loud + 2.0, "{name} x {multiple}: {a:.1} {b:.1}");
    }
}

fn modulator(t: &Arc<Tables>, seed: u64) -> Box<dyn Modulator> { Box::new(Follow::new(t.clone(), seed)) }

/// What repeats of the error under 997 Hz at 0 dBFS, without the tone itself, is distortion.
#[test]
fn the_bend_removes_distortion() {
    let hz = 4 * DSD64;
    for name in ["five-follow", "seven-follow", "seven-follow-wide"] {
        let distortion = |on: bool| {
            let t = Arc::new(Tables::new(&shape(name, hz).unwrap(), on));
            let (_, common, least) = Meter::new(hz).repeatable(&|seed| modulator(&t, seed + 1), &tone(997.0, 0.0), &[997.0], 0, 8);
            common.max(least)
        };
        let (with, without) = (distortion(true), distortion(false));
        assert!(with < without - 8.0, "{name}: {with:.1}, without {without:.1}");
    }
}

/// Without the bend random jumps to +2.9 dBFS throw this one over thousands of times.
#[test]
fn the_bend_gives_the_loop_room() {
    let caught = |on: bool| {
        let t = Arc::new(Tables::new(&shape("seven-follow", DSD64).unwrap(), on));
        Meter::new(DSD64).stress(&|| modulator(&t, 1), 1.4, 1 << 21)
    };
    assert!(caught(false)[4] > 100);
    assert_eq!(caught(true), [0; 5]);
}

/// Steady levels, sines, a square wave and random jumps up to +2.9 dBFS, about a second and a half each at DSD64: nothing to catch.
#[test]
fn holds_loud_music() {
    for (name, multiple) in ALL.iter().flat_map(|n| [(*n, 1), (n, 4)]) {
        let Some(t) = tables(name, multiple * DSD64) else { continue };
        let m = Meter::new(multiple * DSD64);
        for peak in [1.0, 1.4] {
            let caught = m.stress(&|| Box::new(Follow::new(t.clone(), 1)) as Box<dyn Modulator>, peak, 1 << 20);
            assert_eq!(caught, [0; 5], "{name} x {multiple}, peak {peak}");
        }
    }
}

/// In digital silence a loop can fall into a short pattern for good. The rare strong dither ends that within a millisecond at DSD256, and never throws the loop.
#[test]
fn silence_does_not_lock() {
    for (name, seed) in ALL.iter().flat_map(|n| (1..5).map(move |s| (*n, s))) {
        for multiple in [1, 4] {
            let Some(t) = tables(name, multiple * DSD64) else { continue };
            let mut m = Follow::new(t, seed);
            let mut out = vec![0; 1 << 20];
            m.process(&vec![0.0; 1 << 23], &mut out);
            // the longest stretch in which each byte is like the one before
            let mut run = 0;
            let longest = out.windows(2).map(|w| { run = if w[0] == w[1] { run + 1 } else { 0 }; run }).max().unwrap();
            assert!(longest < 1 << 11 && m.overloads() == 0, "{name} x {multiple}, seed {seed}: {longest} equal bytes, {} overloads", m.overloads());
        }
    }
}

#[test]
fn rates_and_registry() {
    let mut r = Registry::new();
    dsp_dsd_follow::register(&mut r);
    assert_eq!(r.names(Kind::Modulator), ALL);
    for name in ALL {
        let lowest = if name.ends_with("deep") || name.ends_with("twin") { 256 } else { 64 };
        let offers = r.about(Kind::Modulator, name).unwrap().offers.clone().unwrap();
        for base in [44_100, 48_000] {
            for multiple in [32, 64, 96, 128, 256, 512, 1024, 2048, 4096] {
                let wanted = multiple != 96 && (lowest..=2048).contains(&multiple);
                assert_eq!(offers(0, base * multiple), wanted, "{name} {base} x {multiple}");
            }
        }
    }
    assert!(shape("five-follow", 0).is_none() && shape("six", DSD64).is_none());
}

/// Music and tones below full scale are not free of danger: the quiet, bold loops meet the loudest part of a wave when the envelope has fallen between two peaks. With rows only a little
/// bolder, 1, 0.96, 0.88, 0.74, 0.57, 0.5, each of these signals and seeds threw its loop within the stretch played here. Such a slip comes once in some 10^9 bits, so
/// the long run that found them is a program: `cargo run --release -p dsp-dsd-follow --example slips -- seven-follow 256 30 1 6`.
#[test]
fn holds_where_a_bolder_loop_slips() {
    const PERIOD: usize = 1 << 21;
    // whole cycles in the period, level in dBFS, seed, periods
    for (name, cycles, db, seed, periods) in [
        ("seven-follow", 185, -2.0, 53, 11), ("seven-follow-wide", 185, -2.0, 4, 18), (TWIN, 11, -2.0, 207, 1), (TWIN, 11, 0.0, 254, 3), (TWIN, 11, -2.0, 116, 12),
    ] {
        // a pointer that turns, so that no library's sine decides about the last digit
        let (s, c) = (std::f64::consts::TAU * cycles as f64 / PERIOD as f64).sin_cos();
        let (level, mut re, mut im) = (10f64.powf(db / 20.0), 1.0, 0.0);
        let wave: Vec<f64> = (0..PERIOD).map(|_| { let x = level * im; (re, im) = (re * c - im * s, re * s + im * c); x }).collect();
        let t = tables(name, 4 * DSD64).unwrap();
        let mut m: Box<dyn Modulator> = if name == TWIN { Box::new(Twin::new(t, seed)) } else { Box::new(Follow::new(t, seed)) };
        let mut out = vec![0; PERIOD / 8];
        for _ in 0..periods { m.process(&wave, &mut out); }
        assert_eq!(m.overloads(), 0, "{name}, {cycles} cycles at {db} dBFS, seed {seed}");
    }
}
