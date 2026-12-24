// SPDX-License-Identifier: MIT
//! The running code: against a direct high-precision sum, in pieces, after a reset, with bad input, without allocation.
mod common;

use common::{Random, sine_dsd};
use dsp_api::Resampler;
use dsp_from_dsd::bits::byte_stage_taps;
use dsp_from_dsd::recipes::{self, CONVERSIONS, NOISE_FILTERS, Recipe, conversion, noise_filter};
use dsp_from_dsd::{DsdToPcm, Settings};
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

fn settings(c: &str, n: &str, dsd_hz: u32, output_hz: Option<u32>, gain_6db: bool) -> Settings {
    Settings { dsd_hz, output_hz, conversion: conversion(c), noise: noise_filter(n), gain_6db }
}

fn whole(c: &mut DsdToPcm, dsd: &[u8]) -> Vec<f64> {
    let mut out = Vec::new();
    c.process(dsd, &mut out);
    c.flush(&mut out);
    out
}

/// +1 or -1, 0 outside the stream.
fn bit(dsd: &[u8], n: i64) -> f64 {
    if n < 0 || n as usize >= 8 * dsd.len() { 0.0 } else if dsd[n as usize / 8] >> (7 - n % 8) & 1 == 1 { 1.0 } else { -1.0 }
}

/// Sum of products carried in two doubles, about 32 digits.
fn exact(products: impl Iterator<Item = (f64, f64)>) -> f64 {
    let (mut high, mut low) = (0.0f64, 0.0);
    for (a, b) in products {
        let p = a * b;
        let s = high + p;
        let t = s - high;
        low += (high - (s - t)) + (p - t) + a.mul_add(b, -p);
        high = s;
    }
    high + low
}

/// Largest difference between the converter and the definition of the whole filter: output m is the sum around bit 16 m.
fn error_against_direct(c: Option<Recipe>, n: Option<Recipe>, dsd: &[u8], outputs: impl Iterator<Item = usize>) -> f64 {
    let pcm = whole(&mut DsdToPcm::new(&Settings { dsd_hz: 2_822_400, output_hz: None, conversion: c, noise: n, gain_6db: false }).unwrap(), dsd);
    let fir = recipes::fir(c, n);
    let (first, step) = if c.is_some() { (byte_stage_taps(), 8) } else { (vec![1.0], 1) };
    assert_eq!(pcm.len(), 8 * dsd.len() / (step * fir.down as usize));
    let middle = if c.is_some() { 119 } else { 0 };
    // The samples between the two filters, each at bit 8 k, rounded to one double.
    let sample = |k: i64| exact(first.iter().enumerate().map(|(j, h)| (*h, bit(dsd, step as i64 * k + middle - j as i64))));
    let count = 8 * dsd.len() as i64 / step as i64;
    let between: Vec<f64> = (0..count).map(sample).collect();
    let centre = fir.centre.round() as i64;
    outputs.map(|m| {
        let at = |j: usize| m as i64 * fir.down as i64 + centre - j as i64;
        let sum = exact(fir.taps.iter().enumerate().filter(|(j, _)| (0..count).contains(&at(*j))).map(|(j, h)| (*h, between[at(j) as usize])));
        (sum - pcm[m]).abs()
    }).fold(0.0, f64::max)
}

#[test]
fn equals_the_direct_sum_for_every_filter() {
    let dsd = Random(1).bytes(3000);
    for c in CONVERSIONS.iter().filter(|c| c.name != "sinc-1m") {
        let e = error_against_direct(Some(*c), noise_filter("matched"), &dsd, (0..1500).step_by(37));
        assert!(e < 3e-15, "{}: {e:e}", c.name);
    }
    for n in &NOISE_FILTERS {
        let e = error_against_direct(conversion("gentle-lin"), Some(*n), &dsd, (0..1500).step_by(37));
        assert!(e < 3e-15, "{}: {e:e}", n.name);
        let e = error_against_direct(None, Some(*n), &dsd, (0..24_000).step_by(997));
        assert!(e < 3e-15, "{} at the bit rate: {e:e}", n.name);
    }
    assert!(error_against_direct(conversion("soft-lin"), None, &dsd, (0..1500).step_by(37)) < 3e-15);
}

#[test]
fn equals_the_direct_sum_for_a_million_taps() {
    let dsd = Random(2).bytes(40_000);
    let e = error_against_direct(conversion("sinc-1m"), noise_filter("wall"), &dsd, (0..20_000).step_by(2503));
    assert!(e < 3e-15, "{e:e}");
}

#[test]
fn pieces_samples_reset_and_clones_change_no_bit() {
    let dsd = Random(3).bytes(30_001);
    let samples: Vec<f64> = (0..8 * dsd.len() as i64).map(|n| bit(&dsd, n)).collect();
    for (c, n, rate) in [("gentle-lin", "matched", None), ("deep", "wall", Some(192_000)), ("none", "matched-deep", None), ("none", "hann-average", Some(44_100))] {
        let mut converter = DsdToPcm::new(&settings(c, n, 2_822_400, rate, true)).unwrap();
        let mut twin = converter.clone();
        let expected = whole(&mut converter, &dsd);
        assert_eq!(expected.len(), (8 * dsd.len() * rate.unwrap_or(if c == "none" { 2_822_400 } else { 176_400 }) as usize).div_ceil(2_822_400));
        twin.process(&dsd[..12_345], &mut Vec::new());
        twin.reset();
        let mut sizes = Random(4);
        for as_samples in [false, true] {
            let total = if as_samples { samples.len() } else { dsd.len() };
            let (mut out, mut at) = (Vec::new(), 0);
            while at < total {
                let count = [0, 1, 2, 7, 511, 512, 513, 4096, 20_000][(sizes.next() % 9) as usize].min(total - at);
                let before = out.len();
                let limit = twin.max_output(if as_samples { count } else { 8 * count });
                if as_samples { Resampler::process(&mut twin, &samples[at..at + count], &mut out) } else { twin.process(&dsd[at..at + count], &mut out) }
                assert!(out.len() - before <= limit, "{c}: max_output is too small");
                at += count;
            }
            twin.flush(&mut out);
            assert!(out == expected, "{c}/{n}: the pieces changed the output");
        }
    }
}

#[test]
fn a_stream_of_any_length_level_and_with_gaps() {
    let mut c = DsdToPcm::new(&Settings::recommended(2_822_400)).unwrap();
    // 0, 1 and a few bits; nothing in gives nothing out.
    for bits in [0, 1, 7, 9, 100, 1601] {
        let mut out = Vec::new();
        Resampler::process(&mut c, &vec![1.0; bits], &mut out);
        c.flush(&mut out);
        assert_eq!(out.len(), bits.div_ceil(8).div_ceil(2), "{bits} bits");
    }
    // Turned down by a third: the same, a third down.
    let dsd = Random(8).bytes(5000);
    let mut quiet: Vec<f64> = (0..40_000).map(|n| 0.7 * bit(&dsd, n)).collect();
    let mut out = Vec::new();
    Resampler::process(&mut c, &quiet, &mut out);
    c.flush(&mut out);
    assert!(whole(&mut c, &dsd).iter().zip(&out).all(|(a, b)| (0.7 * a - b).abs() < 1e-15));
    // Numbers that are none count as nothing, and are forgotten.
    quiet[20_001] = f64::NAN;
    quiet[20_002] = f64::INFINITY;
    let mut bad = Vec::new();
    Resampler::process(&mut c, &quiet, &mut bad);
    c.flush(&mut bad);
    assert!(bad.iter().all(|x| x.is_finite()));
    assert!((bad[2000] - out[2000]).abs() < 1e-15 && (bad[1250] - out[1250]).abs() < 0.2);
}

#[test]
fn streaming_does_not_allocate() {
    let dsd = Random(5).bytes(40_000);
    for (c, n, rate) in [("gentle-lin", "matched", None), ("sinc-64k", "fast-min", Some(1_536_000)), ("none", "wall", Some(705_600))] {
        let mut converter = DsdToPcm::new(&settings(c, n, 5_644_800, rate, false)).unwrap();
        let mut out = Vec::with_capacity(converter.max_output(8 * dsd.len()) + 200 * converter.max_output(1600) + converter.max_flush());
        let before = CALLS.with(Cell::get);
        for piece in dsd.chunks(200) {
            converter.process(piece, &mut out);
        }
        converter.flush(&mut out);
        converter.reset();
        assert_eq!(CALLS.with(Cell::get), before, "{c}/{n}");
    }
}

#[test]
fn extreme_streams_stay_exact() {
    for (gain, level) in [(false, 1.0), (true, 2.0)] {
        let mut c = DsdToPcm::new(&settings("clean-lin", "sacd-50k", 2_822_400, None, gain)).unwrap();
        let mut out = Vec::new();
        c.process(&[0xFF; 40_000], &mut out);
        assert!((out.last().unwrap() - level).abs() < 1e-14, "all ones");
        c.process(&[0x00; 40_000], &mut out);
        assert!((out.last().unwrap() + level).abs() < 1e-14, "all zeros");
        for idle in [0x69, 0x55, 0x96] {
            c.process(&[idle; 40_000], &mut out);
            assert!(out.last().unwrap().abs() < 1e-10, "silence pattern {idle:x} gives {}", out.last().unwrap());
        }
    }
}

/// Sine and cosine part of a tone of `f` cycles per sample in whole periods of `x`, and what is left, rms.
fn fit(x: &[f64], f: f64) -> (f64, f64, f64) {
    let w = |n: usize| (TAU * (f * n as f64).fract()).sin_cos();
    let scale = 2.0 / x.len() as f64;
    let (a, b) = x.iter().enumerate().fold((0.0, 0.0), |(a, b), (n, v)| (a + scale * v * w(n).0, b + scale * v * w(n).1));
    let left: f64 = x.iter().enumerate().map(|(n, v)| (v - a * w(n).0 - b * w(n).1).powi(2)).sum();
    (a, b, (left / x.len() as f64).sqrt())
}

#[test]
fn music_keeps_its_level_and_its_place_in_time() {
    // 0 dB SACD, 1 kHz. "wall" removes everything above 25.5 kHz, so what is left is the modulator's own noise.
    let dsd = sine_dsd(7, 1.0 / 2822.4, 0.5, 60_000);
    for (c, n, gain, level) in [("clean-lin", "wall", false, 0.5), ("clean-lin", "wall", true, 1.0), ("clean-min", "fast-min", false, 0.5), ("recursive", "sacd-average", false, 0.5)] {
        let out = whole(&mut DsdToPcm::new(&settings(c, n, 2_822_400, None, gain)).unwrap(), &dsd);
        let (sine, cosine, left) = fit(&out[8820..8820 + 1764 * 9], 1.0 / 176.4);
        assert!((sine / level - 1.0).abs() < 0.01, "{c}: {sine}");
        // The delay is off: less than half a sample is left, which is 0.018 of a turn / 2 pi here.
        assert!((cosine / level).abs() < 0.018, "{c}: {cosine}");
        if n == "wall" { assert!(20.0 * (left / level).log10() < -104.0, "{c}: {left:e}") }
    }
}

#[test]
fn impossible_rates_are_refused() {
    for (dsd, out) in [(0, None), (44_100, None), (2_822_400, Some(0)), (2_822_400, Some(44_101))] {
        assert!(DsdToPcm::new(&settings("deep", "wall", dsd, out, false)).is_none());
    }
}

#[test]
fn every_dsd_rate_to_every_output_rate() {
    for base in [44_100, 48_000] {
        for multiple in [1, 2, 4, 8, 16] {
            let dsd_hz = base * 64 * multiple;
            for output_hz in [44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000, 705_600, 768_000, 1_411_200, 1_536_000, dsd_hz / 16] {
                let mut c = DsdToPcm::new(&settings("gentle-lin", "matched", dsd_hz, Some(output_hz), false)).unwrap();
                let bytes = (dsd_hz / 8 / 50) as usize; // 20 ms of full-scale DC
                let out = whole(&mut c, &vec![0xFF; bytes]);
                assert_eq!(out.len() as u64, (8 * bytes as u64 * output_hz as u64).div_ceil(dsd_hz as u64));
                assert!((out[out.len() / 2] - 1.0).abs() < 1e-8, "{dsd_hz} to {output_hz}: {}", out[out.len() / 2]);
            }
        }
    }
}
