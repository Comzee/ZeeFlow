// SPDX-License-Identifier: MIT
//! Plays silence-free test music at real speed without a sound card, 10 ms at a time, and reports how punctual the
//! filter is. Shows what a player would see, also when the card gets into trouble half way.
//!
//! player TAPS UP CHANNELS SOURCE_HZ SECONDS [--processor] [--block N] [--second TAPS2 UP2] [--busy MS | --crash] [--limit MB]

use dsp_api::{Fir, Phase, Resampler};
use dsp_card::{board::Drill, layout::Cut, Offload, Placement, Settings, Work};
use std::time::{Duration, Instant};

fn main() {
    let (mut n, mut placement, mut cut, mut drill, mut second) = (Vec::<usize>::new(), Placement { memory_limit: 600 << 20, ..Placement::EVERYTHING }, Cut::default(), None, None);
    let fir = |taps: usize, up: usize| Fir { name: "player", up: up as u32, down: 1, centre: 0.0, phase: Phase::Linear, taps: (0..taps).map(|i| (i as f64 * 1e-3).cos() * up as f64 / taps as f64).collect() };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().and_then(|v| v.parse::<usize>().ok()).expect("a number after the option");
        match a.as_str() {
            "--processor" => placement = Placement::OFF,
            "--block" => cut.block = Some(value()),
            "--second" => { let t = value(); second = Some(fir(t, value())); }
            "--busy" => drill = Some(Drill::Busy(value() as u32)),
            "--crash" => drill = Some(Drill::Crash),
            "--limit" => placement.memory_limit = (value() as u64) << 20,
            _ => n.push(a.parse().expect("a number")),
        }
    }
    let [taps, up, channels, rate, seconds] = n[..] else { panic!("see the top of examples/player.rs") };
    let first = fir(taps, up);
    let firs: Vec<&Fir> = std::iter::once(&first).chain(&second).collect();
    let offload = Offload::new(placement);
    let mut settings = Settings::new(rate as u32);
    settings.cut = cut;
    let mut open = offload.open(Work::Filter, &firs, channels, settings);
    println!("{}; cycle {:.1} ms, rescue {:.1} ms per channel, takeover covered on 1 thread: {}, on 2: {}", open.outcome, open.cycle.as_secs_f64() * 1e3, open.rescue.as_secs_f64() * 1e3, open.covered(1), open.covered(2));
    let piece = rate / 100;
    let x: Vec<f64> = (0..piece).map(|i| 0.25 * (i as f64 * std::f64::consts::TAU / piece as f64).sin()).collect();
    let mut y = Vec::with_capacity(open.channels[0].max_output(piece) + open.channels[0].cycle_out());
    let (mut calls, start) = (Vec::with_capacity(seconds * 100), Instant::now());
    for i in 0..seconds * 100 {
        if i == seconds * 50 { if let Some(d) = drill { offload.drill(Work::Filter, d); } }
        std::thread::sleep((Duration::from_millis(10) * i as u32).saturating_sub(start.elapsed()));
        let t = Instant::now();
        for c in &mut open.channels { y.clear(); c.process(&x, &mut y); }
        calls.push(t.elapsed());
    }
    calls.sort();
    println!("calls for 10 ms of music: median {:?}, 99 % under {:?}, longest {:?}; {:?}{}", calls[calls.len() / 2], calls[calls.len() * 99 / 100], calls[calls.len() - 1], open.channels[0].counts(),
        offload.lost(Work::Filter).map_or(String::new(), |e| format!("; card lost: {e}")));
}
