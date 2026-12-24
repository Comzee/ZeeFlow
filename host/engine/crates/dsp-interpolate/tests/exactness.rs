// SPDX-License-Identifier: MIT
//! The running code against the plain formula, summed directly, and against tones whose true value is known.

use dsp_api::{Kind, Registry, Resampler, registry::Convolver};
use dsp_interpolate::kernel::{sinc, window};
use dsp_interpolate::{FREE_RATIOS, FreeRatio, SINH_SINCS};
use std::f64::consts::TAU;
use std::sync::Arc;

const NAMES: [&str; 6] = ["sinh-sinc-8k", "sinh-sinc-16k", "sinh-sinc-1m", "sinh-sinc-16m", "free-ratio", "free-ratio-closed"];

fn registry() -> Registry {
    let mut registry = Registry::new();
    dsp_interpolate::register(&mut registry, &(Arc::new(dsp_convolver::resamplers) as Convolver));
    registry
}

fn channel(name: &str, source: u32, output: u32) -> Box<dyn Resampler> {
    registry().filter(name).unwrap()(source, output, 1).unwrap().remove(0)
}

/// Repeatable white noise, uniform in +-0.5.
fn noise(n: usize) -> Vec<f64> {
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64 - 0.5
    };
    (0..n).map(|_| next()).collect()
}

/// Everything that comes out, from the first music sample on.
fn run(resampler: &mut dyn Resampler, input: &[f64]) -> Vec<f64> {
    let mut out = Vec::new();
    resampler.process(input, &mut out);
    resampler.flush(&mut out);
    out.split_off(resampler.delay() as usize)
}

fn db(x: f64) -> f64 {
    20.0 * x.log10()
}

#[test]
fn long_filters_equal_the_formula_summed_directly() {
    for (index, source, output, seconds, limit) in [
        (1, 44_100, 88_200, 1.5, -270.0),
        (1, 44_100, 705_600, 0.6, -215.0),
        (1, 44_100, 768_000, 0.6, -215.0),
        (0, 44_100, 705_600, 0.6, -170.0),
        (2, 44_100, 705_600, 3.0, -215.0),
    ] {
        let filter = SINH_SINCS[index];
        let input = noise((source as f64 * seconds) as usize);
        let out = run(channel(filter.name, source, output).as_mut(), &input);
        let half = filter.span(source, output) as f64 / 2.0;
        let mut worst = 0.0f64;
        for check in 0..200 {
            let i = check * (out.len() / 200);
            let (whole, rest) = (i as u64 * source as u64 / output as u64, i as u64 * source as u64 % output as u64);
            // The time from input sample n to this output, exact in its whole part.
            let (mut sum, mut weight) = (0.0, 0.0);
            for n in whole as i64 - half as i64..=whole as i64 + half as i64 {
                let t = (whole as i64 - n) as f64 + rest as f64 / output as f64;
                let tap = sinc(t) * window(t / half, filter.beta);
                weight += tap;
                sum += tap * input.get(usize::try_from(n).unwrap_or(usize::MAX)).unwrap_or(&0.0);
            }
            worst = worst.max((out[i] - sum / weight).abs());
        }
        println!("{} {source} -> {output}: {:.1} dB", filter.name, db(worst));
        assert!(db(worst) < limit, "{} {source} -> {output}: {:.1} dB", filter.name, db(worst));
    }
}

#[test]
fn source_samples_come_back() {
    let input = noise(9000);
    for name in &NAMES[..2] {
        for (ratio, limit) in [(2, 0.0), (4, 1e-11), (16, 1e-11), (64, 1e-11)] {
            let out = run(channel(name, 44_100, 44_100 * ratio).as_mut(), &input);
            let worst = input.iter().zip(out.iter().step_by(ratio as usize)).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max);
            assert!(worst <= limit, "{name} x{ratio}: {worst:e}");
        }
    }
}

#[test]
fn tones_come_out_as_the_same_tones() {
    for name in ["sinh-sinc-8k", "sinh-sinc-16k", "free-ratio", "free-ratio-closed"] {
        for (source, output) in [(44_100, 48_000), (48_000, 44_100), (44_100, 705_600), (44_100, 768_000), (96_000, 44_100), (705_600, 44_100), (44_100, 44_100), (2_822_400, 88_200), (44_100, 45_158_400)] {
            if name.starts_with("sinh") && output <= source {
                continue;
            }
            let tones: Vec<(f64, f64)> = (0..12).map(|k| (20e3 * (k as f64 + 0.37) / 11.4, 1.7 * k as f64)).collect();
            let wave = |t: f64| tones.iter().map(|&(f, p)| ((f * t).fract() * TAU + p).sin()).sum::<f64>() / 12.0;
            // SOURCE: own | interpolate-notes.md "Clock faults". At unity the two closed edges need 393
            // more samples beyond the last of the 2,000 readings. A 0.1 s record leaves just 206.
            let seconds = if name.starts_with("sinh") { 0.6 } else if source == output { 0.125 } else { 0.1 };
            let input: Vec<f64> = (0..(source as f64 * seconds) as usize).map(|i| wave(i as f64 / source as f64)).collect();
            let out = run(channel(name, source, output).as_mut(), &input);
            let middle = (output as f64 * seconds / 2.0) as usize;
            let worst = (middle..middle + 2000).map(|i| (out[i] - wave(i as f64 / output as f64)).abs()).fold(0.0, f64::max);
            println!("{name} {source} -> {output}: {:.1} dB", db(worst));
            assert!(db(worst) < -165.0, "{name} {source} -> {output}: {:.1} dB", db(worst));
        }
    }
}

/// A tone above the new Nyquist frequency comes out as nothing.
#[test]
fn the_closed_one_folds_nothing() {
    for (source, output) in [(48_000, 44_100), (96_000, 48_000), (192_000, 44_100), (2_822_400, 44_100)] {
        for tone in [1.001, 1.02, 1.08] {
            let hz = tone * output as f64 / 2.0;
            let input: Vec<f64> = (0..source / 10).map(|i| (TAU * (hz * i as f64 / source as f64).fract()).sin()).collect();
            let level = |sharp| {
                let out = run(&mut FreeRatio::new(sharp, source, output).unwrap(), &input);
                let middle = output as usize / 20;
                db(out[middle - 500..middle + 500].iter().fold(0.0, |m: f64, y| m.max(y.abs())))
            };
            println!("{source} -> {output}, tone at {tone} of Nyquist: {:.0} and {:.0} dB", level(FREE_RATIOS[0]), level(FREE_RATIOS[1]));
            assert!(level(FREE_RATIOS[1]) < -170.0);
        }
    }
}

#[test]
fn blocks_reset_and_bad_input() {
    let mut input = noise(30_000);
    for name in NAMES {
        for (source, output) in [(44_100, 768_000), (96_000, 44_100)] {
            if name == "sinh-sinc-16m" || name.starts_with("sinh") && output < source {
                continue;
            }
            let mut whole = channel(name, source, output);
            let expected = run(whole.as_mut(), &input);
            for block in [1, 77, 4096] {
                whole.reset();
                let (mut out, mut room) = (Vec::new(), 0);
                for piece in input.chunks(block) {
                    room += whole.max_output(piece.len());
                    whole.process(piece, &mut out);
                }
                assert!(out.len() <= room, "{name}");
                whole.flush(&mut out);
                assert!(out[whole.delay() as usize..] == expected, "{name} {source} -> {output}, blocks of {block}");
            }
            // Garbage counts as one silent sample.
            let keep = std::mem::replace(&mut input[5000], 0.0);
            let silent = run(channel(name, source, output).as_mut(), &input);
            for bad in [f64::NAN, f64::INFINITY, -1e300, 1e-310] {
                input[5000] = bad;
                assert!(run(channel(name, source, output).as_mut(), &input) == silent, "{name}, {bad}");
            }
            input[5000] = keep;
        }
    }
}

#[test]
fn every_rate_pair_is_served() {
    let registry = registry();
    let pcm = [44_100, 48_000, 88_200, 192_000, 768_000];
    let far = [2_822_400, 45_158_400, 98_304_000];
    for name in NAMES {
        for source in pcm {
            for output in pcm.into_iter().chain(far) {
                // The longest is slow to design; two of its rates are enough.
                if name == "sinh-sinc-16m" && output != 98_304_000 {
                    continue;
                }
                let made = registry.filter(name).unwrap()(source, output, 2);
                let says = registry.about(Kind::Filter, name).unwrap().offers.clone().unwrap();
                assert_eq!(made.is_some(), says(source, output));
                assert_eq!(made.is_some_and(|channels| channels.len() == 2), name.starts_with("free") || output > source, "{name} {source} -> {output}");
            }
        }
    }
    for sharp in FREE_RATIOS {
        assert!(FreeRatio::new(sharp, 0, 1).is_none() && FreeRatio::new(sharp, 1, 0).is_none() && FreeRatio::new(sharp, 7, 98_304_000).is_none());
        for (source, output) in [(1, 1), (44_101, 1_535_999), (98_304_000, 8_000), (8_000, 98_304_000)] {
            let mut out = Vec::new();
            FreeRatio::new(sharp, source, output).unwrap().process(&[1.0; 100], &mut out);
            assert!(out.iter().all(|y| y.is_finite()));
        }
    }
}
/// Music that is cut out of the middle of a recording gives what it gives with silence around it: no stage misses the ringing
/// of the one before.
#[test]
fn loud_from_the_first_sample_to_the_last() {
    let input = noise(20_000);
    let around = [vec![0.0; 44_100], input.clone(), vec![0.0; 44_100]].concat();
    for name in ["sinh-sinc-8k", "sinh-sinc-16k", "sinh-sinc-1m", "free-ratio"] {
        for output in [88_200, 705_600, 768_000, 2_822_400, 3_072_000] {
            let mut alone = run(channel(name, 44_100, output).as_mut(), &input);
            let long = run(channel(name, 44_100, output).as_mut(), &around);
            let outputs = (input.len() as u64 * output as u64).div_ceil(44_100) as usize;
            assert!(alone.len() == outputs || name == "free-ratio", "{name}: {} outputs, not {outputs}", alone.len());
            alone.truncate(outputs);
            let worst = alone.iter().zip(&long[output as usize..]).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max);
            println!("{name} 44100 -> {output}: {:.1} dB", db(worst));
            assert!(db(worst) < -270.0, "{name} 44100 -> {output}: {:.1} dB", db(worst));
        }
    }
}
