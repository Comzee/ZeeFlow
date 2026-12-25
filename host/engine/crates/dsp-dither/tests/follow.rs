// SPDX-License-Identifier: MIT
//! Safety and streaming contract of the moving shaper, through the player's factory.
use dsp_api::{Quantiser, Registry, Setup};

const RATES: [u32; 6] = [44100, 48000, 88200, 96000, 176400, 192000];

fn make(rate_hz: u32, bits: u32) -> Vec<Box<dyn Quantiser>> {
    let mut parts = Registry::new();
    dsp_dither::register(&mut parts);
    parts.quantiser("mask-follow").unwrap()(&Setup { rate_hz, bits, channels: 2 }).unwrap()
}

#[test]
fn rails_garbage_and_cut_to_silence() {
    let mut x = vec![1.0; 1051];
    x.extend([-1.0; 1801]);
    x.extend((0..32768).map(|i| match i % 9 {
        0 => f64::NAN,
        1 => f64::INFINITY,
        2 => -1e300,
        3 => f64::NEG_INFINITY,
        4 => 5e-324,
        5 => 1.05,
        6 => -1.05,
        7 => 0.0,
        _ => f64::from_bits((i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)),
    }));
    x.extend([0.0; 4000]);
    let clean: Vec<_> = x.iter().map(|v| if v.abs() <= 2.0 { v.clamp(-1., 1.) } else { 0. }).collect();
    for rate in RATES {
        for bits in [16, 18, 20, 24, 32] {
            let mut q = make(rate, bits).remove(0);
            let mut a = vec![0; x.len()];
            let mut b = a.clone();
            q.process(&x, &mut a);
            q.reset();
            q.process(&clean, &mut b);
            assert_eq!(a, b);
            let shift = 32 - bits;
            assert_eq!(*a.iter().max().unwrap(), i32::MAX >> shift << shift);
            assert_eq!(*a.iter().min().unwrap(), i32::MIN);
            for (word, v) in a.into_iter().zip(&clean) {
                assert_eq!(word >> shift << shift, word);
                let error = (word >> shift) as f64 - v * (1u64 << (bits - 1)) as f64;
                assert!(error.abs() <= 32.0, "{rate} {bits} {v} {error}");
            }
        }
    }
}

#[test]
fn seek_during_motion_and_join_in_any_pieces() {
    for rate in RATES {
        let mut pair = make(rate, 16);
        let x: Vec<_> = (0..17161).map(|n| {
            let level = [0., 0.01, 0.9, 1e-6, 0.4][n / 537 % 5];
            level * (n as f64 * 0.0735).sin()
        }).collect();
        let mut a = vec![0; x.len()];
        let mut b = a.clone();
        pair[0].process(&x, &mut a);
        pair[1].process(&x, &mut b);
        assert_ne!(a, b);
        for chunk in [1, 67, 1024] {
            pair[0].process(&x[..149], &mut b[..149]);
            pair[0].reset();
            for (input, output) in x.chunks(chunk).zip(b.chunks_mut(chunk)) {
                pair[0].process(&[], &mut []);
                pair[0].process(input, output);
            }
            assert_eq!(a, b);
        }
    }
}

#[test]
fn setup_and_channel_isolation() {
    let mut parts = Registry::new();
    dsp_dither::register(&mut parts);
    let make = parts.quantiser("mask-follow").unwrap();
    let setup = Setup { rate_hz: 48_000, bits: 18, channels: 2 };
    for rate_hz in [0, 44099, 192001, u32::MAX] {
        assert!(make(&Setup { rate_hz, ..setup }).is_none());
    }
    for bits in [0, 15, 33, u32::MAX] {
        assert!(make(&Setup { bits, ..setup }).is_none());
    }
    for channels in [0, usize::MAX] {
        assert!(make(&Setup { channels, ..setup }).is_none());
    }
    assert!(dsp_dither::mask_follow(48_000, 18, 1, u32::MAX).is_none());
    let mut pair = make(&setup).unwrap();
    let mut a = vec![0; 20000];
    let mut b = a.clone();
    let silent = vec![0.; a.len()];
    pair[0].process(&vec![0.9; a.len()], &mut a);
    pair[1].process(&silent, &mut a);
    let mut right = dsp_dither::mask_follow(48_000, 18, 1, 1).unwrap();
    right.process(&silent, &mut b);
    assert_eq!(a, b);
    pair[0].reset();
    pair[0].process(&silent, &mut b);
    let dot = |x: &[i32], y: &[i32]| x.iter().zip(y).map(|(&u,&v)| u as f64 * v as f64).sum::<f64>();
    assert!(dot(&a, &b).abs() < 0.05 * (dot(&a, &a)*dot(&b, &b)).sqrt());
}

// The same fractional input in steps at two very different levels must
// exercise the same quiet filter. Against a loud source the filter must move.
#[test]
fn constant_floor_at_minus_100_and_real_motion_above_it() {
    for rate in RATES {
        let n = rate as usize / 4;

        for bits in [16, 18, 20] {
            let mut q = dsp_dither::mask_follow(rate, bits, 91, 0).unwrap();
            let sine: Vec<_> = (0..n).map(|i| (i as f64 * std::f64::consts::TAU * 997. / rate as f64).sin()).collect();
            let x: Vec<_> = sine.iter().map(|v| v * 1e-5).collect();
            let mut y = vec![0; n];
            q.process(&x, &mut y);
            let fit = y.iter().zip(&sine).map(|(&w, v)| w as f64 * v).sum::<f64>()
                / (sine.iter().map(|v| v*v).sum::<f64>() * 2147483648.);
            assert!((fit / 1e-5 - 1.).abs() < 0.035, "{rate} {bits} {fit}");
            let mut fine = dsp_dither::mask_follow(rate, bits+12, 91, 0).unwrap();
            let mut z = vec![0; n];
            fine.process(&x.iter().map(|v| v/4096.).collect::<Vec<_>>(), &mut z);
            assert!(y.iter().zip(&z).all(|(&a,&b)| a >> 12 == b));
            q.reset();
            fine.reset();
            q.process(&x.iter().map(|v| v*4096.).collect::<Vec<_>>(), &mut y);
            fine.process(&x, &mut z);
            assert!(y.iter().zip(&z).take(200).all(|(&a,&b)| a >> 12 == b));
            assert!(y.iter().zip(&z).skip(n/2).any(|(&a,&b)| a >> 12 != b));
        }
    }
}

#[test]
fn matches_fifty_digit_time_varying_polynomial() {
    for line in include_str!("follow.txt").lines() {
        let v: Vec<u64> = line.split_whitespace().map(|s| s.parse().unwrap()).collect();
        let mut q = dsp_dither::mask_follow(v[0] as u32, v[1] as u32, v[2], 0).unwrap();
        let hop = v[3] as usize;
        let x: Vec<_> = (0..8*hop).map(|i| {
            let value = ((i*40503+12345) % 65536) as f64 - 32768.;
            value / if (3*hop..6*hop).contains(&i) { 67108864. } else { 131072. }
        }).collect();
        let mut words = vec![0; x.len()];
        q.process(&x, &mut words);
        let sum = words.iter().fold(0u64, |h, &w| h.wrapping_mul(1_099_511_628_211).wrapping_add(w as u32 as u64));
        assert_eq!(sum, v[4], "{line}");
    }
}

// Compare an isolated full-scale crest with the same integer-valued input
// shifted safely down, before the first possible analysis update.
#[test]
fn repay_only_on_the_same_high_rate_crest() {
    for rate in [44100, 192000] {
        let mut seen = false;
        for seed in 0..12 {
            let mut q = dsp_dither::mask_follow(rate, 16, seed, 0).unwrap();
            let mut raw = [0; 2];
            q.process(&[0., 0.], &mut raw);
            let lost = ((raw[0] >> 16) + 1).clamp(0, 4);
            seen |= lost > 0;
            for next in [0., -0.75, 0.75] {
                q.reset();
                let mut out = [0; 2];
                q.process(&[1., next], &mut out);
                let payment = if rate >= 176400 && next > 0. { lost } else { 0 };
                assert_eq!(out[1] >> 16, (next*32768.) as i32 + (raw[1] >> 16) + payment);
            }
        }
        assert!(seen);
    }
}
