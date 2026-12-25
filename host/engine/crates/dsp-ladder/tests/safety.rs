// SPDX-License-Identifier: MIT
//! What must never be loud, never wait and never depend on how the music is cut into blocks. Written before the shapers.

use dsp_api::Quantiser;
use dsp_ladder::{Kind, LIFT, quantiser, shapes::SHAPES};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::f64::consts::TAU;

struct Counting;
thread_local!(static CALLS: Cell<usize> = const { Cell::new(0) });
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let _ = CALLS.try_with(|a| a.set(a.get() + 1));
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let _ = CALLS.try_with(|a| a.set(a.get() + 1));
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static COUNTING: Counting = Counting;

const KINDS: [Kind; 2] = [Kind::Quiet, Kind::Lifted];

/// Words as whole steps of the word length.
fn run(q: &mut dyn Quantiser, x: &[f64]) -> Vec<i64> {
    let mut words = vec![0i32; x.len()];
    q.process(x, &mut words);
    let shift = 32 - q.bits();
    assert!(words.iter().all(|w| w & ((1i64 << shift) - 1) as i32 == 0), "more bits than asked for");
    words.iter().map(|w| (*w >> shift) as i64).collect()
}

fn each(mut test: impl FnMut(Kind, u32, u32, f64)) {
    for kind in KINDS {
        for s in &SHAPES {
            for bits in [16, 18, 20, 24, 32] {
                test(kind, s.rate_hz, bits, s.reach);
            }
        }
    }
}

/// The farthest a word may be from the music, in steps: the noise, the lift, and what the scale takes from this sample.
fn room(kind: Kind, bits: u32, reach: f64, x: f64) -> f64 {
    let full = 2f64.powi(bits as i32 - 1);
    let lift = if kind == Kind::Lifted { LIFT * full } else { 0.0 } + 1.0;
    reach + lift + x.abs() * (reach + lift + 3.0)
}

#[test]
fn nothing_passes_full_scale_and_no_word_strays() {
    let mut noise = 1u64;
    let mut random = || {
        noise = noise.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (noise >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    };
    each(|kind, rate, bits, reach| {
        let full = 2f64.powi(bits as i32 - 1);
        let tones: Vec<f64> = (0..6000).map(|n| (TAU * 997.0 * n as f64 / rate as f64).sin()).collect();
        let square: Vec<f64> = (0..6000).map(|n| if n / 700 % 2 == 0 { 1.0 } else { -1.0 }).collect();
        let nyquist: Vec<f64> = (0..6000).map(|n| if n % 2 == 0 { 1.0 } else { -1.0 }).collect();
        let hiss: Vec<f64> = (0..6000).map(|_| random()).collect();
        let mut q = quantiser(kind, rate, bits, 1, 0).unwrap();
        for x in [&tones, &square, &nyquist, &hiss, &vec![1.0; 6000], &vec![-1.0; 6000]] {
            for (x, w) in x.iter().zip(run(q.as_mut(), x)) {
                assert!((w as f64) < full && w as f64 >= -full);
                let off = (w as f64 - x * full).abs();
                assert!(off <= room(kind, bits, reach, *x) + 1e-6, "{kind:?} {rate} Hz {bits} bits: {off} steps at {x}");
            }
        }
    });
}

#[test]
fn broken_samples_are_silence_and_leave_no_trace() {
    each(|kind, rate, bits, reach| {
        let quiet: Vec<f64> = (0..20_000).map(|n| 1e-3 * (TAU * 997.0 * n as f64 / rate as f64).sin()).collect();
        let mut bad = quiet.clone();
        for (i, v) in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, f64::MAX, -f64::NAN, 5e-324].into_iter().enumerate() {
            bad[2000 + 100 * i] = v;
        }
        let full = 2f64.powi(bits as i32 - 1);
        let mut q = quantiser(kind, rate, bits, 1, 0).unwrap();
        for (n, (x, w)) in bad.iter().zip(run(q.as_mut(), &bad)).enumerate() {
            let meant = if x.abs() <= 2.0 { *x } else { 0.0 };
            let off = (w as f64 - meant * full).abs();
            assert!(off <= room(kind, bits, reach, meant) + 1e-6, "{kind:?} {rate} Hz {bits} bits, sample {n}: {off} steps");
        }
        // Nothing but broken samples.
        for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, 2.1] {
            assert!(run(q.as_mut(), &[v; 3000]).iter().all(|w| (*w as f64).abs() <= room(kind, bits, reach, 0.0) + 1e-6));
        }
        let after = run(q.as_mut(), &quiet);
        assert!(quiet.iter().zip(after).skip(1).all(|(x, w)| (w as f64 - x * full).abs() <= room(kind, bits, reach, *x) + 1e-6));
    });
}

/// The volume jumps from nothing to full and back: the lift is the same small constant at every volume.
#[test]
fn a_jump_of_the_volume_finds_nothing_left_standing() {
    for s in &SHAPES {
        let mut q = quantiser(Kind::Lifted, s.rate_hz, 20, 1, 0).unwrap();
        let x: Vec<f64> = (0..60_000).map(|n| (TAU * 997.0 * n as f64 / s.rate_hz as f64).sin() * [1.0, 1e-5, 1.0, 1e-3, 0.0, 1.0][n / 10_000]).collect();
        for (x, w) in x.iter().zip(run(q.as_mut(), &x)) {
            assert!((w as f64 - x * 524_288.0).abs() <= room(Kind::Lifted, 20, s.reach, *x) + 1e-6);
        }
    }
}

/// From rest the lift comes in slowly, and in digital silence it goes the same way back: then the words are exactly zero.
#[test]
fn silence_ends_at_zero_without_a_step() {
    for kind in KINDS {
        for s in &SHAPES {
            let hz = s.rate_hz as usize;
            let mut q = quantiser(kind, s.rate_hz, 16, 1, 0).unwrap();
            assert_eq!(q.settle(), 0, "at rest from the start");
            assert!(run(q.as_mut(), &vec![0.0; 5000]).iter().all(|w| *w == 0), "silence before the music is silence");
            let music: Vec<f64> = (0..hz / 4).map(|n| 1e-4 * (TAU * 300.0 * n as f64 / hz as f64).sin()).collect();
            let playing = run(q.as_mut(), &music);
            let rest = if kind == Kind::Lifted { q.settle() } else { hz / 5 }; // the other adds nothing that a stream has to wait for
            assert!(rest > 0 && rest <= hz / 5 && (q.settle() > 0) == (kind == Kind::Lifted), "{rest} samples to rest");
            let leaving = run(q.as_mut(), &vec![0.0; rest]);
            assert_eq!(q.settle(), 0);
            assert!(run(q.as_mut(), &vec![0.0; 3000]).iter().all(|w| *w == 0), "{kind:?} {hz}: rests at zero");
            // The mean of 1 ms never moves by more than the slope of the ramp and the noise.
            let all: Vec<f64> = music.iter().map(|x| x * 32768.0).chain(vec![0.0; rest]).zip(playing.iter().chain(&leaving)).map(|(x, w)| *w as f64 - x).collect();
            let block = hz / 1000;
            let means: Vec<f64> = all.chunks_exact(block).map(|b| b.iter().sum::<f64>() / block as f64).collect();
            let lift = if kind == Kind::Lifted { 41.0 } else { 0.0 } + 0.382; // both add this part of a step
            // The ramp's steepest point is 15/8 of its mean slope: 1 ms of 50.
            // The noise: six times the spread of the difference of two means, from what the filter leaves at 0 Hz, no less than a tenth.
            let left: f64 = s.b.iter().zip(&s.a).map(|(b, a)| (1.0 + b[0] + b[1]) / (1.0 + a[0] + a[1])).product();
            let most = lift * 1.875 / 50.0 + 6.0 * (left.powi(2).max(0.01) / 6.0 * 2.0 / block as f64).sqrt() + 2.0 * s.reach / block as f64;
            assert!(means[0].abs() < most && means.windows(2).all(|m| (m[1] - m[0]).abs() < most), "{kind:?} {hz}");
            let middle = &means[100..240];
            let mean = middle.iter().sum::<f64>() / middle.len() as f64;
            assert!((mean - lift).abs() < 0.05, "{kind:?} {hz}: {mean} steps of lift, not {lift}");
        }
    }
}

/// Music that comes back while the lift falls: no corner on the way, and `settle` is right to the sample whatever went before.
#[test]
fn the_lift_goes_all_the_way_before_it_turns() {
    let s = &SHAPES[0];
    let (hold, ramp) = (4410, 2205);
    for gap in [0, 1, 2204, 2205, 2206, 4408, 4409, 4410, 4411, 5000, 5500, 6614, 6615, 6616, 7000, 9000] {
        for music in [1, 2, 1000, 2204, 2205, 2206, 9000] {
            let mut q = quantiser(Kind::Lifted, s.rate_hz, 32, 1, 0).unwrap();
            let x: Vec<f64> = [(3e-9, 6000), (0.0, gap), (3e-9, music)].iter().flat_map(|(x, n)| vec![*x; *n]).collect();
            let mut words = run(q.as_mut(), &x);
            let rest = q.settle();
            assert!(rest >= hold + ramp - 1 && rest <= hold + 2 * ramp, "{gap} {music}: {rest}");
            for left in (0..rest).rev() {
                words.extend(run(q.as_mut(), &[0.0]));
                assert_eq!(q.settle(), left, "{gap} {music}");
            }
            assert!(run(q.as_mut(), &[0.0; 100]).iter().all(|w| *w == 0));
            // At 32 bits the lift is 1.4 million steps and the noise two or three: the bend of the way is seen by itself, 1.7 steps at most.
            let bend = words.windows(3).map(|w| (w[2] as i64 - 2 * w[1] as i64 + w[0] as i64).abs()).max().unwrap();
            assert!(bend < 4 * (2.0 * s.reach) as i64 + 10, "{gap} {music}: a corner of {bend} steps");
        }
    }
}

#[test]
fn blocks_of_any_size_a_reset_and_the_channels() {
    for kind in KINDS {
        for s in &SHAPES {
            let x: Vec<f64> = (0..30_000).map(|n| if n % 20_000 < 15_000 { 0.3 * (n as f64 * 0.013).sin() } else { 0.0 }).collect();
            let make = |c| quantiser(kind, s.rate_hz, 18, 7, c).unwrap();
            let whole = run(make(0).as_mut(), &x);
            let mut q = make(0);
            let mut rest = &x[..];
            let mut parts = Vec::new();
            for size in [0, 1, 2, 3, 5, 64, 1023, 4096, 7].into_iter().cycle() {
                let (now, then) = rest.split_at(size.min(rest.len()));
                parts.extend(run(q.as_mut(), now));
                rest = then;
                if rest.is_empty() {
                    break;
                }
            }
            assert!(whole == parts, "{kind:?} {}: the block size changes the words", s.rate_hz);
            q.reset();
            assert!(whole == run(q.as_mut(), &x), "a reset is a new start");
            // Two channels with the same input: what they add to it has nothing in common. A constant, so that the steps between words are noise alone.
            let noise = |channel| -> Vec<f64> { run(make(channel).as_mut(), &[0.01; 25_000]).windows(2).skip(5000).map(|w| (w[1] - w[0]) as f64).collect() };
            let (l, r) = (noise(0), noise(1));
            let of = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
            let alike = of(&l, &r) / (of(&l, &l) * of(&r, &r)).sqrt();
            assert!(alike.abs() < 0.04, "{kind:?} {}: {alike:.3} of the channels' noise is the same", s.rate_hz);
        }
    }
}

/// One channel silent, the other loud: the silent one rests at zero.
#[test]
fn a_silent_channel_stays_silent() {
    let mut pair = [0, 1].map(|c| quantiser(Kind::Lifted, 96_000, 16, 1, c).unwrap());
    let loud: Vec<f64> = (0..50_000).map(|n| (n as f64 * 0.05).sin()).collect();
    assert!(run(pair[0].as_mut(), &loud).iter().any(|w| *w > 32_000));
    assert!(run(pair[1].as_mut(), &vec![0.0; 50_000]).iter().all(|w| *w == 0));
}

#[test]
fn the_audio_path_never_allocates() {
    for kind in KINDS {
        for s in &SHAPES {
            let mut q = quantiser(kind, s.rate_hz, 20, 1, 0).unwrap();
            let x: Vec<f64> = (0..50_000).map(|n| if n < 20_000 { 0.5 * (n as f64 * 0.01).sin() } else { 0.0 }).collect();
            let mut words = vec![0; x.len()];
            let before = CALLS.get();
            q.process(&x, &mut words);
            q.settle();
            q.reset();
            q.process(&x[..100], &mut words[..100]);
            assert_eq!(CALLS.get(), before);
        }
    }
}

#[test]
fn what_it_does_not_offer_it_refuses() {
    for kind in KINDS {
        for (rate, bits) in [(44_100, 15), (44_100, 33), (0, 16), (22_050, 16), (100_000, 16), (3_072_000, 16)] {
            assert!(quantiser(kind, rate, bits, 1, 0).is_none(), "{rate} Hz, {bits} bits");
        }
    }
}
