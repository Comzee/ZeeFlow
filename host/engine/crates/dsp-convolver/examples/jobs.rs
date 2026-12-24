// SPDX-License-Identifier: MIT
//! Times whole player jobs, one channel on one thread, fed 4096 samples at a time.
//!   cargo run --release --example jobs
#[path = "../tests/common/standin.rs"]
mod standin;

use dsp_api::Resampler;
use dsp_convolver::cost::Method;
use dsp_convolver::plan::Options;
use dsp_convolver::route::{BRIDGED, Stages, TWO_STAGE, convert};
use standin::WindowedSinc;
use std::time::Instant;

fn speed(filter: &WindowedSinc, from: u32, to: u32, stages: Stages, max_block: Option<usize>) -> (f64, f64, String) {
    let begin = Instant::now();
    let plan = convert(filter, from, to, stages, &Options { max_block, ..Options::default() }).unwrap();
    let prepare = begin.elapsed().as_secs_f64();
    let mut channel = plan.channel();
    let x: Vec<f64> = (0..4096).map(|i| (i as f64 * 0.37).sin() * 0.5).collect();
    let mut out = Vec::with_capacity(channel.max_output(x.len()));
    // past the start, then whole transform blocks for at least half a second
    let hop = plan.methods().iter().map(|m| if let Method::Blocks(s) = m { s.hop } else { 1 }).max().unwrap();
    let blocks = hop.div_ceil(x.len()).max(1);
    // the best of the rounds: other work on the machine only ever adds time
    let (mut best, mut spent) = (f64::MAX, 0.0);
    while spent < 0.6 || best == f64::MAX {
        let t = Instant::now();
        for _ in 0..blocks {
            out.clear();
            channel.process(&x, &mut out);
        }
        let seconds = t.elapsed().as_secs_f64();
        best = best.min(seconds);
        spent += seconds;
    }
    let (samples, seconds) = (blocks * x.len(), best);
    let how: Vec<String> = plan
        .methods()
        .iter()
        .map(|m| match m {
            Method::Rows => "rows".into(),
            Method::Tiles => "tiles".into(),
            Method::Blocks(s) => format!("transform {}x{}", s.parts, s.hop),
        })
        .collect();
    (samples as f64 / from as f64 / seconds, prepare, how.join(" + "))
}

fn main() {
    println!("periods   from      to          one stage: x real time, prepared in | two stages | bridged");
    let jobs: [(f64, u32, &[u32]); 5] = [
        (128.0, 44_100, &[48_000, 96_000, 705_600, 768_000, 11_289_600, 12_288_000, 45_158_400]),
        (1024.0, 44_100, &[705_600, 768_000, 11_289_600, 45_158_400]),
        (65_536.0, 44_100, &[705_600, 11_289_600]),
        (128.0, 192_000, &[44_100, 768_000, 12_288_000]),
        (256.0, 2_822_400, &[44_100, 176_400, 192_000]),
    ];
    for (periods, from, outputs) in jobs {
        let filter = WindowedSinc { periods, cut: 0.92, beta: 16.0 };
        for &to in outputs {
            let (one, prepare, how) = speed(&filter, from, to, Stages::One, None);
            print!("{periods:>7} {from:>8} {to:>9}   {one:>7.0}x  {prepare:.2} s  {how:<24}");
            if dsp_convolver::route::light_factor(from, to, TWO_STAGE) > 1 {
                let (two, prepare, how) = speed(&filter, from, to, TWO_STAGE, None);
                print!(" | {two:>6.0}x  {prepare:.2} s  {how}");
            }
            if to > from {
                let (bridged, prepare, how) = speed(&filter, from, to, BRIDGED, None);
                print!(" | {bridged:>6.0}x  {prepare:.2} s  {how}");
            }
            println!();
        }
    }

    println!("\na million taps, 44100 to 705600, with a limit on the block:");
    let filter = WindowedSinc { periods: 65_536.0, cut: 0.999, beta: 16.0 };
    for limit in [16_384, 4096, 1024, 256] {
        let (speed, _, how) = speed(&filter, 44_100, 705_600, Stages::One, Some(limit));
        println!("  {limit:>6} samples ({:>5.1} ms)  {speed:>5.1}x  {how}", limit as f64 / 44.1);
    }
}
