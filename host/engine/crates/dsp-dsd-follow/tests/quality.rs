// SPDX-License-Identifier: MIT
//! Noise, distortion, headroom and safety.
use dsp_api::{Kind, Modulator, Registry};
use dsp_dsd_follow::{ALL, Follow, Tables, shape, tables};
use dsp_dsd_meter::{Meter, signals::{silence, tone}};
use std::sync::Arc;

const DSD64: u32 = 2_822_400;

/// The figures of the page, with 2 dB of room for another seed or processor: silence, and 997 Hz at -1 dBFS.
#[test]
fn as_quiet_as_the_page_says() {
    // SOURCE: own | docs/dsp/dsd-follow.md, tables
    for (name, multiple, idle, loud) in [
        ("five-follow", 1, -131.1, -124.5), ("five-follow", 4, -159.3, -153.3), ("five-follow-deep", 4, -181.4, -180.4),
        ("seven-follow", 1, -154.0, -146.0), ("seven-follow", 4, -171.3, -164.8), ("seven-follow-deep", 4, -196.1, -192.1), ("seven-follow-wide", 4, -154.4, -151.1),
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

/// In digital silence a loop can fall into 1010... for good. The rare strong dither prevents it.
#[test]
fn silence_does_not_lock() {
    for (name, seed) in ALL.iter().flat_map(|n| (1..5).map(move |s| (*n, s))) {
        let mut m = Follow::new(tables(name, 4 * DSD64).unwrap(), seed);
        let mut out = vec![0; 1 << 21];
        m.process(&vec![0.0; 1 << 24], &mut out);
        let alternating = out.chunks(1 << 12).filter(|c| c.iter().all(|b| *b == 0x55 || *b == 0xAA)).count();
        assert_eq!(alternating, 0, "{name}, seed {seed}");
    }
}

#[test]
fn rates_and_registry() {
    let mut r = Registry::new();
    dsp_dsd_follow::register(&mut r);
    assert_eq!(r.names(Kind::Modulator), ALL);
    for name in ALL {
        let lowest = if name.ends_with("deep") { 256 } else if name.ends_with("wide") { 128 } else { 64 };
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
