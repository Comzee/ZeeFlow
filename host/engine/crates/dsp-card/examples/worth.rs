// SPDX-License-Identifier: MIT
//! What does the card bring for a filter? Times the ordinary engine on one thread against the card, through the calls a player makes.
//! Both may collect up to 16,384 source samples.
//!
//! worth TAPS UP CHANNELS SOURCE_HZ [...]       four numbers per case; the table in docs/dsp/graphics-card.md
//! worth --power TAPS UP CHANNELS SOURCE_HZ     idle, open, playing at real speed, closed: 8 s each, watts from nvidia-smi

use dsp_api::{Fir, Phase, Resampler};
use dsp_card::{layout::Cut, shared::SharedCard, Offload, Outcome, Placement, Settings, Work};
use std::{process::Command, sync::Arc, thread::sleep, time::{Duration, Instant}};

/// A windowed sinc.
fn design(taps: usize, up: usize) -> Fir {
    use std::f64::consts::{PI, TAU};
    let centre = (taps as f64 - 1.0) / 2.0;
    let mut h: Vec<f64> = (0..taps).map(|i| {
        let (x, w) = (PI * 0.9 * (i as f64 - centre) / up as f64, TAU * (i as f64 + 0.5) / taps as f64);
        (if x.abs() < 1e-9 { 1.0 } else { x.sin() / x }) * (0.42 - 0.5 * w.cos() + 0.08 * (2.0 * w).cos())
    }).collect();
    let gain = up as f64 / h.iter().sum::<f64>();
    h.iter_mut().for_each(|v| *v *= gain);
    Fir { name: "worth", up: up as u32, down: 1, taps: h, centre, phase: Phase::Linear }
}
fn noise(n: usize) -> Vec<f64> {
    let mut s = 88172645463325252u64;
    (0..n).map(|_| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; ((s >> 11) as f64 / (1u64 << 52) as f64 - 1.0) * 0.5 }).collect()
}

/// Times real time over all channels, best and median of nine passes.
fn speed<R: Resampler + ?Sized>(lanes: &mut [Box<R>], piece: usize, music: Duration) -> (f64, f64) {
    let x = noise(piece);
    let mut y = Vec::with_capacity(lanes[0].max_output(piece) + (piece << 1));
    let mut pass = |calls: u32| {
        let start = Instant::now();
        for _ in 0..calls { for c in lanes.iter_mut() {
            y.clear();
            c.process(&x, &mut y);
        } }
        start.elapsed()
    };
    pass(4);                                                   // nothing is ready before the first blocks are full
    let one = pass(4) / 4;
    let calls = (Duration::from_millis(250).as_secs_f64() / one.as_secs_f64()).ceil().clamp(1.0, 1e5) as u32;
    let mut v: Vec<f64> = (0..9).map(|_| music.as_secs_f64() * calls as f64 / pass(calls).as_secs_f64()).collect();
    v.sort_by(f64::total_cmp);
    (v[8], v[4])
}

fn compare(taps: usize, up: usize, channels: usize, hz: usize) {
    let fir = design(taps, up);
    let piece = 1 << 14;
    let music = Duration::from_secs_f64(piece as f64 / hz as f64);
    let t = Instant::now();
    let mut engine = (dsp_convolver::convolver(dsp_convolver::Options { max_block: Some(piece), ..Default::default() }))(&fir, channels).expect("the engine takes any filter");
    let load = t.elapsed().as_millis();
    let (best, typical) = speed(&mut engine, piece, music);
    println!("{taps:9} taps x{up:<4} {channels} ch {hz:8} Hz: engine, 1 thread {best:8.1} / {typical:8.1} x real time, loaded in {load} ms");
    let limit = Placement { memory_limit: 480 << 20, ..Placement::EVERYTHING };
    let card = Offload::new(limit);
    let t = Instant::now();
    let settings = Settings { cut: Cut { longest_cycle: 1 << 14, ..Cut::default() }, patience: Some(Duration::from_secs(5)), ..Settings::new(hz as u32) };
    let open = card.open(Work::Filter, &[&fir], channels, settings);
    let load = t.elapsed().as_millis();
    if open.outcome != Outcome::Card { println!("{:>58} {}", "", open.outcome); return; }
    let (rescue, cycle, mb) = (open.rescue.as_secs_f64() * 1e3, open.cycle.as_secs_f64() * 1e3, card.memory(Work::Filter) >> 20);
    let mut lanes: Vec<Box<_>> = open.channels.into_iter().map(Box::new).collect();
    let (best, typical) = speed(&mut lanes, piece, music);
    // The same numbers?
    let x = noise((3 * piece).max(taps / up + 2 * piece));
    let run = |c: &mut dyn Resampler| { c.reset(); let mut y = Vec::new(); c.process(&x, &mut y); y.split_off(y.len().min(c.delay().round() as usize)) };
    let (a, b) = (run(engine[0].as_mut()), run(lanes[0].as_mut()));
    let common = a.len().min(b.len());
    let error = a.iter().zip(&b).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    println!("{:>46} card {best:8.1} / {typical:8.1} x real time, loaded in {load} ms; {mb} MB, cycle {cycle:.0} ms, takeover {rescue:.0} ms per channel, largest difference {:.0} dB, {} of {} cycles on the card, {common} values compared",
        "", 20.0 * error.max(1e-300).log10(), lanes[0].counts().card, lanes[0].counts().card + lanes[0].counts().processor);
}

fn watts(seconds: u64) -> String {
    let mut w = Vec::new();
    for _ in 0..seconds {
        sleep(Duration::from_secs(1));
        let out = Command::new("nvidia-smi").args(["--query-gpu=power.draw,memory.used,utilization.gpu", "--format=csv,noheader,nounits"]).output();
        let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        w.push(text.split(',').map(|v| v.trim().parse().unwrap_or(f64::NAN)).collect::<Vec<f64>>());
    }
    let last = &w[w.len() / 2..];                              // the first half is still settling
    let mean = |i: usize| last.iter().map(|v| v.get(i).copied().unwrap_or(f64::NAN)).sum::<f64>() / last.len() as f64;
    format!("{:.0} W, {:.0} MB, {:.0} % load", mean(0), mean(1), mean(2))
}

fn power(taps: usize, up: usize, channels: usize, hz: usize) {
    println!("before:  {}", watts(6));
    let fir = design(taps, up);
    let placement = Placement { memory_limit: 480 << 20, ..Placement::EVERYTHING };
    let card = SharedCard::new(placement, 0, Arc::new(|f, w| println!("{} taps {w}", f.taps.len())));
    let mut lanes = card.convolver()(&fir, channels).unwrap();
    println!("open:    {}", watts(8));
    let piece = hz / 25;
    let (x, end) = (noise(piece), Instant::now() + Duration::from_secs(9));
    let player = std::thread::spawn(move || {
        let (mut y, start, mut i) = (Vec::with_capacity(lanes[0].max_output(1 << 15)), Instant::now(), 0);
        while Instant::now() < end {
            for c in &mut lanes { y.clear(); c.process(&x, &mut y); }
            i += 1;
            sleep((Duration::from_millis(40) * i).saturating_sub(start.elapsed()));
        }
    });                                                        // the filter is dropped at the end of the thread
    println!("playing: {}", watts(8));
    player.join().unwrap();
    sleep(Duration::from_secs(12));
    println!("closed:  {} (open: {})", watts(6), card.is_open());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let n: Vec<usize> = args.iter().filter(|a| !a.starts_with('-')).map(|a| a.parse().expect("a number")).collect();
    for c in n.chunks_exact(4) {
        if args[0] == "--power" { power(c[0], c[1], c[2], c[3]) } else { compare(c[0], c[1], c[2], c[3]) }
    }
}
