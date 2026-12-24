// SPDX-License-Identifier: MIT
//! Nothing allocates while music runs, if the output has the room that `max_output` asks for.

use dsp_api::{Registry, registry::Convolver};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::{Arc, atomic::{AtomicUsize, Ordering::Relaxed}};

struct Counting;
static CALLS: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call goes to the system's allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        unsafe { System.dealloc(at, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn nothing_allocates_while_music_runs() {
    let mut registry = Registry::new();
    dsp_interpolate::register(&mut registry, &(Arc::new(dsp_convolver::resamplers) as Convolver));
    for name in ["sinh-sinc-16k", "free-ratio", "free-ratio-closed", "free-ratio-short", "periodic-light", "periodic-16k"] {
        for (source, output) in [(44_100, 88_200), (44_100, 768_000), (192_000, 44_100), (96_000, 48_000)] {
            if name.starts_with("periodic") && output != 88_200 { continue; }
            if name == "sinh-sinc-16k" && output < source {
                continue;
            }
            let mut channel = registry.filter(name).unwrap()(source, output, 1).unwrap().remove(0);
            for block in [1, 441, 1024, 5000] {
                let input = vec![0.1; block];
                let room = channel.max_output(block);
                let mut out = Vec::with_capacity(room);
                for _ in 0..40 {
                    out.clear();
                    let before = CALLS.load(Relaxed);
                    channel.process(&input, &mut out);
                    assert_eq!(CALLS.load(Relaxed), before, "{name} {source} {output}, blocks of {block}");
                    assert!(out.len() <= room, "{name} {source} {output}, blocks of {block}: {} of {room}", out.len());
                }
            }
        }
    }
}
