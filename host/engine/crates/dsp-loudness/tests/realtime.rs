// SPDX-License-Identifier: MIT
//! The audio thread must never wait for the allocator.
use dsp_api::{Level, VolumeStage};
use dsp_loudness::Stage;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;
// Of this thread only: the test harness allocates on its own ones whenever it likes.
thread_local! { static CALLS: Cell<usize> = const { Cell::new(0) } }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        CALLS.set(CALLS.get() + 1);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        CALLS.set(CALLS.get() + 1);
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static COUNTING: Counting = Counting;

#[test]
fn streaming_never_allocates() {
    let mut s = Stage::new(705_600);
    let mut b = [0.0; 512];
    let before = CALLS.get();
    for i in 0..3000 {
        b.iter_mut().enumerate().for_each(|(j, x)| *x = ((i * 512 + j) as f64 * 0.01).sin());
        let l = Level { volume_db: -((i % 50) as f64), reference_db: (i % 7 != 0).then_some(-10.0), ceiling_db: 0.0 };
        match i % 100 {
            50 => s.jump(l),
            70 => s.reset(),
            _ if i % 3 == 0 => s.set(l),
            _ => {}
        }
        s.process(&mut b);
    }
    assert_eq!(CALLS.get(), before);
    assert!(b.iter().all(|x| x.is_finite()));
}
