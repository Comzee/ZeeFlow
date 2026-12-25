// SPDX-License-Identifier: MIT
//! While a stream runs, nothing allocates: not the callback, which may never wait for the memory manager, and not the
//! worker either. This program counts every allocation of the process over 10 s of music on each output, and in DSD, then over some hundred changes of
//! what waits in the ring. It has no libtest harness, whose own threads would be counted.

mod support;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use engine_control::engine::{Engine, Output};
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
        changes(output, name, format);
    }
    blind_test();
}

/// The same while a blind test plays: 10 s in which another version is asked for every 50 ms. The sender, the switch and the engine's own command count; the
/// host's answer to the player, which is text, is not in it.
fn blind_test() {
    use engine_control::engine::*;
    let mut b = Bench::new(outputs());
    b.activate(FULL);
    b.track("a", 6.0, 44_100, 16, 2);
    b.play(&["a"]);
    let ask = Compare { choose: vec![], leave_out: vec![], limiter: None, volume_db: -0.5, passage: Some((1.0, 3.0)), length_s: 2.0, check: None, loud_spl: 95.0 };
    b.engine.listening_prepare(ask).unwrap();
    while b.engine.listening().stage != ListeningStage::Ready {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    b.engine.listening_play(0).unwrap();
    b.settle();
    b.advance(1.0);
    b.engine.listening_sound(1).unwrap();
    b.advance(1.0);
    let before = ALLOCATIONS.load(Ordering::SeqCst);
    for i in 0..200 {
        b.engine.listening_sound([1, 0, 3, 0, 2, 4][i % 6]).unwrap();
        assert!(b.engine.sender().fake().advance(50_000_000).is_ok() && b.engine.settle(PATIENCE));
    }
    let made = ALLOCATIONS.load(Ordering::SeqCst) - before;
    b.assert_no_underrun();
    println!("blind test: {made} allocations in 10 s with 200 switches");
    assert_eq!(made, 0);
}

/// The level, a pause and going on, with changes in what waits: once everything has been used once, they need no memory either. (A seek loads.)
fn changes(output: Output, name: &str, format: Option<&str>) {
    let mut list = outputs();
    list[1].dsd = Some(engine_core::DsdOutput { wire: engine_sender::Format::DsdU32, highest: 256, both_families: true, modulator: "simple-2".into(), direct: false });
    if name == "linked" {
        list[1].processes.push("swap".into());
    }
    list[1].format = format.map(Into::into);
    let mut b = Bench::new(list);
    b.engine.set_changes(output, engine_core::Changes::InBuffer);
    b.activate(output);
    b.track("a", 60.0, 44_100, 16, 2);
    b.play(&["a"]);
    b.advance(2.0);
    let levels = [-20.0, -27.0, -34.0].map(|db| outputs()[1].limits.level(db).unwrap());
    let mut made = 0;
    for round in 0..60 {
        // Two rounds of ten to begin with.
        if round == 20 {
            made = ALLOCATIONS.load(Ordering::SeqCst);
        }
        match round % 5 {
            3 => b.engine.pause().unwrap(),
            4 => b.engine.resume().unwrap(),
            n => b.engine.set_volume(levels[n]).unwrap(),
        }
        for _ in 0..4 {
            assert!(b.engine.sender().fake().advance(50_000_000).is_ok() && b.engine.settle(PATIENCE));
        }
    }
    let made = ALLOCATIONS.load(Ordering::SeqCst) - made;
    b.assert_no_underrun();
    println!("{name}: {made} allocations in 40 changes");
    assert_eq!(made, 0);
}
