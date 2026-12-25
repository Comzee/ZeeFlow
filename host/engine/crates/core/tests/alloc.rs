// SPDX-License-Identifier: MIT
//! While a stream runs, nothing allocates: not the callback, which may never wait for the memory manager, and not the
//! worker either. This program counts every allocation of the process over 10 s of music on each output, and in DSD. It has no libtest
//! harness, whose own threads would be counted.

mod support;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use support::*;

struct Counting;
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call goes to the system's allocator as it is.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::SeqCst);
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::SeqCst);
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::SeqCst);
        unsafe { System.realloc(ptr, layout, size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn main() {
    for (output, name, format) in [(PLAIN, "plain", None), (PLAIN, "look ahead", None), (FULL, "full", None), (FULL, "linked", None), (FULL, "dsd", Some("dsd256"))] {
        let mut list = outputs();
        list[1].dsd = Some(engine_core::DsdOutput { wire: engine_sender::Format::DsdU32, highest: 256, both_families: true, modulator: "simple-2".into(), direct: false });
        if name == "look ahead" {
            list[0].source_processes.push("rebuild-peaks".into());
        }
        if name == "linked" {
            list[1].processes.push("swap".into());
        }
        list[1].format = format.map(Into::into);
        let mut b = Bench::new(list);
        b.activate(output);
        b.track("a", 16.0, 44_100, 16, 2);
        b.play(&["a"]);
        b.advance(2.0);
        let before = ALLOCATIONS.load(Ordering::SeqCst);
        for _ in 0..200 {
            assert!(b.engine.sender().fake().advance(50_000_000).is_ok() && b.engine.settle(PATIENCE));
        }
        let made = ALLOCATIONS.load(Ordering::SeqCst) - before;
        b.assert_no_underrun();
        println!("{name}: {made} allocations in 10 s of music");
        assert_eq!(made, 0);
    }
}
