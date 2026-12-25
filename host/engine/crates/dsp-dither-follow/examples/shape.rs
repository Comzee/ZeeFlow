// SPDX-License-Identifier: MIT
//! Reduces raw interleaved 64-bit floats (little-endian, full scale +-1) to words with any shaper of this crate or of dsp-dither, and writes what
//! was added: words minus input, in steps, as 32-bit floats. The design scripts measure the running code through it.

use dsp_api::Quantiser;
use dsp_dither_follow::{Mode, RATES, Shaper, quantiser};
use std::io::Write;
use std::time::Instant;

const HELP: &str = "\
cargo run --release --example shape -- IN.f64 OUT [options]
  --mode NAME       hearing-16, music-16, or any name of docs/dsp/dither.md; several with commas, their noises one behind the other  (default music-16)
  --rate HZ --bits N --channels N --seed N                                                                 (default 44100, 16, 1, 1)
  --seeds N         this many runs, each with a dither of its own, one behind the other                                  (default 1)
  --words           writes the words instead, left-justified 32-bit integers
  --taps            writes h1 to h16 of music-16 at the end of each hop instead, 64-bit floats
cargo run --release --example shape -- --speed     nanoseconds for each sample and channel";

fn make(name: &str, rate: u32, bits: u32, seed: u64, channel: u32) -> Option<Box<dyn Quantiser>> {
    match Mode::ALL.into_iter().find(|m| m.name() == name) {
        Some(m) => quantiser(m, rate, bits, seed, channel),
        None => dsp_dither::quantiser(dsp_dither::Mode::from_name(name)?, rate, bits, seed, channel),
    }
}

fn main() {
    let (mut files, mut mode, mut words, mut taps, mut speed) = (Vec::new(), "music-16".to_string(), false, false, false);
    let (mut rate, mut bits, mut channels, mut seed, mut seeds) = (44_100u32, 16u32, 1usize, 1u64, 1u64);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().expect(HELP);
        match arg.as_str() {
            "--mode" => mode = value(),
            "--rate" => rate = value().parse().expect(HELP),
            "--bits" => bits = value().parse().expect(HELP),
            "--channels" => channels = value().parse().expect(HELP),
            "--seed" => seed = value().parse().expect(HELP),
            "--seeds" => seeds = value().parse().expect(HELP),
            "--words" => words = true,
            "--taps" => taps = true,
            "--speed" => speed = true,
            _ if arg.starts_with("--") => panic!("{HELP}"),
            _ => files.push(arg),
        }
    }
    if speed {
        return time();
    }
    let [input, output] = files.as_slice() else { panic!("{HELP}") };
    let x: Vec<f64> = std::fs::read(input).expect("the input").as_chunks::<8>().0.iter().map(|b| f64::from_le_bytes(*b)).collect();
    let mut out = std::io::BufWriter::new(std::fs::File::create(output).expect("the output"));
    if taps {
        let mut s = Shaper::new(Mode::Music, rate, bits, seed, 0).expect("bits and rate");
        let mut w = vec![0; s.hop()];
        for block in x.chunks_exact(s.hop()) {
            s.process(block, &mut w);
            s.filter().iter().for_each(|h| out.write_all(&h.to_le_bytes()).expect("the disk"));
        }
        return;
    }
    let steps = 2f64.powi(bits as i32 - 1);
    for name in mode.split(',') {
        for run in 0..seeds {
            let mut sides: Vec<Vec<i32>> = Vec::new();
            for c in 0..channels {
                let own: Vec<f64> = x.iter().skip(c).step_by(channels).copied().collect();
                let mut w = vec![0; own.len()];
                make(name, rate, bits, seed + run, c as u32).unwrap_or_else(|| panic!("{name} is not made for {rate} Hz and {bits} bits")).process(&own, &mut w);
                sides.push(w);
            }
            for (i, frame) in x.chunks_exact(channels).enumerate() {
                for (x, side) in frame.iter().zip(&sides) {
                    let bytes = if words { side[i].to_le_bytes() } else { ((side[i] as f64 / 2f64.powi(32 - bits as i32) - x * steps) as f32).to_le_bytes() };
                    out.write_all(&bytes).expect("the disk");
                }
            }
        }
    }
}

/// Best of several short runs with noise and a tone, in the blocks the host uses.
fn time() {
    println!("ns per sample and channel; share of one core in stereo");
    for name in ["hearing-16", "music-16", "shelf-9"] {
        for rate in RATES {
            let mut q = make(name, rate, 16, 1, 0).expect("offered");
            let mut s = 1u64;
            let x: Vec<f64> = (0..rate as usize / 4)
                .map(|i| {
                    s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    0.2 * (i as f64 * 0.06).sin() + (s >> 32) as f64 / 4_294_967_296.0 * 0.1
                })
                .collect();
            let mut w = vec![0; x.len()];
            let best = (0..12)
                .map(|_| {
                    let start = Instant::now();
                    for (x, w) in x.chunks(1024).zip(w.chunks_mut(1024)) {
                        q.process(x, w);
                    }
                    std::hint::black_box(&w);
                    start.elapsed().as_secs_f64() / x.len() as f64
                })
                .fold(f64::INFINITY, f64::min);
            println!("  {name:11} {rate:6} Hz  {:6.1} ns   {:5.2} %", best * 1e9, best * rate as f64 * 200.0);
        }
    }
}
