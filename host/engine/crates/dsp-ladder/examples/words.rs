// SPDX-License-Identifier: MIT
//! Any shaper of the program on raw numbers, for the design scripts:
//!
//!     cargo run --release -p dsp-ladder --example words -- NAME RATE BITS [SEED] < in.f64 > out.i32
//!
//! One channel of little-endian 64-bit floats in, words as whole steps in 32-bit integers out.
//! Without anything: time per sample at 705.6 kHz of the new ones and those they stand beside.

use dsp_api::Quantiser;
use dsp_clear::{Clear24, Clear24Even};
use dsp_dither::Mode;
use dsp_ladder::Kind;
use std::io::{Read, Write, stdin, stdout};
use std::time::Instant;

fn make(name: &str, rate: u32, bits: u32, seed: u64) -> Option<Box<dyn Quantiser>> {
    match name {
        "ladder-quiet" => dsp_ladder::quantiser(Kind::Quiet, rate, bits, seed, 0),
        "ladder-lifted" => dsp_ladder::quantiser(Kind::Lifted, rate, bits, seed, 0),
        "clear-24" => Some(Box::new(Clear24::new(rate, bits, seed, 0)?)),
        "clear-24-even" => Some(Box::new(Clear24Even::new(rate, bits, seed, 0)?)),
        _ => dsp_dither::quantiser(Mode::from_name(name)?, rate, bits, seed, 0),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return times();
    }
    let number = |i: usize, other: &str| args.get(i).map_or(other, |v| v).parse::<u64>().expect("a whole number");
    let (rate, bits) = (number(1, "705600") as u32, number(2, "16") as u32);
    let mut q = make(&args[0], rate, bits, number(3, "1")).expect("a shaper that works at this rate, 16 to 32 bits");
    let mut bytes = Vec::new();
    stdin().read_to_end(&mut bytes).unwrap();
    let x: Vec<f64> = bytes.chunks_exact(8).map(|b| f64::from_le_bytes(b.try_into().unwrap())).collect();
    let mut words = vec![0; x.len()];
    q.process(&x, &mut words);
    let out: Vec<u8> = words.iter().flat_map(|w| (w >> (32 - bits)).to_le_bytes()).collect();
    stdout().write_all(&out).unwrap();
}

fn times() {
    let input: Vec<f64> = (0..1024).map(|n| 0.5 * (n as f64 * 0.0082).sin()).collect();
    let mut words = vec![0; input.len()];
    println!("{:<16} {:>10} {:>34}", "", "ns/sample", "one core, stereo at 705.6 kHz");
    for name in ["triangular", "shelf-5", "slope-15", "clear-24-even", "ladder-quiet", "ladder-lifted"] {
        let mut q = make(name, 705_600, 16, 1).unwrap();
        (0..100).for_each(|_| q.process(&input, &mut words));
        // The best of many short runs: other programs run here too.
        let best = (0..3000).map(|_| {
            let start = Instant::now();
            q.process(&input, &mut words);
            start.elapsed().as_secs_f64() / input.len() as f64
        }).fold(f64::MAX, f64::min);
        println!("{name:<16} {:>10.2} {:>32.2} %", best * 1e9, best * 2.0 * 705_600.0 * 100.0);
    }
}
