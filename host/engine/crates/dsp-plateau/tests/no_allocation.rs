// SPDX-License-Identifier: MIT
//! Once made, the adaptive filter does not ask for memory while it plays, in calls of up to `LINKED_BLOCK` samples.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counting;
static ASKED: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ASKED.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn playing_asks_for_no_memory() {
    let tidy = dsp_plateau::ALL.iter().find(|d| d.name == "tidy-steep").unwrap();
    let convolver: dsp_api::registry::Convolver = Arc::new(dsp_convolver::resamplers);
    let x: Vec<f64> = (0..90_000).map(|i| (i as f64 * 2.3).sin() * 0.1).collect();
    let long: Vec<f64> = x.iter().chain(&x).copied().take(140_000).collect();
    for output in [705_600, 768_000] {
        let mut pair = tidy.resamplers(44_100, output, &convolver, 2).unwrap();
        let mut y = Vec::with_capacity(4 * pair[0].max_output(x.len()));
        let before = ASKED.load(Relaxed);
        for block in [1, 333, 4096, 20_000, 70_000] {
            x.chunks(block).take(2).for_each(|piece| pair.iter_mut().for_each(|r| r.process(piece, &mut y)));
        }
        pair.iter_mut().for_each(|r| r.flush(&mut y));
        pair.iter_mut().for_each(|r| r.reset());
        assert_eq!(ASKED.load(Relaxed), before, "{output}");
        // A call beyond the room set aside asks for more, once.
        for again in [false, true] {
            y.clear();
            let before = ASKED.load(Relaxed);
            pair.iter_mut().for_each(|r| r.process(&long, &mut y));
            pair.iter_mut().for_each(|r| r.flush(&mut y));
            assert_eq!(ASKED.load(Relaxed) == before, again, "{output}");
        }
    }
}
