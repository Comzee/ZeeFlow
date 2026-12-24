// SPDX-License-Identifier: MIT
//! While streaming, the audio side must not touch the heap: with a card, without one, and during the change.
mod common;
#[path = "common/soft_card.rs"]
mod soft_card;
use dsp_api::{Process, Resampler};
use dsp_card::{layout::Cut, Offload, Placement, Settings, Work};
use common::*;
use std::{alloc::{GlobalAlloc, Layout, System}, cell::Cell, sync::{atomic::Ordering::*, Arc}, time::Duration};

thread_local! { static CALLS: Cell<u64> = const { Cell::new(0) }; }
struct Counting;
fn count() { let _ = CALLS.try_with(|c| c.set(c.get() + 1)); }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { count(); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { count(); unsafe { System.dealloc(p, l) } }
}
#[global_allocator]
static HEAP: Counting = Counting;

#[test]
fn streaming_does_not_allocate() {
    let (first, second, same) = (random_fir(3000, 4, 1), random_fir(500, 8, 1), random_fir(3000, 1, 1));
    let knobs: Arc<soft_card::Knobs> = Arc::default();
    let mut s = Settings::new(44_100);
    s.cut = Cut { block: Some(256), blocks_per_cycle: 2, ..Cut::default() };
    s.patience = Some(Duration::from_secs(1));
    let mut x = noise(40_000, 1);
    x[17] = f64::NAN;
    let off = Offload::new(Placement::OFF);
    let soft = Offload::with_boards(Some(soft_card::soft_card(&knobs)), Some(soft_card::soft_card(&knobs)), u64::MAX);
    #[allow(unused_mut)]
    let mut places = vec![off, soft];
    #[cfg(feature = "cuda")]
    places.push(Offload::new(Placement { memory_limit: 100 << 20, ..Placement::EVERYTHING }));
    for (i, offload) in places.iter().enumerate() {
        let mut up = offload.open(Work::Filter, &[&first, &second], 1, s).channels;
        let mut eq = offload.open(Work::Convolution, &[&same], 1, s).channels;
        let mut y = Vec::with_capacity(up[0].max_output(x.len()));
        let before = CALLS.with(Cell::get);
        for (k, p) in x.chunks_mut(333).enumerate() {
            Resampler::process(&mut up[0], p, &mut y);
            Process::process(&mut eq[0], p);
            if i == 1 && k == 60 { knobs.dead.store(1, Relaxed); }
        }
        Resampler::reset(&mut up[0]);
        assert_eq!(CALLS.with(Cell::get) - before, 0, "place {i}");
        println!("place {i}: {:?}", up[0].counts());
        if i == 1 { assert!(up[0].counts().card > 0 && up[0].counts().processor > 0); }
    }
}
