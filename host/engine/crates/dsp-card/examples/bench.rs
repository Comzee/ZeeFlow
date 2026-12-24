// SPDX-License-Identifier: MIT
//! Speed of one filter on the card and on the processor, through the same calls a player makes; copies to and from the
//! card are counted.
//!
//! bench [--card-only | --processor-only] [--seconds S] [--limit MB] TAPS UP DOWN CHANNELS SOURCE_HZ BLOCK BLOCKS_PER_CYCLE [TAPS2 UP2]
//! BLOCK 0 lets the crate choose. Prints one line per device: times faster than real time (best and median of 7 runs),
//! ns per output sample, and ms per cycle and channel.

use dsp_api::{Fir, Phase, Resampler};
use dsp_card::{layout::Cut, Channel, Offload, Placement, Settings, Work};
use std::time::{Duration, Instant};

fn fir(taps: usize, up: u32, down: u32) -> Fir {
    // The values do not matter for the speed; a slow cosine keeps the levels sane.
    let taps: Vec<f64> = (0..taps).map(|i| (i as f64 * 1e-3).cos() * up as f64 / taps as f64).collect();
    Fir { name: "bench", up, down, centre: 0.0, phase: Phase::Linear, taps }
}

/// Runs all channels in turn for `time` and returns seconds per cycle of all channels.
fn run(channels: &mut [Channel], x: &[f64], y: &mut Vec<f64>, time: f64) -> f64 {
    let start = Instant::now();
    let mut cycles = 0;
    while cycles < 3 || start.elapsed().as_secs_f64() < time {
        for c in channels.iter_mut() { y.clear(); c.process(x, y); }
        cycles += 1;
    }
    start.elapsed().as_secs_f64() / cycles as f64
}

fn main() {
    let (mut card, mut processor, mut seconds, mut limit) = (true, true, 1.0, 600u64);
    let mut n: Vec<usize> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--card-only" => processor = false,
            "--processor-only" => card = false,
            "--seconds" => seconds = args.next().unwrap().parse().unwrap(),
            "--limit" => limit = args.next().unwrap().parse().unwrap(),
            _ => n.push(a.parse().expect("a whole number")),
        }
    }
    let first = fir(n[0], n[1] as u32, n[2] as u32);
    let second = n.get(7).map(|&t| fir(t, n[8] as u32, 1));
    let firs: Vec<&Fir> = std::iter::once(&first).chain(&second).collect();
    let mut settings = Settings::new(n[4] as u32);
    settings.cut = Cut { block: (n[5] > 0).then_some(n[5]), blocks_per_cycle: n[6], ..Cut::default() };
    settings.patience = Some(Duration::from_secs(20));
    for (name, wanted, placement) in [("card", card, Placement { memory_limit: limit << 20, ..Placement::EVERYTHING }), ("processor", processor, Placement::OFF)] {
        if !wanted { continue; }
        let offload = Offload::new(placement);
        let start = Instant::now();
        let mut open = offload.open(Work::Filter, &firs, n[3], settings);
        let loading = start.elapsed().as_secs_f64();
        let x = vec![0.25; open.channels[0].cycle_in()];
        let mut y = Vec::with_capacity(2 * open.channels[0].cycle_out());
        run(&mut open.channels, &x, &mut y, 0.0);
        let mut t: Vec<f64> = (0..7).map(|_| run(&mut open.channels, &x, &mut y, seconds / 7.0)).collect();
        t.sort_by(f64::total_cmp);
        let real = open.cycle.as_secs_f64();
        let outputs = (open.channels[0].cycle_out() * n[3]) as f64;
        let l = open.layouts[0];
        println!("{name:9} taps {} ratio {}/{}{} ch {} block {} x {} parts {}: {:.1} / {:.1} x real time, {:.3} / {:.3} ns/output, {:.3} ms/cycle/channel, cycle {:.1} ms, rescue {:.1} ms, load {:.2} s, card MB {}, {}",
            n[0], n[1], n[2], second.as_ref().map_or(String::new(), |s| format!(" then {} taps x {}", s.taps.len(), s.up)), n[3], l.block, l.blocks_per_cycle, l.parts,
            real / t[0], real / t[3], t[0] / outputs * 1e9, t[3] / outputs * 1e9, t[3] / n[3] as f64 * 1e3, real * 1e3,
            open.rescue.as_secs_f64() * 1e3, loading, offload.memory(Work::Filter) >> 20, open.outcome);
        let c = open.channels[0].counts();
        if name == "card" && c.processor > 0 { println!("          note: {} of {} cycles were computed by the processor", c.processor, c.processor + c.card); }
    }
}
