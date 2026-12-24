// SPDX-License-Identifier: MIT
//! The trade between waiting, load, memory and rounding error, for one filter and many plans.
//!
//! `trade PASSES UP DOWN TAPS SOURCE_HZ [plan ...]`; without plans, a ladder of all kinds. The input is full-scale
//! white noise. Times are the fastest of several passes. The error is taken against the double-double engine, whose
//! output the tests show to be the exact sum, correctly rounded.
use dsp_api::{Fir, Resampler};
use dsp_fast_fir::measure::{choose, plan_bytes, Limits, Speed};
use dsp_fast_fir::num::{Dd, Real};
use dsp_fast_fir::plan::{Overlap, Plan};
#[path = "../tests/suite/stand_in.rs"]
mod stand_in;
use stand_in::{noise, sinc};
use dsp_fast_fir::stream::FastFir;
use std::time::Instant;

/// Output for the whole input, and seconds per output sample once the filter is full.
fn run<T: Real>(f: &FastFir<T>, x: &[f64], full: usize) -> (Vec<f64>, f64, usize) {
    let mut c = f.converter();
    let step = c.wait().max(256);
    let mut y = Vec::with_capacity(c.max_output(x.len()));
    // Touch the memory first, or the clock would count the system handing out pages.
    y.resize(y.capacity(), 1.0);
    y.clear();
    let (head, rest) = x.split_at(full.next_multiple_of(step).min(x.len() / 2));
    c.process(head, &mut y);
    let (before, start) = (y.len(), Instant::now());
    rest.chunks(step).for_each(|x| c.process(x, &mut y));
    let t = start.elapsed().as_secs_f64() / (y.len() - before).max(1) as f64;
    (y, t, c.bytes())
}

fn ladder(taps: usize, cost: impl Fn(&Plan) -> f64) -> Vec<Plan> {
    let even = |transform, block, blocks| Plan::Even { overlap: Overlap::Save, transform, block, blocks };
    let mut plans = vec![Plan::Direct];
    for lg in (6..=24).step_by(2) {
        let k = 1usize << lg;
        plans.push(even(k, k / 2, 1));
        if k + 1 > taps + k / 2 {
            plans.push(even(k, (k + 1 - taps) / 4 * 4, 1));
            break;
        }
    }
    plans.extend([even(4096, 1024, 1), even(4096, 512, 1), even(1024, 512, 4), even(1024, 512, 16), even(65536, 32768, 4)]);
    plans.push(Plan::Even { overlap: Overlap::Add, transform: 65536, block: 32768, blocks: 1 });
    for (block, growth) in [(16, 8), (64, 8), (256, 4), (256, 8), (256, 16), (1024, 8)] {
        plans.push(Plan::Graded { overlap: Overlap::Save, block, growth });
    }
    // Plans too slow to be of use would only take time to measure.
    plans.retain(|p| cost(p) < 1e-6);
    plans
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize| a[i].parse::<usize>().expect("a whole number");
    let (passes, up, down, taps, hz) = (n(1), n(2), n(3), n(4), n(5) as f64);
    let fir: Fir = sinc(up as u32, down as u32, taps);
    let branch = taps.div_ceil(up * down) + 1;
    let start = Instant::now();
    let speed = Speed::measure::<f64>((4 * branch).next_power_of_two().min(1 << 22));
    println!("{taps} taps, {up}/{down}, {hz} Hz in, {:.0} Hz out, one channel, one thread (speed of the machine measured in {:.1} s)", hz * up as f64 / down as f64, start.elapsed().as_secs_f64());
    let cost = |p: &Plan| speed.cost::<f64>(&fir, p).unwrap_or(f64::MAX);
    let plans: Vec<Plan> = if a.len() > 6 { a[6..].iter().map(|p| p.parse().unwrap()).collect() } else { ladder(branch, cost) };

    // Long enough for every plan to run some cycles after the filter has filled.
    let full = taps.div_ceil(up);
    let longest = plans.iter().map(|p| p.wait() * down).max().unwrap();
    let x = noise(full + (full / 2).max(3 * longest).max(20000 / up), 0);
    // The reference must fit into 1.8 GB beside everything else, even with 16 million taps.
    let roomy = Limits { wait: full.clamp(1024, 1 << 19), bytes: 600 << 20 };
    let fine = Speed::measure::<Dd<f64>>((4 * branch).next_power_of_two().min(1 << 20));
    let exact = FastFir::<Dd<f64>>::new(&fir, choose::<Dd<f64>>(&fir, &roomy, &fine), 1).unwrap();
    let (reference, t, _) = run(&exact, &x, full);
    println!("double-double by {}: {:.1} ns per output, {:.1} x real time", exact.plan(), t * 1e9, down as f64 / (t * hz * up as f64));
    drop(exact);
    println!("{:<26}{:>10}{:>11}{:>9}{:>9}{:>9}{:>10}{:>9}{:>9}", "plan", "wait ms", "predicted", "ns/out", "x real", "MB filt", "MB chan", "rms dBFS", "max dBFS");
    // Several passes over all plans, the fastest counts: other work on the machine only ever adds time, and comes
    // and goes in seconds.
    let from = full * up / down;
    let mut rows = vec![];
    for pass in 0..passes {
        for (i, p) in plans.iter().enumerate() {
            let f = FastFir::<f64>::new(&fir, *p, 1).unwrap();
            let (y, t, bytes) = run(&f, &x, full);
            if pass == 0 {
                let errors = y.iter().zip(&reference).skip(from).map(|(y, r)| (y - r).abs());
                let count = y.len().min(reference.len()) - from;
                let (sum, worst) = errors.fold((0.0, 0f64), |(s, w), e| (s + e * e, w.max(e)));
                rows.push((t, f.bytes(), bytes, (sum / count as f64).sqrt(), worst));
            }
            rows[i].0 = rows[i].0.min(t);
        }
    }
    let db = |x: f64| 20.0 * x.log10();
    for (p, (t, filter, channel, rms, worst)) in plans.iter().zip(rows) {
        println!(
            "{:<26}{:>10.2}{:>11.1}{:>9.1}{:>9.1}{:>9.1}{:>10.2}{:>9.1}{:>9.1}",
            p.to_string(),
            (p.wait() * down) as f64 / hz * 1e3,
            cost(p) * 1e9,
            t * 1e9,
            down as f64 / (t * hz * up as f64),
            filter as f64 / 1e6,
            channel as f64 / 1e6,
            db(rms),
            db(worst)
        );
    }
    println!("\nchosen by measuring, for a longest wait of:");
    for ms in [0.0, 1.0, 6.0, 25.0, 100.0, 400.0, 1500.0, 5000.0] {
        let p = choose::<f64>(&fir, &Limits { wait: (ms * hz / 1e3) as usize, bytes: 600 << 20 }, &speed);
        println!("{ms:>7} ms: {:<26} predicted {:>7.1} ns/out, {:>6.0} x real time, {:>6.1} MB", p.to_string(), cost(&p) * 1e9, down as f64 / (cost(&p) * hz * up as f64), plan_bytes::<f64>(&fir, &p).unwrap() as f64 / 1e6);
    }
}
