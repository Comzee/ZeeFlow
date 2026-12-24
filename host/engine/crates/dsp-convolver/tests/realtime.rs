// SPDX-License-Identifier: MIT
//! No allocation while streaming, no drift over an hour, and a floor under the speed.
//! One test function: the allocation counter is global, and timing wants the machine to itself.

mod common;
use common::*;
use dsp_api::Resampler;
use dsp_convolver::plan::{Options, Plan, Run};
use dsp_convolver::route::{convert as route, Stages, TWO_STAGE};
use common::standin::WindowedSinc;
use std::alloc::{GlobalAlloc, Layout, System};
use std::f64::consts::TAU;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
// SAFETY: hands everything to the system allocator.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static GLOBAL: Counting = Counting;

fn streaming_never_allocates() {
    let x = Noise(21).take(50_000);
    let light = dsp_convolver::light::upsampler(16);
    for (up, down, len) in [(16, 1, 40_000), (2560, 147, 300_000), (147, 160, 9000), (1, 32, 8000)] {
        let fir = random_fir(up, down, len, len / 2);
        for run_as in [Run::Direct, Run::Transform] {
            for chain in [vec![&fir], vec![&fir, &light]] {
                let mut channel = Plan::new(&chain, &options(run_as)).unwrap().channel();
                let mut out = Vec::with_capacity(channel.max_output(977).max(channel.max_flush()));
                let before = ALLOCATIONS.load(Relaxed);
                for block in x.chunks(977) {
                    out.clear();
                    channel.process(block, &mut out);
                }
                out.clear();
                channel.flush(&mut out);
                channel.reset();
                assert_eq!(ALLOCATIONS.load(Relaxed), before, "{up}/{down} {len} {run_as:?}");
            }
        }
    }
}

/// An hour of a 997 Hz tone from 44.1 to 48 kHz: the last second still has the right phase.
fn an_hour_keeps_exact_time() {
    let filter = WindowedSinc { periods: 48.0, cut: 0.8, beta: 18.0 };
    let plan = route(&filter, 44_100, 48_000, Stages::One, &Options::default()).unwrap();
    let mut channel = plan.channel();
    // the tone repeats every second, so one second of it serves for the hour
    let second: Vec<f64> = (0..44_100).map(|n| (TAU * 997.0 * n as f64 / 44_100.0).sin()).collect();
    let mut out = Vec::with_capacity(channel.max_output(second.len()));
    let mut count = 0usize;
    for _ in 0..3600 {
        count += out.len();
        out.clear();
        channel.process(&second, &mut out);
    }
    let start = count;
    let tone = |m: usize| (TAU * ((997 * m) % 48_000) as f64 / 48_000.0).sin();
    let error = db(peak(out.iter().enumerate().map(|(i, y)| y - tone(start + i))));
    println!("after an hour: {error:.1} dB from the ideal tone");
    let mut tail = Vec::new();
    channel.flush(&mut tail);
    assert_eq!(start + out.len() + tail.len(), 3600 * 48_000);
    assert!(error < -150.0, "{error:.1} dB"); // the ripple of the short stand-in filter
}

/// Far below what an idle desktop core does (docs/dsp/resampling.md "The choices"), to survive a busy machine.
fn it_is_fast_enough() {
    let million = WindowedSinc { periods: 65_536.0, cut: 0.9999, beta: 12.0 };
    let usual = WindowedSinc { periods: 128.0, cut: 0.92, beta: 14.0 };
    let jobs = [
        ("a million taps, 44.1 to 705.6 kHz", &million, 705_600, Stages::One, 8.0),
        ("2048 taps, 44.1 to 705.6 kHz", &usual, 705_600, Stages::One, 8.0),
        ("two stages, 44.1 kHz to DSD256", &usual, 11_289_600, TWO_STAGE, 3.0),
    ];
    for (name, filter, to, stages, least) in jobs {
        let mut channel = route(filter, 44_100, to, stages, &Options::default()).unwrap().channel();
        let x = Noise(22).take(4 * 65_536);
        let mut out = Vec::with_capacity(channel.max_output(4096));
        let start = Instant::now();
        for block in x.chunks(4096) {
            out.clear();
            channel.process(block, &mut out);
        }
        let speed = x.len() as f64 / 44_100.0 / start.elapsed().as_secs_f64();
        println!("{name}: {speed:.0} times real time");
        assert!(speed > least, "{name}: only {speed:.1} times real time");
    }
}

#[test]
fn realtime() {
    streaming_never_allocates();
    an_hour_keeps_exact_time();
    it_is_fast_enough();
}
