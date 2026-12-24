// SPDX-License-Identifier: MIT
//! What a player needs: any block size, reset, bad input, recovery, the lowest rates, no allocation.

use dsp_api::Modulator;
use dsp_dsd_words::{CATALOGUE, Spec, word_loop::CEILING};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

/// Counts allocations of the thread that asks for it.
struct Counting;
thread_local!(static ALLOCATIONS: Cell<usize> = const { Cell::new(0) });
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { let _ = ALLOCATIONS.try_with(|c| c.set(c.get() + 1)); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { let _ = ALLOCATIONS.try_with(|c| c.set(c.get() + 1)); unsafe { System.dealloc(p, l) } }
}
#[global_allocator]
static COUNTING: Counting = Counting;

fn build(s: &Spec) -> Box<dyn Modulator> { s.build(s.rate as u32, 1).unwrap() }
fn play(m: &mut dyn Modulator, input: &[f64]) -> Vec<u8> { let mut b = vec![0; input.len() / 8]; m.process(input, &mut b); b }
fn tone(n: usize, peak: f64) -> Vec<f64> { (0..n).map(|k| peak * (k as f64 * 3e-4).sin()).collect() }
fn mean(bytes: &[u8]) -> f64 { bytes.iter().map(|b| b.count_ones()).sum::<u32>() as f64 / (4 * bytes.len()) as f64 - 1.0 }

#[test]
fn block_sizes_do_not_change_the_output_and_reset_starts_afresh() {
    let input = tone(1 << 16, 1.4);
    for s in &CATALOGUE {
        let whole = play(&mut *build(s), &input);
        let mut m = build(s);
        play(&mut *m, &tone(8 * 1000 + 40, 1.9)); // leaves it in the middle of an overload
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
        assert!(play(&mut *s.build(s.rate as u32, 2).unwrap(), &input) != whole, "{}: another seed must give other bits", s.name);
    }
}

#[test]
fn bad_input_is_survived_counted_once_and_forgotten() {
    for s in &CATALOGUE {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, 2.0, f64::MIN_POSITIVE, -0.0] {
            let mut m = build(s);
            play(&mut *m, &tone(8000, 1.0));
            play(&mut *m, &[bad; 8000]);
            assert_eq!(m.overloads(), !(bad.abs() < 1.0) as u64, "{} {bad}", s.name);
            // 0.1 ms later the output follows the input again
            play(&mut *m, &[0.5; 4096]);
            let level = mean(&play(&mut *m, &[0.5; 1 << 16]));
            assert!((level - 0.25).abs() < 1e-3, "{} {bad}: {level}", s.name);
            assert!(m.overloads() < 2);
        }
    }
}

#[test]
fn the_ceiling_is_held_for_long_and_streaming_does_not_allocate() {
    for s in &CATALOGUE {
        for hz in [s.from, s.rate as u32, 98_304_000] {
            let mut m = s.build(hz, 1).unwrap();
            let steady = [CEILING; 8000];
            let swinging = tone(1 << 18, CEILING);
            let mut bytes = vec![0; swinging.len() / 8];
            let before = ALLOCATIONS.with(Cell::get);
            for _ in 0..60 { m.process(&steady, &mut bytes[..1000]); }
            m.process(&swinging, &mut bytes);
            assert_eq!(m.overloads(), 0, "{} at {hz}", s.name);
            m.process(&[f64::NAN; 64], &mut bytes[..8]);
            m.reset();
            assert_eq!(ALLOCATIONS.with(Cell::get), before, "{}", s.name);
        }
    }
}

#[test]
fn every_modulator_is_registered_with_its_text() {
    use dsp_api::{Kind, Registry, Setup};
    let mut r = Registry::new();
    dsp_dsd_words::register(&mut r);
    assert_eq!(r.names(Kind::Modulator).len(), CATALOGUE.len());
    for s in &CATALOGUE {
        let offers = r.about(Kind::Modulator, s.name).unwrap().offers.clone().unwrap();
        for rate_hz in [5_644_800, 11_289_600, 12_288_000, 22_579_200, 45_158_400, 49_152_000] {
            let made = r.modulator(s.name).unwrap()(&Setup { rate_hz, bits: 1, channels: 2 });
            assert_eq!(made.map(|m| m.len()), offers(rate_hz, rate_hz).then_some(2), "{} at {rate_hz}", s.name);
        }
    }
}

// SOURCE: own | docs/dsp/dsd-words-notes.md "Small inputs" and "Quiet two-bit words"
#[test]
fn very_small_samples_are_silence_also_through_release() {
    let quiet = vec![0.; 32768];
    let tiny = vec![f64::from_bits(1); quiet.len()];
    for s in &CATALOGUE {
        let mut m = build(s);
        let first = play(&mut *m, &quiet);
        m.reset();
        assert!(play(&mut *m, &tiny) == first, "{}", s.name);
        m.reset();
        play(&mut *m, &[0.8; 256]);
        let release = play(&mut *m, &quiet);
        m.reset();
        play(&mut *m, &[0.8; 256]);
        let split: Vec<_> = tiny.chunks(8).flat_map(|x| play(&mut *m, x)).collect();
        assert!(release == split, "{}", s.name);
    }
}
