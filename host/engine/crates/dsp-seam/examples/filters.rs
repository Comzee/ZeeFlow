// SPDX-License-Identifier: MIT
//! Another filter under a 1 kHz tone at half level, 44.1 to 705.6 kHz: the loudest thing above 3 kHz around the change, at once and over
//! 1, 5 and 20 ms.   filters [FROM TO ...]; without names it lists all there are.

use dsp_api::{Kind, Registry, Resampler};
use dsp_seam::{Next, Seam};
use std::{f64::consts::TAU, sync::Arc, time::Instant};

const RATIO: usize = 16;

fn main() {
    let mut r = Registry::new();
    let engine: dsp_api::registry::Convolver = Arc::new(dsp_convolver::resamplers);
    dsp_basic::register(&mut r);
    dsp_short::register(&mut r, &engine);
    dsp_classic_sinc::register(&mut r, &engine);
    dsp_long_sinc::register(&mut r, &engine);
    let names: Vec<String> = std::env::args().skip(1).collect();
    if names.is_empty() { println!("{}", r.names(Kind::Filter).join(" ")); return; }
    let rate = 44_100.0 * RATIO as f64;
    // Lets through what lies above 3 kHz.
    let n = 12_001;
    let mut h: Vec<f64> = (0..n).map(|i| {
        let (t, w) = (i as f64 - (n / 2) as f64, TAU * (i as f64 + 0.5) / n as f64);
        let x = TAU * 2200.0 / rate * t;
        (if t == 0.0 { 1.0 } else { x.sin() / x }) * (0.35875 - 0.48829 * w.cos() + 0.14128 * (2.0 * w).cos() - 0.01168 * (3.0 * w).cos())
    }).collect();
    let g: f64 = h.iter().sum();
    h.iter_mut().for_each(|v| *v /= -g);
    h[n / 2] += 1.0;
    let make = |name: &str| -> Option<Box<dyn Resampler>> { r.filter(name).unwrap()(44_100, 44_100 * RATIO as u32, 1)?.pop() };
    let x: Vec<f64> = (0..88_200).map(|i| 0.5 * (TAU * 1000.0 * i as f64 / 44_100.0 + 0.7).sin()).collect();
    for pair in names.chunks_exact(2) {
        print!("{:22} to {:22}", pair[0], pair[1]);
        let mut slowest = 0.0f64;
        for fade in [0, 44, 220, 882] {
            let (mut s, mut y) = (Seam::new(Next::new(make(&pair[0]), RATIO, 1, 0, RATIO * 882)), Vec::new());
            let next = Next::new(make(&pair[1]), RATIO, 1, fade, RATIO * 882);
            for p in x[..44_103].chunks(1764) { s.feed(p, &mut y); }
            let t = Instant::now();
            assert!(s.change(next).is_ok());
            slowest = slowest.max(t.elapsed().as_secs_f64() * 1e3);
            for p in x[44_103..].chunks(1764) { let t = Instant::now(); s.feed(p, &mut y); slowest = slowest.max(t.elapsed().as_secs_f64() * 1e3); }
            s.end(&mut y);
            let around = &y[44_103 * RATIO - 40_000..44_103 * RATIO + 60_000];
            let worst = (0..around.len() - n).step_by(7).map(|k| around[k..].iter().zip(&h).map(|(y, h)| y * h).sum::<f64>().abs()).fold(0.0, f64::max);
            print!(" {:6.0}", 20.0 * worst.max(1e-300).log10());
        }
        println!(" dBFS; longest call {slowest:.1} ms");
    }
}
