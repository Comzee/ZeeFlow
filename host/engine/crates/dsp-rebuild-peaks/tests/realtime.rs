// SPDX-License-Identifier: MIT
//! Nothing allocates while it plays, and the worst music leaves time to spare.
mod common;
use common::*;
use dsp_api::Process;
use dsp_rebuild_peaks::RebuildPeaks;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::time::Instant;

struct Counting;
thread_local! {
    static CALLS: Cell<u64> = const { Cell::new(0) };
}

// SAFETY: hands everything to the system's allocator and only counts.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        CALLS.with(|c| c.set(c.get() + 1));
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        CALLS.with(|c| c.set(c.get() + 1));
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Processor time of this thread, so that other programs on the machine do not count; else the time since `start`.
fn seconds(start: Instant) -> f64 {
    let text = std::fs::read_to_string("/proc/thread-self/schedstat").ok();
    text.and_then(|t| t.split(' ').next()?.parse::<f64>().ok()).map_or(start.elapsed().as_secs_f64(), |ns| ns * 1e-9)
}

#[test]
fn no_allocation_and_faster_than_the_music() {
    let start = Instant::now();
    for (kind, how, over, rate) in [("bass", "hard", 6.0, 44_100), ("bass", "hard", 14.0, 44_100), ("speech", "soft", 6.0, 44_100), ("strings", "hard", 6.0, 192_000), ("bass", "soft", 6.0, 705_600), ("rock", "hard", 3.0, 768_000)] {
        let length = if rate > 200_000 { 3.0 } else { 6.0 };
        let (_, mut y) = spoil(&music(kind, 1, rate, length), how, over);
        // the worst case of the finder: every top tilted
        if over > 10.0 { let mut low = 0.0; y.iter_mut().for_each(|v| { low += 0.02 * (*v - low); *v -= 0.4 * low }) }
        let mut p = RebuildPeaks::new(rate);
        let (block, mut worst) = (rate as usize / 25, 0.0f64);
        let begun = seconds(start);
        let before = CALLS.with(|c| c.get());
        for b in y.chunks_mut(block) {
            let t = Instant::now();
            p.process(b);
            worst = worst.max(t.elapsed().as_secs_f64());
        }
        let calls = CALLS.with(|c| c.get()) - before;
        let load = (seconds(start) - begun) / length;
        println!("{kind} {how} +{over} at {rate} Hz: {:.0} % of a core for one channel, {:.0} ns a sample, longest block of 40 ms took {:.0} ms by the clock on the wall", 100.0 * load, load / rate as f64 * 1e9, worst * 1e3);
        assert_eq!(calls, 0);
        assert!(load < 0.9, "{load}"); // loose: the machine may be busy
    }
}
