// SPDX-License-Identifier: MIT
#![allow(dead_code)]
use dsp_api::Modulator;
use std::f64::consts::TAU;

pub const DSD64: u32 = 2_822_400;
/// Half of what a bit stream can hold: 0 dBFS.
pub const HALF: f64 = 0.5;

/// A modulator of ours, and by how many bits its output is late.
pub fn modulator(name: &str, hz: u32, seed: u64) -> (Box<dyn Modulator>, usize) {
    if let Some(tables) = dsp_dsd_follow::tables(name, hz) { return (Box::new(dsp_dsd_follow::Follow::new(tables, seed)), 0) }
    let s = dsp_dsd_compensated::by_name(name).unwrap();
    (dsp_dsd_compensated::modulator(&s.tune(hz).unwrap(), s.paths, seed), dsp_dsd_compensated::delay(s.paths))
}

/// `signal(second)`, with 1.0 for 0 dBFS, as a one-bit recording without delay.
pub fn recording(name: &str, hz: u32, bytes: usize, signal: impl Fn(f64) -> f64) -> Vec<u8> {
    let (mut m, late) = modulator(name, hz, 11);
    let x: Vec<f64> = (0..8 * bytes + late).map(|k| signal(k as f64 / hz as f64)).collect();
    let mut out = vec![0; x.len() / 8];
    m.process(&x, &mut out);
    assert_eq!(m.overloads(), 0);
    out.split_off(late / 8)
}

/// A recording louder than our modulators make them: a loop of second order, which holds up to 98 % modulation but is noisy.
pub fn loud_recording(hz: u32, bytes: usize, signal: impl Fn(f64) -> f64) -> Vec<u8> {
    let (mut a, mut b, mut last, mut noise) = (0.0f64, 0.0f64, 0.0f64, 1u64);
    (0..bytes).map(|i| (0..8).fold(0u8, |byte, k| {
        a += HALF * signal((8 * i + k) as f64 / hz as f64) - last;
        b += a - last;
        noise ^= noise << 13; noise ^= noise >> 7; noise ^= noise << 17;
        last = if b + (noise >> 11) as f64 / (1u64 << 54) as f64 - 0.25 >= 0.0 { 1.0 } else { -1.0 };
        byte << 1 | (last > 0.0) as u8
    })).collect()
}

pub fn sine(hz: f64, level: f64) -> impl Fn(f64) -> f64 { move |t| level * (TAU * hz * t).sin() }

pub fn samples(bytes: &[u8]) -> Vec<f64> {
    let mut x = vec![0.0; 8 * bytes.len()];
    dsp_from_dsd::bits::unpack(bytes, &mut x);
    x
}

pub fn db(x: f64) -> f64 { 20.0 * x.max(1e-30).log10() }

/// The loudest moment of `x` below 20 kHz (gone at 28 kHz), looked at every 24 samples; edges are left out.
pub fn loudest_heard(x: &[f64], hz: u32) -> (f64, usize) {
    let ear = dsp_from_dsd::design::windowed_sinc(20e3 / hz as f64, 28e3 / hz as f64, 120.0, dsp_from_dsd::design::Window::Kaiser);
    (0..x.len() - ear.len()).step_by(24).map(|at| (ear.iter().zip(&x[at..]).map(|(h, v)| h * v).sum::<f64>().abs(), at + ear.len() / 2)).fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a })
}
