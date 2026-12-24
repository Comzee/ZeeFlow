// SPDX-License-Identifier: MIT
//! Everything around the kernels: blocks, resets, bad input, and a card that is late, hangs, dies or is full.
mod common;
#[path = "common/soft_card.rs"]
mod soft_card;
use dsp_api::{Process, Resampler};
use dsp_card::{layout::Cut, Offload, Outcome, Placement, Settings, Work};
use common::*;
use soft_card::*;
use std::{sync::{atomic::Ordering::*, Arc}, time::{Duration, Instant}};

/// One cycle is `block` samples and lasts `block / rate` seconds.
fn settings(block: usize, blocks_per_cycle: usize, rate: u32) -> Settings {
    let mut s = Settings::new(rate);
    s.cut = Cut { block: Some(block), blocks_per_cycle, ..Cut::default() };
    s
}
fn with_card(knobs: &Arc<Knobs>) -> Offload { Offload::with_boards(Some(soft_card(knobs)), None, u64::MAX) }
fn worst(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max)
}

#[test]
fn output_does_not_depend_on_block_sizes() {
    let knobs = Arc::default();
    for (up, down, blocks) in [(1, 1, 1), (4, 1, 3), (3, 2, 1), (1, 5, 2)] {
        let fir = random_fir(900, up, down);
        let x = noise(5000, 3);
        for offload in [Offload::new(Placement::OFF), with_card(&knobs)] {
            let mut patient = settings(64, blocks, 44_100);
            patient.patience = Some(Duration::from_secs(5));
            let mut c = offload.open(Work::Filter, &[&fir], 1, patient).channels;
            let whole = play(&mut c[0], &x, x.len());
            assert_eq!(whole.len(), ((x.len() - 1) * up as usize + 899) / down as usize + 1);
            for piece in [1, 63, 64, 65, 1000] {
                // Same bits; and playing after a flush equals playing on a new channel.
                assert!(play(&mut c[0], &x, piece) == whole, "{up}/{down}, pieces of {piece}");
            }
        }
    }
}

#[test]
fn reset_in_the_middle_leaves_nothing_behind() {
    let knobs = Arc::default();
    let (first, second) = (random_fir(2000, 4, 1), random_fir(300, 8, 1));
    let x = noise(3000, 4);
    for offload in [Offload::new(Placement::OFF), with_card(&knobs)] {
        let mut s = settings(64, 2, 44_100);
        s.patience = Some(Duration::from_secs(5));
        let mut c = offload.open(Work::Filter, &[&first, &second], 1, s).channels;
        let want = play(&mut c[0], &x, 100);
        for seen in [1, 127, 128, 129, 1500] {
            let mut lost = Vec::new();
            Resampler::process(&mut c[0], &noise(seen, 99), &mut lost);
            Resampler::reset(&mut c[0]);
            assert!(worst(&play(&mut c[0], &x, 100), &want) == 0.0, "reset after {seen}");
        }
    }
}

#[test]
fn process_is_a_pure_delay_plus_the_filter() {
    let knobs = Arc::default();
    let mut fir = random_fir(500, 1, 1);
    fir.centre = 10.0;
    let x = noise(4000, 6);
    let want = play(&mut Offload::new(Placement::OFF).open(Work::Convolution, &[&fir], 1, settings(64, 1, 44_100)).channels[0], &x, 4000);
    for (offload, lag) in [(Offload::new(Placement::OFF), 3 * 64 - 1), (Offload::with_boards(None, Some(soft_card(&knobs)), u64::MAX), 6 * 64 - 1)] {
        let mut c = offload.open(Work::Convolution, &[&fir], 1, settings(64, 3, 44_100)).channels;
        assert_eq!((c[0].lag(), Process::delay(&c[0])), (lag, lag + 10));
        for piece in [1, 50, 192, 700] {
            let mut y = x.clone();
            for p in y.chunks_mut(piece) { Process::process(&mut c[0], p); }
            assert!(y[..lag].iter().all(|v| *v == 0.0));
            assert!(worst(&y[lag..], &want[..x.len() - lag]) < 1e-13, "pieces of {piece}");
            Process::reset(&mut c[0]);
        }
    }
}

#[test]
fn bad_samples_do_no_lasting_harm() {
    let fir = random_fir(700, 2, 1);
    let mut c = Offload::new(Placement::OFF).open(Work::Filter, &[&fir], 1, settings(64, 1, 44_100)).channels;
    let clean = noise(4000, 8);
    let mut x = clean.clone();
    for (i, v) in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, f64::MIN_POSITIVE / 8.0].into_iter().enumerate() { x[1000 + i] = v; }
    let y = play(&mut c[0], &x, 100);
    assert!(y.iter().all(|v| v.is_finite()));
    assert_eq!(c[0].counts().repaired, 5);
    // Before the bad block, and once the filter has forgotten it, the output is that of clean music, bit for bit.
    let want = play(&mut c[0], &clean, 100);
    assert!(y[..2 * 960] == want[..2 * 960]);
    let after = 2 * (1024 + 64 * 7);
    assert!(y[after..] == want[after..]);
}

/// Plays in real time: one cycle per period. Returns the output and the longest call.
fn real_time(c: &mut dsp_card::Channel, x: &[f64], cycle: usize, period: Duration, mut at: impl FnMut(usize)) -> (Vec<f64>, Duration) {
    let (mut y, mut longest) = (Vec::with_capacity(x.len() * 8), Duration::ZERO);
    let start = Instant::now();
    for (i, p) in x.chunks(cycle).enumerate() {
        at(i);
        std::thread::sleep((period * i as u32).saturating_sub(start.elapsed()));
        let t = Instant::now();
        Resampler::process(c, p, &mut y);
        longest = longest.max(t.elapsed());
    }
    c.flush(&mut y);
    (y, longest)
}

#[test]
fn a_card_that_dies_is_not_heard() {
    let (first, second) = (random_fir(3000, 4, 1), random_fir(500, 8, 1));
    let x = noise(256 * 60, 11);
    let period = Duration::from_millis(10);
    let s = settings(256, 1, 25_600);
    let want = play(&mut Offload::new(Placement::OFF).open(Work::Filter, &[&first, &second], 1, s).channels[0], &x, 999);
    let knobs: Arc<Knobs> = Arc::default();
    let offload = with_card(&knobs);
    let mut open = offload.open(Work::Filter, &[&first, &second], 1, s);
    assert_eq!(open.outcome, Outcome::Card);
    let c = &mut open.channels[0];
    let (y, longest) = real_time(c, &x, 256, period, |i| if i == 30 { knobs.dead.store(1, Relaxed) });
    println!("dies: {:?}, longest call {longest:?}, error {:.1} dB", c.counts(), db(worst(&y, &want)));
    assert!(worst(&y, &want) < 1e-12);
    assert!(c.counts().card >= 20 && c.counts().processor >= 25, "{:?}", c.counts());
    assert_eq!(offload.lost(Work::Filter).unwrap().0, "the soft card is dead");
    assert_eq!(offload.open(Work::Filter, &[&first], 1, s).outcome, Outcome::FellBack(dsp_card::board::CardError("the soft card is dead".into())));
}

#[test]
fn a_late_card_is_replaced_and_comes_back() {
    let fir = random_fir(5000, 4, 1);                     // 5 partitions: the state after a gap matters
    let x = noise(256 * 120, 12);
    let period = Duration::from_millis(10);
    let s = settings(256, 1, 25_600);
    let want = play(&mut Offload::new(Placement::OFF).open(Work::Filter, &[&fir], 1, s).channels[0], &x, 999);
    let knobs: Arc<Knobs> = Arc::default();
    let mut open = with_card(&knobs).open(Work::Filter, &[&fir], 1, s);
    let c = &mut open.channels[0];
    let (y, longest) = real_time(c, &x, 256, period, |i| match i { 20 => knobs.delay.store(75_000, Relaxed), 45 => knobs.delay.store(0, Relaxed), _ => {} });
    println!("late: {:?}, longest call {longest:?}, error {:.1} dB", c.counts(), db(worst(&y, &want)));
    assert!(worst(&y, &want) < 1e-12);
    let n = c.counts();
    assert!(n.late >= 1 && n.processor >= 20 && n.card >= 60, "{n:?}");
}

#[test]
fn a_hanging_driver_does_not_hang_the_music() {
    let fir = random_fir(3000, 4, 1);
    let x = noise(256 * 50, 13);
    let period = Duration::from_millis(10);
    let s = settings(256, 1, 25_600);
    let want = play(&mut Offload::new(Placement::OFF).open(Work::Filter, &[&fir], 1, s).channels[0], &x, 999);
    let knobs: Arc<Knobs> = Arc::default();
    let mut open = with_card(&knobs).open(Work::Filter, &[&fir], 1, s);
    let c = &mut open.channels[0];
    let (y, longest) = real_time(c, &x, 256, period, |i| if i == 25 { knobs.hang.store(3_000_000, Relaxed) });
    println!("hangs: {:?}, longest call {longest:?}", c.counts());
    assert!(worst(&y, &want) < 1e-12);
    assert!(longest < Duration::from_secs(1), "{longest:?}");
}

#[test]
fn a_full_card_is_not_used() {
    let fir = random_fir(3000, 4, 1);
    let knobs: Arc<Knobs> = Arc::default();
    knobs.memory.store(1000, Relaxed);
    let open = with_card(&knobs).open(Work::Filter, &[&fir], 2, settings(256, 1, 44_100));
    assert!(matches!(&open.outcome, Outcome::FellBack(e) if e.0.contains("free")), "{}", open.outcome);
    let limited = Offload::with_boards(Some(soft_card(&Arc::default())), None, 60_000);
    let small = limited.open(Work::Filter, &[&fir], 1, settings(256, 1, 44_100));
    assert_eq!(small.outcome, Outcome::Card);
    let more = limited.open(Work::Filter, &[&fir], 1, settings(256, 1, 44_100));
    assert!(matches!(&more.outcome, Outcome::FellBack(e) if e.0.contains("limit")), "{}", more.outcome);
    drop(small);                                          // gives its memory back
    let end = Instant::now() + Duration::from_secs(3);
    while limited.memory(Work::Filter) > 0 && Instant::now() < end { std::thread::sleep(Duration::from_millis(1)); }
    assert_eq!(limited.open(Work::Filter, &[&fir], 1, settings(256, 1, 44_100)).outcome, Outcome::Card);
}

#[test]
fn two_kinds_of_work_two_cards() {
    let (a, b): (Arc<Knobs>, Arc<Knobs>) = Default::default();
    let offload = Offload::with_boards(Some(soft_card(&a)), Some(soft_card(&b)), u64::MAX);
    let fir = random_fir(500, 1, 1);
    let mut s = settings(64, 1, 44_100);
    s.patience = Some(Duration::from_secs(5));
    let (mut filter, mut room) = (offload.open(Work::Filter, &[&fir], 1, s), offload.open(Work::Convolution, &[&fir], 1, s));
    let x = noise(640, 1);
    play(&mut filter.channels[0], &x, 64);
    assert!(a.started.load(Relaxed) > 0 && b.started.load(Relaxed) == 0);
    play(&mut room.channels[0], &x, 64);
    assert!(b.started.load(Relaxed) > 0);
    // One of them dies; the other plays on.
    a.dead.store(1, Relaxed);
    let want = play(&mut Offload::new(Placement::OFF).open(Work::Filter, &[&fir], 1, s).channels[0], &x, 64);
    assert!(worst(&play(&mut filter.channels[0], &x, 64), &want) < 1e-13);
    assert!(worst(&play(&mut room.channels[0], &x, 64), &want) < 1e-13);
    assert!(offload.lost(Work::Filter).is_some() && offload.lost(Work::Convolution).is_none());
}

#[test]
fn a_card_that_is_not_there() {
    for which in [dsp_card::Which::Number(77)] {
        let place = dsp_card::Place::Card(which);
        let offload = Offload::new(Placement { filters: place, convolutions: place, memory_limit: u64::MAX });
        let open = offload.open(Work::Filter, &[&random_fir(500, 2, 1)], 2, settings(64, 1, 44_100));
        assert!(matches!(open.outcome, Outcome::FellBack(_)));
        println!("{}", open.outcome);
    }
}

/// A card that gives wrong numbers (a driver bug, a flipped bit in memory without error correction) must not reach a loudspeaker.
#[test]
fn impossible_values_are_computed_again() {
    let fir = random_fir(3000, 4, 1);
    let x = noise(256 * 40, 14);
    let mut s = settings(256, 1, 25_600);
    s.patience = Some(Duration::from_secs(5));
    let want = play(&mut Offload::new(Placement::OFF).open(Work::Filter, &[&fir], 1, s).channels[0], &x, 999);
    for kind in [1, 2] {
        let knobs: Arc<Knobs> = Arc::default();
        let mut open = with_card(&knobs).open(Work::Filter, &[&fir], 1, s);
        let c = &mut open.channels[0];
        let mut y = Vec::new();
        for (i, p) in x.chunks(256).enumerate() {
            if i == 20 { knobs.spoil.store(kind, Relaxed); }
            Resampler::process(c, p, &mut y);
        }
        c.flush(&mut y);
        assert!(worst(&y, &want) < 1e-12, "kind {kind}");
        let n = c.counts();
        assert!(n.refused == 1 && n.card >= 18 && n.processor >= 18 && !c.on_card(), "{n:?}");
    }
}

/// The loudest input there can be for a filter is not taken for an error.
#[test]
fn the_loudest_possible_music_is_not_refused() {
    let fir = random_fir(700, 1, 1);
    let mut s = settings(256, 1, 25_600);
    s.patience = Some(Duration::from_secs(5));
    let x: Vec<f64> = (0..256 * 12).map(|n| fir.taps[699 - n % 700].signum()).collect();
    let mut open = with_card(&Arc::default()).open(Work::Filter, &[&fir], 1, s);
    let y = play(&mut open.channels[0], &x, 256);
    let most: f64 = fir.taps.iter().map(|t| t.abs()).sum();
    assert!((y.iter().fold(0.0f64, |m, v| m.max(v.abs())) / most - 1.0).abs() < 1e-12);
    assert_eq!((open.channels[0].counts().refused, open.channels[0].counts().processor), (0, 0));
}
