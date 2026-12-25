// SPDX-License-Identifier: MIT
//! The words against 60-digit arithmetic, and the promises of streaming: block sizes, reset, channels, odd inputs, no allocation.

use dsp_api::{Quantiser, Registry, Setup};
use dsp_dither::{Mode, quantiser, register};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;
thread_local!(static ALLOCATIONS: Cell<u64> = const { Cell::new(0) });
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|n| n.set(n.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn run(q: &mut dyn Quantiser, input: &[f64]) -> Vec<i32> {
    let mut words = vec![0; input.len()];
    q.process(input, &mut words);
    words
}

fn music(len: usize) -> Vec<f64> {
    (0..len).map(|n| 0.6 * (n as f64 * 0.031).sin() + 0.3 * (n as f64 * 0.0007).cos()).collect()
}

/// tests/reference.txt comes from design/reference.py, which rebuilds design, generator and loop from the formulas.
#[test]
fn equals_the_60_digit_reference() {
    let mut cases = 0;
    for line in include_str!("reference.txt").lines() {
        let f: Vec<&str> = line.split(' ').collect();
        let mode = Mode::from_name(f[0]).unwrap();
        let input: Vec<f64> = (0..1500i64).map(|n| ((n * 40503 + 12345) % 65536 - 32768) as f64 / 40000.0).collect();
        let mut q = quantiser(mode, f[1].parse().unwrap(), f[2].parse().unwrap(), f[3].parse().unwrap(), f[4].parse().unwrap()).unwrap();
        let words = run(q.as_mut(), &input);
        let first: Vec<i32> = f[6..].iter().map(|w| w.parse().unwrap()).collect();
        assert_eq!(words[..4], first[..], "{line}");
        let sum = words.iter().fold(0u64, |h, &w| h.wrapping_mul(1_099_511_628_211).wrapping_add(w as u32 as u64));
        assert_eq!(sum, f[5].parse::<u64>().unwrap(), "{line}");
        cases += 1;
    }
    assert_eq!(cases, 176);
}

#[test]
fn block_sizes_and_reset_change_nothing() {
    let input = music(10_000);
    for mode in Mode::ALL {
        let mut q = quantiser(mode, 705_600, 20, 3, 1).unwrap();
        let whole = run(q.as_mut(), &input);
        q.reset();
        let mut pieces = Vec::new();
        let (mut rest, mut size) = (&input[..], 0);
        while !rest.is_empty() {
            let (now, later) = rest.split_at((size * size % 97).min(rest.len())); // 0, 1, 4, 9 ... samples
            pieces.extend(run(q.as_mut(), now));
            rest = later;
            size += 1;
        }
        assert!(whole == pieces, "{mode:?}");
    }
}

#[test]
fn rounding_is_bit_perfect_for_words_that_fit() {
    for bits in 16..=32 {
        let scale = (1u64 << (bits - 1)) as f64;
        let words: Vec<i32> = (0..100_000i64).map(|n| ((n * 2_654_435_761) as i32) >> (32 - bits) << (32 - bits)).chain([i32::MIN]).collect();
        let input: Vec<f64> = words.iter().map(|&w| (w >> (32 - bits)) as f64 / scale).collect();
        assert!(run(quantiser(Mode::Round, 44_100, bits, 0, 0).unwrap().as_mut(), &input) == words);
    }
}

#[test]
fn output_uses_only_its_bits_and_both_rails() {
    let input: Vec<f64> = (0..4000).map(|n| if n % 200 < 100 { 1.0 } else { -1.0 }).collect();
    for mode in Mode::ALL {
        for bits in 16..=32 {
            let words = run(quantiser(mode, 352_800, bits, 0, 0).unwrap().as_mut(), &input);
            let (low, high) = (*words.iter().min().unwrap(), *words.iter().max().unwrap());
            assert_eq!((low, high), (i32::MIN, i32::MAX >> (32 - bits) << (32 - bits)), "{mode:?} {bits}");
            assert!(words.iter().all(|w| w & ((1u64 << (32 - bits)) - 1) as i32 == 0));
        }
    }
    assert!(quantiser(Mode::Tri, 44_100, 15, 0, 0).is_none() && quantiser(Mode::Tri, 44_100, 33, 0, 0).is_none());
    assert!(quantiser(Mode::Tri, 0, 16, 0, 0).is_none());
}

/// Garbage of every kind, then music. The noise stays inside its bound during the garbage and is as before afterwards.
#[test]
fn survives_any_input() {
    let tail = music(4000);
    let garbage: Vec<Vec<f64>> = vec![
        vec![f64::NAN; 3000],
        vec![f64::INFINITY; 3000],
        (0..3000).map(|n| if n % 2 == 0 { f64::MAX } else { f64::NEG_INFINITY }).collect(),
        (0..3000).map(|n| 5e-324 * (n % 3) as f64).collect(),
        (0..200_000u64).map(|n| f64::from_bits(n.wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29).wrapping_mul(0xbf58_476d_1ce4_e5b9))).collect(),
        vec![1.0; 200_000],
        (0..200_000).map(|n| if n % 7 < 3 { 3.0 } else { -3.0 }).collect(),
    ];
    for mode in Mode::ALL {
        for bits in [16, 24, 32] {
            let scale = (1u64 << (bits - 1)) as f64;
            let step = (1u64 << (32 - bits)) as f64;
            let largest = |input: &[f64], words: &[i32]| {
                input.iter().zip(words).fold(0f64, |top, (&x, &w)| {
                    let clean = if x.is_nan() { 0.0 } else { x.clamp(-1.0, 1.0) };
                    top.max((w as f64 / step - clean * scale).abs())
                })
            };
            let mut q = quantiser(mode, 352_800, bits, 5, 0).unwrap();
            for input in &garbage {
                let words = run(q.as_mut(), input);
                assert!(largest(input, &words) < 18.5, "{mode:?} {bits}"); // 1.5 times the sum of |h|, plus clipping
                let after = run(q.as_mut(), &tail);
                assert!(largest(&tail, &after) < 18.5, "{mode:?} {bits}");
            }
        }
    }
}

#[test]
fn channels_and_seeds_are_independent() {
    let silence = vec![0.0; 200_000];
    for mode in [Mode::Tri, Mode::Bell, Mode::Gaussian, Mode::Shelf9, Mode::Slope15, Mode::Slope5, Mode::WideRect, Mode::NarrowBell, Mode::Step9] {
        let runs: Vec<Vec<f64>> = [(1, 0), (1, 1), (1, 7), (2, 0)]
            .map(|(seed, channel)| run(quantiser(mode, 192_000, 16, seed, channel).unwrap().as_mut(), &silence))
            .iter()
            .map(|w| w.iter().map(|&w| w as f64 / 65536.0).collect())
            .collect();
        for a in 0..4 {
            for b in 0..a {
                let dot = |x: &[f64], y: &[f64]| x.iter().zip(y).map(|(p, q)| p * q).sum::<f64>();
                let r = dot(&runs[a], &runs[b]) / (dot(&runs[a], &runs[a]) * dot(&runs[b], &runs[b])).sqrt();
                assert!(r.abs() < 0.015, "{mode:?}: correlation {r}"); // shaped noise has fewer independent values than samples
            }
        }
    }
}

#[test]
fn streaming_does_not_allocate() {
    let input = music(4096);
    let mut words = vec![0; 4096];
    for mode in Mode::ALL {
        let mut q = quantiser(mode, 768_000, 24, 0, 1).unwrap();
        let before = ALLOCATIONS.with(Cell::get);
        q.process(&input, &mut words);
        q.reset();
        q.process(&input, &mut words);
        assert_eq!(ALLOCATIONS.with(Cell::get), before);
    }
}

#[test]
fn registry_makes_one_per_channel_and_refuses_what_does_harm() {
    let mut parts = Registry::new();
    register(&mut parts);
    for mode in Mode::ALL {
        let make = parts.quantiser(mode.name()).unwrap();
        let setup = |rate_hz, bits| Setup { rate_hz, bits, channels: 2 };
        let mut pair = make(&setup(768_000, 24)).unwrap();
        let silence = [1e-5; 256];
        let (left, right) = pair.split_at_mut(1);
        assert_eq!(run(left[0].as_mut(), &silence) == run(right[0].as_mut(), &silence), mode == Mode::Round);
        assert!(make(&setup(768_000, 15)).is_none());
        assert_eq!(make(&setup(48_000, 24)).is_some(), mode.lowest_rate() <= 48_000);
    }
}

// SOURCE: own | the one-pass registry must produce the original seed and jump sequence at every channel index
#[test]
fn registry_matches_individual_channels() {
    let mut parts = Registry::new();
    register(&mut parts);
    let input = music(1024);
    let setup = Setup { channels: 64, bits: 23, rate_hz: 768_000 };
    for mode in Mode::ALL {
        let mut all = parts.quantiser(mode.name()).unwrap()(&setup).unwrap();
        for c in [0, 1, 2, 31, 63] {
            let mut q = quantiser(mode, setup.rate_hz, setup.bits, 1, c as u32).unwrap();
            assert_eq!(run(&mut *all[c], &input), run(&mut *q, &input));
        }
    }
}

// SOURCE: own | docs/dsp/dither-notes.md "Clipped crests". Force outstanding corrections across calls and reset.
#[test]
fn clipping_cannot_spill_into_silence_or_change_with_blocks() {
    let x: Vec<_> = [1.0, 1.0, 0.99, -1.0, -0.9, 0.0, 0.0, 0.0].into_iter().cycle().take(4096).collect();
    for mode in Mode::ALL {
        let mut q = quantiser(mode, 705_600, 16, 1, 0).unwrap();
        let whole = run(&mut *q, &x);
        q.process(&[1.0; 256], &mut [0; 256]);
        q.reset();
        let mut split = vec![0; x.len()];
        for (v, w) in x.iter().zip(&mut split) {
            q.process(std::slice::from_ref(v), std::slice::from_mut(w));
        }
        assert_eq!(whole, split);
        let half: Vec<_> = x.iter().map(|v| v * 0.5).collect();
        let raw = run(&mut *quantiser(mode, 705_600, 17, 1, 0).unwrap(), &half);
        for (i, v) in x.iter().enumerate() {
            if *v == 0.0 {
                assert_eq!(whole[i] >> 16, raw[i] >> 15);
            }
        }
    }
}

#[test]
fn mask_follow_never_allocates_even_on_first_analysis() {
    let input = music(8192);
    let mut words = vec![0; input.len()];
    for rate in [44_100, 96_000, 192_000] {
        let mut q = dsp_dither::mask_follow(rate, 16, 7, 1).unwrap();
        let before = ALLOCATIONS.with(Cell::get);
        q.process(&input, &mut words);
        q.reset();
        q.process(&input, &mut words);
        assert_eq!(ALLOCATIONS.with(Cell::get), before);
    }
}

/// The words of every mode, among them those that the 60-digit reference leaves out: music over full scale, noise, silence. A new mode or a change of
/// the loop must not move them.
#[test]
fn the_words_are_pinned() {
    let mut input: Vec<f64> = (0..20_000).map(|n| 1.01 * (n as f64 * 0.01).sin()).collect();
    input.extend((0..20_000i64).map(|n| (n * 40503 % 65536 - 32768) as f64 / 1e5));
    input.extend([0.0; 10_000]);
    let sums: Vec<(&str, u64)> = Mode::ALL
        .iter()
        .map(|mode| {
            let words = [44_100, 192_000, 705_600].into_iter().filter_map(|rate| quantiser(*mode, rate, 18, 1, 1)).flat_map(|mut q| run(q.as_mut(), &input));
            (mode.name(), words.fold(0u64, |h, w| h.wrapping_mul(1_099_511_628_211).wrapping_add(w as u32 as u64)))
        })
        .collect();
    assert_eq!(sums, PINNED);
}
const PINNED: &[(&str, u64)] = &[
    ("rounding", 14576017727443222528), ("rectangular", 736432348341469184), ("triangular", 17091217116701523968),
    ("triangular-high", 6651134175500484608), ("bell", 13890835287906287616), ("gaussian", 8517298581730312192), ("shelf-1", 5840136600508825600),
    ("peak-1", 1762738609402150912), ("slope-4", 3025508010998071296), ("fir-4", 9357339194225000448), ("shelf-5", 1563031762631475200),
    ("deep-5", 4543353870042873856), ("shelf-9", 12088859287597432832), ("deep-9", 13123382474291445760), ("slope-15", 6297446554428735488),
    ("slope-5", 11747413385413001216), ("wide-rect", 7227603518997954560), ("treble", 18041712970844471296), ("rise-1", 12004086305263026176),
    ("bell-narrow", 16878221803860164608), ("tilt-4", 2057209741815611392), ("step-5", 11350916890052231168), ("step-9", 16193362362031865856),
];
