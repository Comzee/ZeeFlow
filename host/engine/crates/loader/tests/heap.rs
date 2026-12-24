// SPDX-License-Identifier: MIT
//! The RAM budget covers what a load really holds: the heap high-water mark of a load stays inside what it reserved.
//!
//! Its own test program with a counting allocator (live bytes and their peak, every thread). A track with a 1 MiB Vorbis
//! comment must not cost a copy of the comment: metadata the loader does not use is skipped by its length.
mod common;
use common::*;
use engine_loader::{Budget, Cancel, decode::workspace_bytes, load_track};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn grow(n: usize) {
    let live = LIVE.fetch_add(n, Ordering::SeqCst) + n;
    PEAK.fetch_max(live, Ordering::SeqCst);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        grow(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::SeqCst);
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        LIVE.fetch_sub(layout.size(), Ordering::SeqCst);
        grow(new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

#[test]
fn a_load_stays_inside_what_it_reserved() {
    let mut spec = Spec::new(44_100, 16, 2, 100);
    spec.style.vorbis = 1 << 20;
    spec.style.application = 1 << 18;
    let flac = flac::encode(&spec);
    let server = Server::start();
    server.ok("/t/1.flac", &flac.bytes);
    let mut cfg = config(&[&server.origin()]);
    let pcm = 100u64 * 2 * 2;
    // exactly what the load reserves: the body, the samples, the block buffer
    cfg.ram_budget_bytes = flac.bytes.len() as u64 + pcm + workspace_bytes(4096, 2);
    let budget = Budget::new(cfg.ram_budget_bytes);
    let before = LIVE.load(Ordering::SeqCst);
    PEAK.store(before, Ordering::SeqCst);
    let track = load_track(&cfg, &server.url("/t/1.flac"), &Cancel::new(), &budget).expect("load");
    let peak = PEAK.load(Ordering::SeqCst) - before;
    assert!(read_all(&track) == flac.samples);
    // the rest is the request, the header buffer and a few small structures
    let slack = 64 * 1024;
    assert!(
        peak as u64 <= cfg.ram_budget_bytes + slack,
        "HEAP PEAK {peak} bytes over the {} the load reserved (+{slack} slack): the budget does not cover what the load holds",
        cfg.ram_budget_bytes
    );
    // and the budget really is the bound: one byte less and the load is refused, not squeezed in
    cfg.ram_budget_bytes -= 1;
    let r = load_track(&cfg, &server.url("/t/1.flac"), &Cancel::new(), &Budget::new(cfg.ram_budget_bytes));
    assert!(matches!(r, Err(engine_loader::LoadError::OverBudget)), "{:?}", r.map(|t| t.frames()));
}
