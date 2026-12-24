// SPDX-License-Identifier: MIT
//! Times every way of running a set of filters and compares with what the chooser expects.
//!   cargo run --release -p dsp-convolver --example bench            a table
//!   cargo run --release -p dsp-convolver --example bench -- fit     raw numbers for design/cost_model.py
use dsp_api::{Fir, Phase, Resampler};
use dsp_convolver::cost::{self, Method};
use dsp_convolver::plan::{Options, Plan, Ratio, Run};
use std::time::Instant;

fn filter(up: u32, down: u32, len: usize) -> Fir {
    let taps = (0..len).map(|i| ((i * 7919 % 1009) as f64 / 1009.0 - 0.5) / len as f64 * up as f64).collect();
    Fir { name: "bench", up, down, taps, centre: 0.0, phase: Phase::Linear }
}

/// Best of several runs, nanoseconds per output sample.
fn time(fir: &Fir, options: &Options, budget: f64) -> (Method, f64) {
    let plan = Plan::new(&[fir], options).unwrap();
    let mut channel = plan.channel();
    let hop = match plan.methods()[0] {
        Method::Blocks(shape) => shape.hop,
        _ => 1,
    };
    // whole blocks, worth about 2 ms
    let expected = cost::estimate(plan.methods()[0], fir.taps.len(), plan.ratio());
    let outputs = (2e6 / expected).clamp(100.0, 400_000.0) as usize;
    let input = (outputs * fir.down as usize / fir.up as usize).max(1).next_multiple_of(hop);
    let x: Vec<f64> = (0..input).map(|i| (i as f64 * 0.1).sin()).collect();
    let mut out = Vec::with_capacity(channel.max_output(input));
    let (begin, mut best, mut runs) = (Instant::now(), f64::MAX, 0);
    while runs < 4 || begin.elapsed().as_secs_f64() < budget {
        out.clear();
        let t = Instant::now();
        channel.process(&x, &mut out);
        if runs > 0 {
            best = best.min(t.elapsed().as_secs_f64() * 1e9 / out.len() as f64);
        }
        runs += 1;
    }
    (plan.methods()[0], best)
}

/// Bare real transforms, nanoseconds each.
fn time_transforms() {
    let mut planner = realfft::RealFftPlanner::<f64>::new();
    for size in (7..23).flat_map(|i| [1usize << i, 3 << (i - 1)]) {
        let fft = planner.plan_fft_inverse(size);
        let (mut bins, mut out, mut scratch) = (fft.make_input_vec(), fft.make_output_vec(), fft.make_scratch_vec());
        let (begin, mut best, mut runs) = (Instant::now(), f64::MAX, 0);
        while runs < 3 || begin.elapsed().as_secs_f64() < 0.05 {
            bins.fill(realfft::num_complex::Complex64::new(1.0, 0.0));
            let t = Instant::now();
            fft.process_with_scratch(&mut bins, &mut out, &mut scratch).unwrap();
            best = best.min(t.elapsed().as_secs_f64() * 1e9);
            runs += 1;
        }
        println!("1 1 0 fft {size} 0 0 {best:.1}");
    }
}

fn main() {
    let fit = std::env::args().nth(1).as_deref() == Some("fit");
    if fit {
        time_transforms();
    }
    let ratios = [(16, 1), (2, 1), (8, 1), (160, 147), (2560, 147), (147, 160), (1, 64), (147, 1280)];
    if !fit {
        println!("up/down      taps  taps per output | direct ns  transform ns | chosen, its expected ns");
    }
    for (up, down) in ratios {
        for periods in [16usize, 64, 256, 1024, 8192, 65_536] {
            // `periods` of the lower rate
            let len = periods * up.max(down) as usize;
            if len > 1 << 22 || (fit && len > 1 << 21) {
                continue;
            }
            let fir = filter(up, down, len);
            let ratio = Ratio::new(up as usize, down as usize);
            let budget = if fit { 0.03 } else { 0.15 };
            let mut row = Vec::new();
            if periods <= 8192 {
                row.push(time(&fir, &Options { run: Run::Direct, ..Options::default() }, budget));
            }
            row.push(time(&fir, &Options { run: Run::Transform, ..Options::default() }, budget));
            if fit {
                let span = len.div_ceil(up as usize);
                for block in [span / 40, span / 16, span / 7, span / 4, span / 2, span, 2 * span] {
                    row.push(time(&fir, &Options { run: Run::Transform, max_block: Some(block), ..Options::default() }, budget));
                }
                for (method, ns) in &row {
                    let how = match method {
                        Method::Rows => "rows 0 0 0".into(),
                        Method::Tiles => "tiles 0 0 0".into(),
                        Method::Blocks(s) => format!("blocks {} {} {}", s.hop, s.span, s.parts),
                    };
                    println!("{up} {down} {len} {how} {ns:.3}");
                }
                continue;
            }
            let chosen = cost::choose(len, ratio, &Options::default());
            let name = match chosen {
                Method::Blocks(s) => format!("transform {} + {} in, {} part(s)", s.hop, s.span, s.parts),
                m => format!("direct, {}", if m == Method::Rows { "rows" } else { "tiles" }),
            };
            let direct = if row.len() == 2 { format!("{:9.1}", row[0].1) } else { "        -".into() };
            println!(
                "{:>9} {len:>8} {:>8} | {direct} {:>12.1}  | {name}, {:.1}",
                format!("{up}/{down}"),
                len.div_ceil(up as usize),
                row[row.len() - 1].1,
                cost::estimate(chosen, len, ratio)
            );
        }
    }
}
