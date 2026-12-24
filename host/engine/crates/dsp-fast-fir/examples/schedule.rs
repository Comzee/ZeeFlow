// SPDX-License-Identifier: MIT
//! How evenly a plan spreads its work, and what a second thread brings.
//!
//! `schedule UP DOWN TAPS SOURCE_HZ plan ...`. Every cycle is timed; for each place in the pattern of slices the
//! fastest of several rounds counts, so that interruptions by other programs do not show.
use dsp_api::Resampler;
use dsp_fast_fir::plan::Plan;
#[path = "../tests/suite/stand_in.rs"]
mod stand_in;
use stand_in::sinc;
use dsp_fast_fir::stream::FastFir;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize| a[i].parse::<usize>().expect("a whole number");
    let (up, down, taps, hz) = (n(1), n(2), n(3), n(4) as f64);
    let fir = sinc(up as u32, down as u32, taps);
    println!("{taps} taps, {up}/{down}, {hz} Hz in");
    println!("{:<24}{:>8}{:>10}{:>16}{:>16}{:>12}", "plan", "threads", "wait ms", "mean load %", "worst cycle %", "x real");
    let plans: Vec<Plan> = a[5..].iter().map(|p| p.parse().unwrap()).collect();
    // A graded plan runs on one thread whatever it is given.
    let jobs: Vec<(Plan, usize)> = plans.iter().flat_map(|&p| [(p, 1), (p, 2)]).filter(|j| j.1 == 1 || !matches!(j.0, Plan::Graded { .. })).collect();
    let mut best: Vec<Vec<f64>> = vec![vec![]; jobs.len()];
    for _ in 0..5 {
        for (&(plan, threads), best) in jobs.iter().zip(&mut best) {
            let mut c = FastFir::<f64>::new(&fir, plan, threads).unwrap().converter();
            let step = c.wait();
            // The pattern repeats with the largest block.
            let stages = plan.stages(taps.div_ceil(up * down) + 1).unwrap();
            let period = (stages.last().unwrap().block / stages[0].block).max(1);
            best.resize(period, f64::MAX);
            let x = vec![0.25; step];
            let mut y = Vec::with_capacity(c.max_output(step));
            // Fill the filter first, then time some rounds.
            let fill = (taps.div_ceil(up) / step + 1).next_multiple_of(period);
            for i in 0..fill + (3 * period).max(6) {
                y.clear();
                let start = Instant::now();
                c.process(&x, &mut y);
                let t = start.elapsed().as_secs_f64();
                if i >= fill {
                    best[i % period] = best[i % period].min(t);
                }
            }
        }
    }
    for ((plan, threads), best) in jobs.iter().zip(best) {
        let (mean, worst) = (best.iter().sum::<f64>() / best.len() as f64, best.iter().cloned().fold(0.0, f64::max));
        let time = plan.wait() as f64 * down as f64 / hz;
        println!("{:<24}{threads:>8}{:>10.2}{:>16.2}{:>16.2}{:>12.1}", plan.to_string(), time * 1e3, mean / time * 100.0, worst / time * 100.0, time / mean);
    }
}
