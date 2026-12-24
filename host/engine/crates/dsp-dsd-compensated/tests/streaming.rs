// SPDX-License-Identifier: MIT
//! What a player needs: any block size, reset, bad input, recovery, no allocation.

use dsp_api::Modulator;
use dsp_dsd_compensated::{CATALOGUE, Shape, Tuning, delay, design::{Loop, zero_angles}, modulator};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

/// Counts allocations of the thread that asks for it.
struct Counting;
thread_local!(static ALLOCATIONS: Cell<usize> = const { Cell::new(0) });
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { let _ = ALLOCATIONS.try_with(|c| c.set(c.get() + 1)); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) } }
}
#[global_allocator]
static COUNTING: Counting = Counting;

fn tone(n: usize, peak: f64) -> Vec<f64> { (0..n).map(|k| peak * (k as f64 * 5.5e-4).sin()).collect() }
fn play(m: &mut dyn Modulator, input: &[f64]) -> Vec<u8> { let mut b = vec![0; input.len() / 8]; m.process(input, &mut b); b }

/// Largest error, after a moving average over 512 samples, between input and output from sample `from` on.
fn error(late: usize, input: &[f64], bytes: &[u8], from: usize) -> f64 {
    let (mut sum, mut worst) = (0.0, 0f64);
    let e: Vec<f64> = (0..input.len() - late).map(|k| { let b = k + late; (if bytes[b / 8] >> (7 - b % 8) & 1 == 1 { 1.0 } else { -1.0 }) - 0.5 * input[k] }).collect();
    for k in from - 512..e.len() { sum += e[k]; if k >= from { sum -= e[k - 512]; worst = worst.max((sum / 512.0).abs()); } }
    worst
}

#[test]
fn block_sizes_do_not_change_the_output_and_reset_starts_afresh() {
    let input = tone(1 << 15, 1.0);
    for s in CATALOGUE {
        let t = s.tune(11_289_600).unwrap();
        let whole = play(&mut *modulator(&t, s.paths, 3), &input);
        let mut m = modulator(&t, s.paths, 3);
        play(&mut *m, &tone(8 * 1000 + 40, 1.8)); // leaves it in mid-block with an overload behind it
        assert!(m.overloads() > 0);
        m.reset();
        assert_eq!(m.overloads(), 0);
        let (mut split, mut at, mut size) = (vec![0u8; whole.len()], 0, 1);
        while at < whole.len() {
            let n = size.min(whole.len() - at);
            m.process(&input[at * 8..(at + n) * 8], &mut split[at..at + n]);
            at += n;
            size = size * 5 % 397;
        }
        assert!(split == whole, "{}", s.name);
        assert!(play(&mut *modulator(&t, s.paths, 4), &input) != whole, "{}: another seed must give other bits", s.name);
        let silent = delay(s.paths) / 8;
        assert!(whole[..silent].chunks(2).all(|b| b == [0b0110_1001, 0b1001_0110]), "{}: the delay must be filled with silence", s.name);
    }
}

#[test]
fn bad_input_is_survived_and_forgotten() {
    for s in CATALOGUE {
        let t = s.tune(11_289_600).unwrap();
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, 2.0, f64::MIN_POSITIVE] {
            let mut input = tone(1 << 15, 1.0);
            input[9000..12_000].fill(bad);
            let mut m = modulator(&t, s.paths, 3);
            let bytes = play(&mut *m, &input);
            assert_eq!(m.overloads(), (bad != f64::MIN_POSITIVE) as u64, "{} {bad}", s.name);
            // from 1000 samples (0.1 ms) after the bad stretch the output follows the input again as before it
            let (before, after) = (error(delay(s.paths), &input[..8900 + delay(s.paths)], &bytes, 2000), error(delay(s.paths), &input, &bytes, 13_000));
            assert!(after < 1.5 * before + 1e-3, "{} {bad}: {before} {after}", s.name);
        }
    }
}

#[test]
fn a_loop_that_loses_lock_finds_it_again() {
    // a strength far too high for the range, so that the loop falls over again and again while the input is large
    let designed = [(5, 1), (5, 2), (5, 4), (5, 8), (7, 1), (7, 2), (7, 4), (7, 8)].map(|(order, paths)| {
        let filter = Loop::design(&zero_angles(order, 0.005), 2.6, 0.5);
        (order, paths, Tuning { filter, curve: [0.0; 4], dither: 0.1, dither_slope: 0.0, range: 1.0, lost: 3.0 })
    });
    // and those with a shape from a table and their higher restart limit, let in far more than they can hold
    let placed = CATALOGUE.iter().filter(|s| matches!(s.shape, Shape::Placed { .. })).map(|s| (s.order, s.paths, Tuning { range: 1.0, ..s.tune(11_289_600).unwrap() }));
    for (order, paths, t) in designed.into_iter().chain(placed) {
        let mut m = modulator(&t, paths, 1);
        let mut input = tone(1 << 16, 0.2);
        input[..20_000].copy_from_slice(&tone(20_000, 1.98));
        play(&mut *m, &input[..20_000]);
        assert!(m.overloads() > 3, "{order} {paths}: {}", m.overloads());
        let bytes = play(&mut *m, &input[20_000..]);
        assert!(error(delay(paths), &input[20_000..], &bytes, 6000) < 0.02, "{order} {paths}");
    }
}

#[test]
fn full_range_is_held_and_streaming_does_not_allocate() {
    for s in CATALOGUE {
        for hz in [s.from_hz(), 24_576_000] {
            let mut m = modulator(&s.tune(hz).unwrap(), s.paths, 1);
            let input = tone(1 << 18, 1.999 * s.range);
            let mut bytes = vec![0; input.len() / 8];
            let before = ALLOCATIONS.with(Cell::get);
            for (i, o) in input.chunks(1000 * 8).zip(bytes.chunks_mut(1000)) { m.process(i, o); }
            m.reset();
            assert_eq!(ALLOCATIONS.with(Cell::get), before, "{}", s.name);
            for (i, o) in input.chunks(1000 * 8).zip(bytes.chunks_mut(1000)) { m.process(i, o); }
            assert_eq!(m.overloads(), 0, "{} at {hz}", s.name);
        }
    }
}

#[test]
fn every_modulator_is_registered_with_its_text() {
    use dsp_api::{Kind, Registry, Setup};
    let mut r = Registry::new();
    dsp_dsd_compensated::register(&mut r);
    assert_eq!(r.names(Kind::Modulator).len(), CATALOGUE.len());
    for s in &CATALOGUE {
        let offers = r.about(Kind::Modulator, s.name).unwrap().offers.clone().unwrap();
        for rate_hz in [2_822_400, 12_288_000] {
            let made = r.modulator(s.name).unwrap()(&Setup { rate_hz, bits: 1, channels: 2 });
            for m in made.iter().flatten() { assert_eq!(m.delay(), delay(s.paths), "{}", s.name); }
            assert_eq!(made.map(|m| m.len()), offers(rate_hz, rate_hz).then_some(2), "{} at {rate_hz}", s.name);
        }
    }
}

/// The listener's text says how far one core per channel goes, and the measured time in the same list agrees.
#[test]
fn the_text_says_what_the_highest_rates_need() {
    use dsp_api::{Kind, Registry};
    let mut r = Registry::new();
    dsp_dsd_compensated::register(&mut r);
    for s in &CATALOGUE {
        let about = r.about(Kind::Modulator, s.name).unwrap();
        let cores = |times: u32| about.ns_per_sample.unwrap() as f64 * 1e-9 * 48e3 * times as f64;
        let reach = [2048, 1024, 512].into_iter().find(|&times| cores(times) < 1.0).unwrap();
        let says = if reach == 2048 { "DSD2048.".to_string() } else { format!("DSD{reach}; ") };
        assert!(about.summary.contains("One core per channel is ") && about.summary.contains(&says), "{}: {}", s.name, about.summary);
        assert_eq!(about.summary.contains("DSD2048 need"), reach < 2048, "{}: {}", s.name, about.summary);
    }
}
