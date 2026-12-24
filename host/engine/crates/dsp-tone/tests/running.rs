// SPDX-License-Identifier: MIT
//! The running code against high-precision arithmetic; block sizes, reset, hostile input.
mod common;
use common::*;
use dsp_api::Process;
use dsp_tone::biquad::{Biquad, Cascade};
use dsp_tone::delay::{Delay, DsdDelay, DSD_SILENCE};
use dsp_tone::loudness::{Loudness, LoudnessSpec};
use dsp_tone::section::*;

fn exact(d: &[Biquad], x: &[f64]) -> Vec<f64> {
    let mut y: Vec<Dd> = x.iter().map(|x| (*x).into()).collect();
    for s in d {
        let (mut u, mut v) = (Dd(0.0, 0.0), Dd(0.0, 0.0));
        for x in &mut y {
            let i = *x;
            let o = i * s.b0.into() + u;
            u = u + i * s.b1.into() + -(o * s.a1.into()) + v;
            v = v + i * s.b2.into() + -(o * s.a2.into());
            *x = o;
        }
    }
    y.iter().map(|y| y.0).collect()
}

#[test]
fn round_off_is_out_of_reach_at_20_hz_and_any_rate() {
    for (rate, n) in [(44_100u32, 100_000), (768_000, 800_000), (49_152_000, 5_000_000)] {
        let s = Section::new(Kind::Peak, 20.0, Width::Q(8.0), 12.0).unwrap();
        let d = s.design(rate as f64, Curve::Analog).unwrap();
        let mut noise = Noise(3);
        // a loud tone on the filter's own frequency, one in the middle, and noise
        let x: Vec<f64> = (0..n).map(|i| 0.35 * (omega(20.0, rate) * i as f64).sin() + 0.1 * (omega(997.0, rate) * i as f64).sin() + 0.05 * noise.next()).collect();
        let want = exact(&d, &x);
        let mut y = x;
        Cascade::new(d).process(&mut y);
        let e = rms_db(y.iter().zip(&want).map(|(a, b)| a - b));
        println!("20 Hz, Q 8, +12 dB at {rate} Hz: round-off {e:.1} dBFS");
        assert!(e < -270.0);
    }
}

fn processes() -> Vec<(&'static str, Box<dyn Process>)> {
    let d = |hz: f64| Section::new(Kind::Peak, hz, Width::Q(2.0), 9.0).unwrap().design(48000.0, Curve::Analog).unwrap();
    vec![
        ("cascade", Box::new(Cascade::new(d(30.0).into_iter().chain(d(15000.0))))),
        ("delay", Box::new(Delay::new(77))),
        ("loudness", Box::new(Loudness::new(LoudnessSpec::default(), 48000, -40.0).unwrap())),
    ]
}

#[test]
fn block_sizes_do_not_matter_and_reset_is_clean() {
    let x = Noise(21).vec(20_000);
    for (name, mut p) in processes() {
        let mut whole = x.clone();
        p.process(&mut whole);
        for size in [1, 7, 64, 1000, 4097] {
            p.reset();
            let mut y = x.clone();
            y.chunks_mut(size).for_each(|b| p.process(b));
            assert!(y.iter().zip(&whole).all(|(a, b)| a.to_bits() == b.to_bits()), "{name}, blocks of {size}");
        }
    }
}

#[test]
fn hostile_input_does_no_lasting_harm() {
    for (name, mut p) in processes() {
        let mut bad = Noise(4).vec(5000);
        for (i, v) in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, 1e-310, f64::MAX].into_iter().enumerate() {
            bad[100 + 300 * i] = v;
        }
        p.process(&mut bad);
        // Only the values themselves may come out again, and only of the plain delay.
        if name != "delay" {
            assert!(bad.iter().all(|x| x.is_finite() && x.abs() < 1e4), "{name}");
        }
        let mut quiet = vec![0.0; 400_000];
        p.process(&mut quiet);
        assert!(quiet[399_000..].iter().all(|x| x.abs() < 1e-14), "{name} is silent again");
        let mut after = Noise(8).vec(3000);
        let mut fresh = after.clone();
        p.process(&mut after);
        p.reset();
        p.process(&mut fresh);
        assert!(after.iter().zip(&fresh).all(|(a, b)| (a - b).abs() < 1e-12), "{name} works as before");
    }
}

/// Numbers too small for full precision are a hundred times slower to work with, and no sound.
#[test]
fn nothing_is_computed_with_denormals() {
    for (name, mut p) in processes().into_iter().filter(|(n, _)| *n != "delay") {
        let mut x: Vec<f64> = Noise(3).vec(1000).into_iter().map(|v| v * 1e-305).collect();
        p.process(&mut x);
        assert!(x.iter().all(|v| *v == 0.0), "{name}");
    }
}

#[test]
fn dsd_delay_moves_whole_bits_and_changes_none() {
    let mut noise = Noise(6);
    let bits: Vec<u8> = (0..500).map(|_| (noise.next().to_bits() >> 20) as u8).collect();
    let bit = |v: &[u8], i: usize| v[i / 8] >> (7 - i % 8) & 1;
    for delay in [0, 1, 7, 8, 13, 160, 1001] {
        let mut whole = bits.clone();
        let mut d = DsdDelay::new(delay);
        d.process(&mut whole);
        for i in delay..bits.len() * 8 {
            assert_eq!(bit(&whole, i), bit(&bits, i - delay), "delay {delay}, bit {i}");
        }
        // Before the music: the idle pattern, half ones.
        let ones: u32 = (0..delay / 8).map(|i| whole[i].count_ones()).sum();
        assert_eq!(ones as usize, delay / 8 * 4);
        d.reset();
        let mut parts = bits.clone();
        parts.chunks_mut(3).for_each(|b| d.process(b));
        assert_eq!(parts, whole);
    }
    assert_eq!(DSD_SILENCE.count_ones(), 4);
}
