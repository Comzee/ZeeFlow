// SPDX-License-Identifier: MIT
use dsp_api::Quantiser;
use dsp_ladder_steady::Ladder;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counter;
thread_local!(static COUNT: Cell<usize> = const { Cell::new(0) });

// SAFETY: delegate every operation unchanged to the system allocator.
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        COUNT.with(|v| v.set(v.get()+1));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        COUNT.with(|v| v.set(v.get()+1));
        unsafe { System.dealloc(p, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counter = Counter;

#[test]
fn processing_and_reset_do_not_touch_the_heap() {
    for gap in [1.0,1.5] {
        let mut q = Ladder::new(705600,16,gap,1,0).unwrap();
        let mut y = [0; 512];
        let before = COUNT.with(Cell::get);
        q.process(&[1.0;512],&mut y);
        q.reset();
        q.process(&[0.0;512],&mut y);
        assert_eq!(before, COUNT.with(Cell::get));
    }
}
