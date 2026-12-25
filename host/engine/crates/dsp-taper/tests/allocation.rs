// SPDX-License-Identifier: MIT
//! Count allocations on this thread only, including temporary allocations.
use dsp_api::Registry;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! { static CALLS: Cell<usize> = const { Cell::new(0) }; }
struct Count;
#[global_allocator]
static GLOBAL: Count = Count;

// SAFETY: both methods delegate to the same system allocator with the original layout.
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.with(|n| n.set(n.get()+1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[test]
fn no_heap_traffic_during_the_stream_or_at_the_end() {
    let mut r = Registry::new();
    dsp_taper::register(&mut r);
    for (name, source, output) in [
        ("taper-20", 44_100, 705_600), ("taper-20", 48_000, 705_600),
        ("taper-hires", 88_200, 768_000), ("taper-hires", 192_000, 44_100),
    ] {
        let mut stream = r.filter(name).unwrap()(source, output, 1).unwrap().pop().unwrap();
        let x = [0.3; 8197];
        let mut y = Vec::with_capacity(stream.max_output(x.len()+8192));
        CALLS.set(0);
        for block in x.chunks(11) {
            stream.process(block, &mut y);
        }
        stream.flush(&mut y);
        stream.reset();
        assert_eq!(CALLS.get(), 0, "{source} -> {output}");
    }
}
