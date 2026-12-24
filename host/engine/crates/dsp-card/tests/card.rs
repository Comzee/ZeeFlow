// SPDX-License-Identifier: MIT
//! Tests that need a real card. They pass with a note when there is none.
#![cfg(feature = "cuda")]
mod common;
use dsp_api::{Fir, Resampler};
use dsp_card::{board::Drill, cards, layout::Cut, shared::SharedCard, Offload, Outcome, Placement, Settings, Work};
use common::*;
use std::{sync::Arc, time::{Duration, Instant}};

const LIMIT: u64 = 280 << 20;
const ROUNDS: usize = 8;

fn card() -> Option<Offload> {
    match cards() {
        Ok(c) if !c.is_empty() => Some(Offload::new(Placement { memory_limit: LIMIT, ..Placement::EVERYTHING })),
        other => { println!("no card, nothing tested: {other:?}"); None }
    }
}

fn patient(block: usize, bpc: usize) -> Settings {
    let mut s = Settings::new(44_100);
    s.cut = Cut { block: Some(block), blocks_per_cycle: bpc, ..Cut::default() };
    s.patience = Some(Duration::from_secs(5));
    s
}

/// Card and processor give the same up to rounding, for every kind of cut.
#[test]
fn card_equals_processor() {
    let Some(card) = card() else { return };
    let off = Offload::new(Placement::OFF);
    // (taps, up, down, block, blocks per cycle)
    let cases = [
        (1000, 1, 1, 64, 1), (1000, 1, 1, 64, 5), (4096, 1, 1, 1024, 1), (5000, 1, 1, 2048, 1), (5000, 1, 1, 2048, 3),
        (9000, 1, 1, 4096, 2), (40_000, 1, 1, 8192, 1), (70_001, 1, 1, 65_536, 1), (300_000, 1, 1, 1 << 18, 1),
        (65_537, 16, 1, 4096, 1), (20_000, 8, 1, 256, 4), (4096, 2048, 1, 64, 1), (30_000, 7, 3, 512, 2), (30_000, 3, 7, 4096, 1),
        (100_000, 160, 147, 128, 1), (8000, 1, 64, 256, 1),
    ];
    for (taps, up, down, block, bpc) in cases {
        let fir = random_fir(taps, up, down);
        compare(&card, &off, &[&fir], patient(block, bpc), &format!("{taps} taps {up}/{down} block {block} x {bpc}"));
    }
    let (first, second) = (random_fir(40_000, 8, 1), random_fir(3000, 32, 1));
    compare(&card, &off, &[&first, &second], patient(2048, 1), "two stages 8 x 32");
    compare(&card, &off, &[&first, &second], patient(4096, 2), "two stages 8 x 32, two blocks");
    let (first, second) = (random_fir(9000, 5, 1), random_fir(700, 3, 1));
    compare(&card, &off, &[&first, &second], patient(256, 1), "two stages 5 x 3");
}

fn compare(card: &Offload, off: &Offload, firs: &[&Fir], settings: Settings, what: &str) {
    let mut a = card.open(Work::Filter, firs, 2, settings);
    let mut b = off.open(Work::Filter, firs, 1, settings);
    assert_eq!(a.outcome, Outcome::Card, "{what}");
    let x = noise(3 * a.channels[0].cycle_in() + 100, 5);
    let half: Vec<f64> = x.iter().map(|v| v * 0.5).collect();
    let want = play(&mut b.channels[0], &x, 1000);
    // The second channel runs in between, with other music.
    let _ = play(&mut a.channels[1], &half, 777);
    let got = play(&mut a.channels[0], &x, 313);
    assert_eq!(a.channels[0].counts().processor, 0, "{what}: the card was late");
    assert_eq!(got.len(), want.len(), "{what}");
    let error = db(rms(got.iter().zip(&want).map(|(a, b)| a - b)) / rms(want.iter().copied()));
    println!("{what}: {error:.1} dB, {:?}", a.layouts);
    assert!(error < -300.0, "{what}: {error}");
}

/// The card is held by other work until cycles have to be left out. The music must not change, during the trouble or
/// when the card comes back with a state that has seen a gap.
#[test]
fn a_busy_card_is_not_heard() {
    let Some(card) = card() else { return };
    let (first, second) = (random_fir(9000, 4, 1), random_fir(3000, 8, 1));
    for (firs, what) in [(vec![&first], "one stage"), (vec![&first, &second], "two stages")] {
        let mut s = Settings::new(51_200);                 // a cycle of 512 samples lasts 10 ms
        s.cut = Cut { block: Some(512), ..Cut::default() };
        let x = noise(512 * 150, 21);
        let want = play(&mut Offload::new(Placement::OFF).open(Work::Filter, &firs, 1, s).channels[0], &x, 1000);
        let mut open = card.open(Work::Filter, &firs, 1, s);
        assert_eq!(open.outcome, Outcome::Card);
        let c = &mut open.channels[0];
        let (mut y, start, mut longest) = (Vec::with_capacity(want.len() + 40_000), Instant::now(), Duration::ZERO);
        for (i, p) in x.chunks(512).enumerate() {
            if i == 30 { card.drill(Work::Filter, Drill::Busy(200)); }
            std::thread::sleep((Duration::from_millis(10) * i as u32).saturating_sub(start.elapsed()));
            let t = Instant::now();
            c.process(p, &mut y);
            longest = longest.max(t.elapsed());
        }
        c.flush(&mut y);
        let error = db(y.iter().zip(&want).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max));
        println!("busy, {what}: {:?}, longest call {longest:?}, largest difference {error:.1} dB", c.counts());
        assert_eq!(y.len(), want.len());
        assert!(error < -280.0, "{what}: {error}");
        assert!(c.counts().late > 0 && c.counts().processor > 5 && c.counts().card > 60, "{:?}", c.counts());
    }
}

/// The program's work on the card crashes for real. This ends CUDA for the whole process, so it runs in a process of
/// its own (this test program, called again for this one test).
#[test]
fn a_crash_on_the_card_is_not_heard() {
    if std::env::var_os("DSP_CARD_CRASH").is_none() {
        let me = std::env::current_exe().unwrap();
        let out = std::process::Command::new(me).args(["a_crash_on_the_card_is_not_heard", "--exact", "--nocapture"]).env("DSP_CARD_CRASH", "1").output().unwrap();
        print!("{}", String::from_utf8_lossy(&out.stdout));
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        return;
    }
    let Some(card) = card() else { return };
    let fir = random_fir(9000, 8, 1);
    let s = patient(512, 1);
    let x = noise(512 * 80, 22);
    let want = play(&mut Offload::new(Placement::OFF).open(Work::Filter, &[&fir], 1, s).channels[0], &x, 1000);
    let mut open = card.open(Work::Filter, &[&fir], 1, s);
    let (c, mut y) = (&mut open.channels[0], Vec::new());
    for (i, p) in x.chunks(512).enumerate() {
        if i == 40 { card.drill(Work::Filter, Drill::Crash); std::thread::sleep(Duration::from_millis(20)); }
        c.process(p, &mut y);
    }
    c.flush(&mut y);
    let error = db(y.iter().zip(&want).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max));
    println!("crash: {:?}, largest difference {error:.1} dB, reason: {}", c.counts(), card.lost(Work::Filter).unwrap());
    assert_eq!(y.len(), want.len());
    assert!(error < -280.0 && c.counts().card >= 38 && c.counts().processor >= 38);
}

/// Programs that end right after using the card must end well: the driver has to be closed before the process goes.
#[test]
fn short_programs_end_cleanly() {
    match std::env::var("DSP_CARD_SHORT").as_deref() {
        Ok("by hand") => if let Some(card) = card() { play(&mut card.open(Work::Filter, &[&random_fir(100, 1, 1)], 1, patient(64, 1)).channels[0], &[1.0; 100], 100); },
        Ok(_) => {
            // Behind the ordinary engine the card stays open for a while after its last filter, here beyond the program's end.
            let card = SharedCard::new(Placement { memory_limit: LIMIT, ..Placement::EVERYTHING }, 0, Arc::new(|_, _| ()));
            let mut lanes = card.convolver()(&random_fir(200_000, 4, 1), 2).unwrap();
            let mut y = Vec::new();
            lanes[0].process(&noise(70_000, 1), &mut y);
        }
        Err(_) => for way in ["by hand", "shared"] {
            let run = || std::process::Command::new(std::env::current_exe().unwrap()).args(["short_programs_end_cleanly", "--exact"]).env("DSP_CARD_SHORT", way).output().unwrap();
            std::thread::scope(|s| {
                let pairs: Vec<_> = (0..2).map(|_| s.spawn(|| (0..ROUNDS).filter(|_| !run().status.success()).count())).collect();
                assert_eq!(pairs.into_iter().map(|p| p.join().unwrap()).sum::<usize>(), 0, "{way}");
            });
        }
    }
}

/// Closing lets go of the hardware; opening again afterwards works, also while the other kind of work keeps its card open.
#[test]
fn the_card_can_be_closed_and_opened_again() {
    let Some(both) = card() else { return };
    let fir = random_fir(9000, 4, 1);
    let x = noise(3000, 6);
    let want = play(&mut Offload::new(Placement::OFF).open(Work::Filter, &[&fir], 1, patient(512, 1)).channels[0], &x, 1000);
    let check = |o: &Offload, work| {
        let mut open = o.open(work, &[&fir], 1, patient(512, 1));
        assert_eq!(open.outcome, Outcome::Card);
        let y = play(&mut open.channels[0], &x, 700);
        assert!(y.iter().zip(&want).all(|(a, b)| (a - b).abs() < 1e-12) && open.channels[0].counts().processor == 0);
    };
    check(&both, Work::Filter);
    let other = Offload::new(Placement { memory_limit: LIMIT, ..Placement::EVERYTHING });
    drop(both);
    check(&other, Work::Convolution);                        // still open: nothing was reset under it
    drop(other);
    for _ in 0..3 { check(&card().unwrap(), Work::Filter); }
}
