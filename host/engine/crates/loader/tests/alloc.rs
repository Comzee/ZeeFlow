// SPDX-License-Identifier: MIT
//! No allocation on the consumer's read path once a track is loaded.
//!
//! This file is its own test program with a counting allocator. The consumer's path is: take the current track from the
//! loader, read it frame range by frame range into a buffer the consumer owns, ask for the snapshot. After the track
//! is loaded and the worker is idle, that must allocate nothing on any thread of the process.
mod common;
use common::*;
use engine_loader::{Entry, Loader};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

struct Counting;
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::SeqCst);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::SeqCst);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

#[test]
fn reading_a_loaded_track_allocates_nothing() {
    let server = Server::start();
    let mut flacs = Vec::new();
    for (i, (bits, rate)) in [(16u32, 44_100u32), (24, 192_000)].into_iter().enumerate() {
        let f = flac::encode(&Spec::new(rate, bits, 2, rate as usize / 2));
        server.ok(&format!("/t/{}.flac", i + 1), &f.bytes);
        flacs.push(f);
    }
    let l = Loader::start(config(&[&server.origin()]));
    let row = |i: usize| Entry { id: format!("r{i}"), uri: server.url(&format!("/t/{i}.flac")) };
    l.set_list(&[row(1), row(2)], Some("r1")).unwrap();
    assert!(l.wait_current(Duration::from_secs(10)).ready().is_some());
    assert!(l.wait_next(Duration::from_secs(10)).ready().is_some());
    assert!(l.wait_idle(Duration::from_secs(10)));

    // The counter works: a Vec is counted.
    let probe = ALLOCATIONS.load(Ordering::SeqCst);
    let v = vec![0u8; 100];
    assert!(ALLOCATIONS.load(Ordering::SeqCst) > probe, "the counting allocator does not count");
    drop(v);

    let mut buf = vec![0i32; 4096 * 2];
    let mut checksum = 0i64;
    let mut frames_read = 0u64;
    let before = ALLOCATIONS.load(Ordering::SeqCst);
    for round in 0..20 {
        let now = if round % 2 == 0 { l.current() } else { l.next() };
        let track = now.ready().expect("loaded").clone();
        let mut at = 0u64;
        loop {
            let n = track.read(at, &mut buf);
            if n == 0 {
                break;
            }
            checksum = checksum.wrapping_add(buf[..n * 2].iter().map(|v| *v as i64).sum::<i64>());
            at += n as u64;
        }
        frames_read += at;
        let s = l.snapshot();
        assert!(s.active && s.total == 2);
    }
    let after = ALLOCATIONS.load(Ordering::SeqCst);
    assert_eq!(after - before, 0, "{} allocations on the read path ({frames_read} frames read)", after - before);
    assert_eq!(frames_read, 10 * 22_050 + 10 * 96_000);
    // and what was read was the audio
    let expect: i64 = flacs[0].samples.iter().map(|v| *v as i64).sum::<i64>() * 10 + flacs[1].samples.iter().map(|v| *v as i64).sum::<i64>() * 10;
    assert_eq!(checksum, expect);
}
