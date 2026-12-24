// SPDX-License-Identifier: MIT
//! Measures every preset at DSD64: `cargo run --release -p dsp-from-dsd --example table`. With `-- taps NAME FILE` it writes the whole filter
//! of one preset, counted at the bit rate, as raw 64-bit floats. With `-- rates` it prints the noise left at lower output rates.
//!
//! Level and ringing come from the whole filter counted at the bit rate; the noise from running two test modulators through it.

#[path = "../tests/common/mod.rs"]
mod common;

use dsp_from_dsd::recipes::{self, conversion, noise_filter};
use dsp_from_dsd::{DsdToPcm, PRESETS, Preset, Settings, bits, design};
use rustfft::{FftPlanner, num_complex::Complex64};
use std::time::Instant;

const DSD: f64 = 2_822_400.0;

/// Power between two frequencies in dB of a full-scale sine, without the 1 kHz tone. Averaged windowed spectra (Welch), cos^8.
fn noise(pcm: &[f64], rate: f64, low: f64, high: f64) -> f64 {
    const SIZE: usize = 1 << 14;
    let window = design::weighted_average(8, SIZE as f64);
    let weight: f64 = window.iter().map(|w| w * w).sum();
    let fft = FftPlanner::new().plan_fft_forward(SIZE);
    let middle = &pcm[pcm.len() / 4..];
    let count = (middle.len() / (SIZE / 2) - 1).min(30);
    let mut sum = 0.0;
    for b in 0..count {
        let mut x: Vec<Complex64> = middle[b * SIZE / 2..][..SIZE].iter().zip(&window).map(|(x, w)| Complex64::new(x * w, 0.0)).collect();
        fft.process(&mut x);
        for (k, v) in x[..SIZE / 2].iter().enumerate().skip(12) {
            let f = k as f64 * rate / SIZE as f64;
            if (low..high).contains(&f) && (f - 1000.0).abs() > 12.0 * rate / SIZE as f64 {
                sum += 2.0 * v.norm_sqr() / weight / SIZE as f64 / count as f64;
            }
        }
    }
    10.0 * (sum / 0.5 + 1e-40).log10()
}

/// Both stages as one filter at the bit rate.
fn whole_filter(c: &str, n: &str) -> Vec<f64> {
    let fir = recipes::fir(conversion(c), noise_filter(n));
    if c.is_empty() {
        return fir.taps;
    }
    let front = bits::front_taps(conversion(c).unwrap());
    let mut whole = vec![0.0; 8 * (fir.taps.len() - 1) + front.len()];
    for (i, tap) in fir.taps.iter().enumerate() {
        whole[8 * i..].iter_mut().zip(&front).for_each(|(sum, t)| *sum += tap * t);
    }
    whole
}

/// Noise from 20 kHz to half the output rate, for the steepest and the gentlest of the common choices.
fn by_output_rate(dsd: &[Vec<u8>]) {
    println!("{:10} {:>24} {:>24}", "output Hz", "dsd-sacd-50k, 5th / 7th", "dsd-matched, 5th / 7th");
    for output_hz in [44_100, 88_200, 176_400] {
        let left = ["dsd-sacd-50k", "dsd-matched"].map(|name| dsd.iter().map(|d| {
            let (mut converter, mut pcm) = (DsdToPcm::new(&Settings { output_hz: Some(output_hz), ..Preset::from_name(name).unwrap().settings(2_822_400) }).unwrap(), vec![]);
            converter.process(d, &mut pcm);
            noise(&pcm, output_hz as f64, 20e3, 0.5 * output_hz as f64)
        }).collect::<Vec<_>>());
        println!("{output_hz:10} {:>24} {:>24}", format!("{:.1} / {:.1}", left[0][0], left[0][1]), format!("{:.1} / {:.1}", left[1][0], left[1][1]));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [word, name, file] = &args[..] && word == "taps" {
        let p = Preset::from_name(name).expect("no preset of that name");
        let bytes: Vec<u8> = whole_filter(p.conversion, p.noise).iter().flat_map(|t| t.to_le_bytes()).collect();
        return std::fs::write(file, bytes).expect("the file cannot be written");
    }
    let dsd = [5, 7].map(|order| common::sine_dsd(order, 1.0 / 2822.4, 0.5, 600_000));
    if args.first().is_some_and(|a| a == "rates") {
        return by_output_rate(&dsd);
    }
    println!("{:22} {:>7} {:>7} {:>12} {:>7} {:>7} {:>7} {:>8} {:>6} {:>6} {:>6}", "", "20 kHz", "-3 dB", "ringing us", "over %", "5th", "7th", "ns/sample", "DSD64", "DSD256", "DSD1024");
    for p in PRESETS {
        let Preset { name, conversion: c, noise: n, .. } = p;
        let make = |dsd_hz: u32| DsdToPcm::new(&p.settings(dsd_hz)).unwrap();
        let taps = whole_filter(c, n);
        let gain = |hz: f64| {
            let (re, im) = taps.iter().enumerate().fold((0.0, 0.0), |(r, i), (k, t)| { let (s, c) = (std::f64::consts::TAU * hz * k as f64 / DSD).sin_cos(); (r + t * c, i + t * s) });
            20.0 * f64::hypot(re, im).log10()
        };
        let (mut low, mut high) = (15_000.0, 90_000.0);
        for _ in 0..25 { let mid = 0.5 * (low + high); if gain(mid) > -3.0103 { low = mid } else { high = mid } }
        let top = taps.iter().fold(0.0, |a: f64, t| a.max(t.abs()));
        let peak = taps.iter().position(|t| t.abs() == top).unwrap() as f64;
        let loud = |t: &f64| t.abs() > top / 1000.0;
        let (first, last) = (taps.iter().position(loud).unwrap() as f64, taps.iter().rposition(loud).unwrap() as f64);
        let over = taps.iter().scan(0.0, |s, t| { *s += t; Some(*s) }).fold(0.0, f64::max) - 1.0;
        let left: Vec<f64> = dsd.iter().map(|d| {
            let (mut converter, mut pcm) = (make(2_822_400), vec![]);
            converter.process(d, &mut pcm);
            noise(&pcm, if c.is_empty() { DSD } else { DSD / 16.0 }, 20e3, 88.2e3)
        }).collect();
        let mut out = Vec::with_capacity(6_000_000);
        let ns: Vec<f64> = [1, 4, 16].iter().map(|m| {
            let mut converter = make(2_822_400 * m);
            (0..5).map(|_| { out.clear(); let t = Instant::now(); dsd[0].chunks(4096).for_each(|p| converter.process(p, &mut out)); t.elapsed().as_nanos() as f64 / (8 * dsd[0].len()) as f64 }).fold(f64::MAX, f64::min)
        }).collect();
        let share = |i: usize, m: f64| 100.0 * ns[i] * DSD * m * 1e-9;
        println!("{name:22} {:7.2} {:7.1} {:5.0} /{:5.0} {:7.2} {:7.1} {:7.1} {:8.1} {:5.2}% {:5.2}% {:5.2}%", gain(20e3), low / 1e3,
            (peak - first) / DSD * 1e6, (last - peak) / DSD * 1e6, 100.0 * over, left[0], left[1], ns[0] * if c.is_empty() { 1.0 } else { 16.0 }, share(0, 1.0), share(1, 4.0), share(2, 16.0));
    }
}
