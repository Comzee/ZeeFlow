// SPDX-License-Identifier: MIT
//! Time per sample of every mode:  cargo run --release --example speed

use dsp_dither::{quantiser, Mode};
use std::time::Instant;

fn main() {
    let input: Vec<f64> = (0..768).map(|n| 0.5 * (n as f64 * 0.0082).sin()).collect();
    let mut words = vec![0i32; input.len()];
    println!("{:<16} {:>10} {:>26}", "mode", "ns/sample", "x real time, stereo 768k");
    for mode in Mode::ALL {
        let mut q = quantiser(mode, 768_000, 20, 1, 0).unwrap();
        let mut best = f64::MAX;
        for _ in 0..20 {
            let start = Instant::now();
            for _ in 0..1000 {
                q.process(&input, &mut words);
            }
            best = best.min(start.elapsed().as_secs_f64() / (1000 * input.len()) as f64);
        }
        println!("{:<16} {:>10.2} {:>26.0}", mode.name(), best * 1e9, 1.0 / (best * 2.0 * 768_000.0));
    }
}
