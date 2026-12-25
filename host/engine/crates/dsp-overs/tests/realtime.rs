// SPDX-License-Identifier: MIT
//! The audio thread must never wait for the allocator, and never do more than its share of work, whatever comes in.
mod common;
use common::*;
use dsp_overs::limiter::{Settings, UltrasonicLimiter};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;
// Of this thread only: the test harness allocates on its own ones whenever it likes.
thread_local! { static CALLS: Cell<usize> = const { Cell::new(0) } }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { CALLS.set(CALLS.get() + 1); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { CALLS.set(CALLS.get() + 1); unsafe { System.dealloc(p, l) } }
}
#[global_allocator]
static COUNTING: Counting = Counting;

/// Music that is hard to limit, from tame to senseless: noise, tones near 20 kHz, clicks, steps of the largest numbers that are let in.
fn hard(kind: usize, len: usize, rate: f64) -> Vec<f64> {
    let mut random = Random(kind as u64 + 1);
    match kind {
        0 => random.noise(len, 4.0),
        1 => tone(len, 19_000.0, rate, 2.0, 0.0),
        2 => tone(len, 997.0, rate, 1.41, 0.0),
        3 => random.noise(len, 1.0).iter().map(|x| 64.0 * x.signum()).collect(),
        4 => tone(len, 14_000.0, rate, 1.1, 0.0).iter().zip(tone(len, 60.0, rate, 0.8, 0.0)).map(|(a, b)| a + b).collect(),
        _ => (0..len).map(|_| if random.next() < 0.002 { 8.0 } else { 0.1 }).collect(),
    }
}

#[test]
fn streaming_never_allocates() {
    let mut l = UltrasonicLimiter::new(705_600, 2, Settings::PCM);
    let signals: Vec<Vec<f64>> = (0..6).map(|k| hard(k, 200_000, 705_600.0)).collect();
    let (mut a, mut b) = ([0.0; 512], [0.0; 512]);
    let before = CALLS.get();
    for (i, x) in signals.iter().enumerate() {
        for (x, y) in x.chunks_exact(512).zip(signals[(i + 1) % 6].chunks_exact(512)) {
            a.copy_from_slice(x);
            b.copy_from_slice(y);
            l.process(&mut [&mut a, &mut b]);
        }
        if i == 3 { l.reset(); l.clear_counters(); }
    }
    assert_eq!(CALLS.get(), before);
    assert!(l.events() > 0 && a[0].is_finite());
}

#[test]
fn the_work_stays_within_its_budget() {
    for rate in [88_200u32, 352_800, 705_600] {
        for kind in 0..6 {
            let mut l = UltrasonicLimiter::new(rate, 1, Settings::PCM);
            let mut x = hard(kind, rate as usize, rate as f64);
            let budget = Settings::PCM.work * 1e6;
            let mut before = 0.0;
            // In 40 ms at most what was saved up, 0.2 s of it, what comes in, and what the last rounds go over; over a second little more than its income.
            for block in x.chunks_mut(rate as usize / 25) {
                l.process(&mut [block]);
                let work = l.counters().work;
                assert!(work - before <= budget * 0.28, "{rate} Hz, kind {kind}: {} s of budget in 40 ms", (work - before) / budget);
                before = work;
            }
            assert!(before <= budget * 1.25, "{rate} Hz, kind {kind}: {} s of budget in 1 s", before / budget);
        }
    }
}
