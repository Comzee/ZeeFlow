// SPDX-License-Identifier: MIT
//! The bench behind design/fit.py: reads one request per line, answers with one line of numbers.
//!
//! A request is `<command> <Hz> <shape> <arguments>`, the shape written as `<dither> <pairs> <zero angles> <steps> {<level> <real pole> <re im> x3}`.
//!
//! * `noise dc a1 f1 a2 f2 log2n log2fft seed freqs..`: noise from 20 Hz to 20 kHz without the tones, overloads, then the density at each frequency
//! * `error ..`: the same with the error at the tones left in
//! * `ramp f from per_sample seed`: a tone (f = 0: a steady level) that grows until the loop overloads, or 1
//!
//! Amplitudes in requests are modulations: 0.5 is 0 dBFS. Answers are in dB against a sine of that size, densities the same per Hz.
use dsp_api::Modulator;
use dsp_dsd_follow::{FULL_SCALE, Follow, INPUT_LIMIT, Shape, Tables, chain::Poles};
use dsp_dsd_meter::Transform;
use std::{f64::consts::TAU, io::{BufRead, Write}, sync::Arc};

fn main() {
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace();
        let Some(command) = words.next() else { continue };
        let mut numbers = words.map(|w| w.parse::<f64>().unwrap());
        let mut next = || numbers.next().unwrap();
        let (hz, dither) = (next(), next());
        let zeros: Vec<f64> = (0..next() as usize).map(|_| next()).collect();
        let steps: Vec<(f64, Poles)> = (0..next() as usize).map(|_| (next(), Poles { real: next(), pairs: [(next(), next()), (next(), next()), (next(), next())] })).collect();
        let tables = Arc::new(Tables::new(&Shape { zeros: zeros.leak(), dither, steps: steps.leak() }, true));
        let a: Vec<f64> = numbers.collect();
        let answer = if command == "ramp" { ramp(tables, hz, &a) } else { noise(tables, hz, &a, command == "noise") };
        println!("{}", answer.iter().map(|x| format!("{x:.4}")).collect::<Vec<_>>().join(" "));
        std::io::stdout().flush().unwrap();
    }
}

fn noise(tables: Arc<Tables>, hz: f64, a: &[f64], remove_tones: bool) -> Vec<f64> {
    let (n, size) = (1usize << a[5] as usize, 1usize << a[6] as usize);
    let u: Vec<f64> = (0..n).map(|k| a[0] + a[1] * (TAU * (a[2] / hz * k as f64).fract()).sin() + a[3] * (TAU * (a[4] / hz * k as f64).fract()).sin()).collect();
    let x: Vec<f64> = u.iter().map(|u| u / FULL_SCALE).collect();
    let mut bytes = vec![0; n / 8];
    let mut m = Follow::new(tables, a[7] as u64);
    m.process(&x, &mut bytes);
    let e: Vec<f64> = u.iter().enumerate().map(|(i, u)| (if bytes[i / 8] >> (7 - i % 8) & 1 == 1 { 1.0 } else { -1.0 }) - u).collect();
    let tones: Vec<f64> = [(a[1], a[2]), (a[3], a[4])].iter().filter(|(level, _)| remove_tones && *level != 0.0).map(|(_, f)| *f).collect();
    // half-overlapping stretches; the first one, which holds the start of the loop, counts only if there is no other
    let parts: Vec<_> = ((size / 2).min(n - size)..=n - size).step_by(size / 2).map(|at| Transform::new(&e[at..at + size], hz).powers()).collect();
    let mean = |level: &dyn Fn(&dsp_dsd_meter::Spectrum) -> f64| 10.0 * (parts.iter().map(|p| 10f64.powf(level(p) / 10.0)).sum::<f64>() / parts.len() as f64).log10();
    let mut out = vec![mean(&|p| p.audio(&tones)), m.overloads() as f64];
    out.extend(a[8..].iter().map(|f| mean(&|p| p.density(*f))));
    out
}

fn ramp(tables: Arc<Tables>, hz: f64, a: &[f64]) -> Vec<f64> {
    let mut m = Follow::new(tables, a[3] as u64);
    let (mut input, mut output, mut k) = ([0.0; 4096], [0u8; 512], 0usize);
    loop {
        for x in &mut input {
            let level = a[1] + a[2] * k as f64;
            *x = level.min(INPUT_LIMIT) / FULL_SCALE * if a[0] == 0.0 { 1.0 } else { (TAU * (a[0] / hz * k as f64).fract()).sin() };
            k += 1;
        }
        m.process(&input, &mut output);
        let level = a[1] + a[2] * k as f64;
        if m.overloads() > 0 || level > INPUT_LIMIT { return vec![if m.overloads() > 0 { level } else { 1.0 }]; }
    }
}
