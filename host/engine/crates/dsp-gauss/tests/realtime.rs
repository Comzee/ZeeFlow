// SPDX-License-Identifier: MIT
//! No memory is requested while music plays.

use dsp_api::{FirDesign, Resampler};
use dsp_gauss::{Follow, find, polyphase::Polyphase};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counting;
static CALLS: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static COUNTING: Counting = Counting;

#[test]
fn streaming_allocates_nothing() {
    let x: Vec<f64> = (0..50_000).map(|i| (i as f64 * i as f64 * 0.01).sin() * 0.5).collect();
    let mut fixed = Polyphase::new(&find("bell-long").unwrap().design(44_100, 768_000).unwrap());
    let mut follow = Follow::new(44_100, 768_000, 2).unwrap();
    // Room for exactly `max_output`: a filter that promises too little is found here.
    let mut one = Vec::with_capacity(fixed.max_output(x.len()));
    let mut two = vec![Vec::with_capacity(follow.max_output(x.len())), Vec::with_capacity(follow.max_output(x.len()))];
    let before = CALLS.load(Relaxed);
    for size in [441, 4410] {
        for block in x.chunks(size) {
            fixed.process(block, &mut one);
            follow.process(&[block, block], &mut two);
        }
        fixed.reset();
        follow.reset();
        one.clear();
        two.iter_mut().for_each(Vec::clear);
    }
    assert_eq!(CALLS.load(Relaxed), before);
}
