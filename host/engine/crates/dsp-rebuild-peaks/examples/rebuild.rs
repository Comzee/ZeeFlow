// SPDX-License-Identifier: MIT
//! Runs the process over raw 64-bit files, one channel: rebuild RATE IN OUT [why]. Prints processor seconds and what was done.
use dsp_api::Process;
use dsp_rebuild_peaks::stream::RebuildPeaks;
fn cpu() -> f64 { std::fs::read_to_string("/proc/thread-self/schedstat").unwrap().split(' ').next().unwrap().parse::<f64>().unwrap() * 1e-9 }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut y: Vec<f64> = std::fs::read(&a[2]).unwrap().chunks_exact(8).map(|b| f64::from_le_bytes(b.try_into().unwrap())).collect();
    let mut p = RebuildPeaks::new(a[1].parse().unwrap());
    let n = y.len();
    y.resize(n + p.delay(), 0.0);
    let t = cpu();
    let mut worst = 0.0f64;
    let mut segments = 0;
    for b in y.chunks_mut(1024) {
        let t = cpu();
        p.process(b);
        worst = worst.max(cpu() - t);
        if a.len() > 4 && p.tally().segments > segments {
            println!("{segments}: {:?}", p.evidence());
            segments += 1;
        }
    }
    println!("{:.3} {:.4} {:?}", cpu() - t, worst, p.tally());
    std::fs::write(&a[3], y[p.delay()..].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
}
