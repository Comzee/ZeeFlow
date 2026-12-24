// SPDX-License-Identifier: MIT
//! Every way from a source to a DSD rate: the steps, their delay and their load, for one channel.
//!   cargo run --release --example routes                               the table (add `polynomial` for the other method)
//!   cargo run --release --example routes -- --taps SOURCE FROM DSD     the taps of one route, for the checks in design/
use dsp_api::Resampler;
use dsp_convolver::{Options, Plan, Timing};
use dsp_dsd_rate::{Method, intermediate_rate, steps};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let method = if args.iter().any(|a| a == "polynomial") { Method::Polynomial } else { Method::SpreadComb };
    if args.first().is_some_and(|a| a == "--taps") {
        let n = |i: usize| args.get(i).and_then(|a| a.parse().ok()).expect("three rates in Hz");
        for s in steps(method, n(1), n(2), n(3)).expect("no such route") {
            println!("{} {} {} {:?}", s.name, s.up, s.down, s.taps);
        }
        return;
    }
    println!("source   from     DSD rate  steps: up/down x taps per output   delay us  ns/output  % of a core  table KB");
    let x: Vec<f64> = (0..2048).map(|i| (i as f64 * 0.1).sin() * 0.5).collect();
    for source in [44_100u32, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000, 705_600, 768_000] {
        let from = intermediate_rate(source).expect("a sane rate");
        for dsd in [2_822_400u32, 3_072_000].into_iter().flat_map(|base| (0..6).map(move |k| base << k)) {
            let chain = steps(method, source, from, dsd).expect("every source reaches every rate");
            if chain.is_empty() {
                println!("{source:6} {from:8} {dsd:9}  none needed");
                continue;
            }
            let options = Options { timing: Timing::Whole, ..Options::default() };
            let mut channel = Plan::new(&chain.iter().collect::<Vec<_>>(), &options).expect("sound filters").channel();
            let mut y = Vec::with_capacity(channel.max_output(x.len()));
            let (begin, mut best) = (Instant::now(), f64::MAX);
            while begin.elapsed().as_secs_f64() < 0.1 {
                y.clear();
                let t = Instant::now();
                channel.process(&x, &mut y);
                best = best.min(t.elapsed().as_secs_f64() / y.len() as f64);
            }
            let how: Vec<String> = chain.iter().map(|s| format!("{}/{} x {}", s.up, s.down, s.taps.len().div_ceil(s.up as usize))).collect();
            let taps: usize = chain.iter().map(|s| s.taps.len()).sum();
            println!("{source:6} {from:8} {dsd:9}  {:36} {:6.2} {:10.2} {:10.2} {:9.1}", how.join(", "), channel.delay() / dsd as f64 * 1e6, best * 1e9, best * dsd as f64 * 100.0, taps as f64 * 8e-3);
        }
    }
}
