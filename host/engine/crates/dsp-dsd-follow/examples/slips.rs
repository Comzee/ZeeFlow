// SPDX-License-Identifier: MIT
//! Counts how often a loop loses hold on music within full scale, in runs far longer than a test may take:
//!
//!   cargo run --release -p dsp-dsd-follow --example slips -- seven-follow 256 30 1 6
//!
//! Arguments: name, DSD rate, log2 of the bits for each signal and seed, first seed, number of seeds, and, to try another one, a row of calm factors such as 1,.93,.84,.7,.55,.5
//! Signals: noise with the spectrum of music and its highest peak at 0 dBFS, another one for each seed; 60 Hz at 0 and at -2 dBFS; 997 Hz at -2 dBFS.
//! Prints for each slip the signal, the seed and the bit, then the sum. Seeds may be shared out among several processes.
use dsp_api::Modulator;
use dsp_dsd_follow::{Follow, TWIN, Tables, Twin, shape};
use std::{f64::consts::TAU, sync::Arc};

/// Samples of a signal, played over and over; its tones have whole cycles in it.
const PERIOD: usize = 1 << 22;
const BLOCK: usize = 1 << 13;

/// Adds a sine with `cycles` in the period, by turning a pointer.
fn add(x: &mut [f64], cycles: f64, size: f64, phase: f64) {
    let step = TAU * cycles / PERIOD as f64;
    for (k, part) in x.chunks_mut(BLOCK).enumerate() {
        let (mut im, mut re) = (phase + TAU * (cycles * (k * BLOCK) as f64 / PERIOD as f64).fract()).sin_cos();
        let (s, c) = step.sin_cos();
        for x in part { *x += size * im; (re, im) = (re * c - im * s, re * s + im * c); }
    }
}

/// 240 sines from 30 Hz to 20 kHz, evenly spread over the octaves and of equal size, which is a spectrum that falls by 3 dB per octave; random phases.
fn noise(hz: f64, seed: u64) -> Vec<f64> {
    let mut x = vec![0.0; PERIOD];
    let mut random = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = || { random ^= random << 13; random ^= random >> 7; random ^= random << 17; (random >> 11) as f64 / (1u64 << 53) as f64 };
    for k in 0..240 {
        let f = 30.0 * (20e3f64 / 30.0).powf((k as f64 + next()) / 240.0);
        add(&mut x, (f * PERIOD as f64 / hz).round(), 1.0, TAU * next());
    }
    let peak = x.iter().fold(0.0, |p: f64, x| p.max(x.abs()));
    x.iter_mut().for_each(|x| *x /= peak);
    x
}

fn sine(hz: f64, f: f64, db: f64) -> Vec<f64> {
    let mut x = vec![0.0; PERIOD];
    add(&mut x, (f * PERIOD as f64 / hz).round(), 10f64.powf(db / 20.0), 0.0);
    x
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (name, dsd_hz) = (a[0].as_str(), 44_100 * a[1].parse::<u32>().unwrap());
    let (log2, first, seeds): (u32, u64, u64) = (a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap());
    let mut shape = shape(name, dsd_hz).expect("no such modulator at this rate");
    if let Some(row) = a.get(5) { shape.calm = row.split(',').map(|v| v.parse().unwrap()).collect::<Vec<f64>>().leak(); }
    let (tables, hz) = (Arc::new(Tables::new(&shape, true)), dsd_hz as f64);
    let (mut slips, mut bits, mut out) = (0, 0u64, [0u8; BLOCK / 8]);
    let tones = [sine(hz, 60.0, 0.0), sine(hz, 60.0, -2.0), sine(hz, 997.0, -2.0)];
    for seed in first..first + seeds {
        let music = noise(hz, seed);
        for (what, signal) in [("noise 0 dBFS", &music), ("60 Hz 0 dBFS", &tones[0]), ("60 Hz -2 dBFS", &tones[1]), ("997 Hz -2 dBFS", &tones[2])] {
            let mut m: Box<dyn Modulator> = if name == TWIN { Box::new(Twin::new(tables.clone(), seed)) } else { Box::new(Follow::new(tables.clone(), seed)) };
            let (mut at, mut before) = (0u64, 0);
            while at < 1 << log2 {
                let from = at as usize % PERIOD;
                m.process(&signal[from..from + BLOCK], &mut out);
                at += BLOCK as u64;
                // one slip may be held more than once
                if m.overloads() > before { slips += 1; println!("{name} x {}, {what}, seed {seed}: slip near bit {at}", a[1]); }
                before = m.overloads();
            }
            bits += at;
        }
    }
    println!("{name} x {}, row {:?}: {slips} slips in {:.2e} bits", a[1], shape.calm, bits as f64);
}
