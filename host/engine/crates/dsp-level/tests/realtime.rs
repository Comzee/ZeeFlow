// SPDX-License-Identifier: MIT
//! The audio thread must never wait for the allocator.
use dsp_api::{LinkedProcess, Process};
use dsp_level::{crest::CrestLimiter, fader::Fader, knee::*, limiter::*, volume::Volume};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;
// Of this thread only: the test harness allocates on its own ones whenever it likes.
thread_local! { static CALLS: Cell<usize> = const { Cell::new(0) } }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { CALLS.set(CALLS.get() + 1); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { CALLS.set(CALLS.get() + 1); unsafe { System.dealloc(p, l) } }
}
#[global_allocator]
static COUNTING: Counting = Counting;

#[test]
fn streaming_never_allocates() {
    let mut v = Volume::new(705_600, 1.0);
    let mut one = Limiter::new(705_600, LimiterSettings::PCM);
    let mut two = LinkedLimiter::new(705_600, 2, LimiterSettings::MODULATOR_WITH_PEAKS);
    let (mut fader, mut quick) = (Fader::new(705_600, 1.0), KneeLimiter::new(705_600, Hold::Always));
    let mut crest = CrestLimiter::new(705_600, 2);
    let (mut a, mut b) = ([0.0; 512], [0.0; 512]);
    let before = CALLS.get();
    for i in 0..2000 {
        for (j, x) in a.iter_mut().enumerate() { *x = 1.5 * ((i * 512 + j) as f64 * 0.01).sin(); }
        b = a;
        if i % 3 == 0 { v.set_gain(0.5 + (i % 2) as f64) }
        v.process(&mut a);
        one.process(&mut b);
        if i % 5 == 0 { fader.set((i % 3) as f64) }
        fader.process(&mut b);
        quick.process(&mut b);
        two.process(&mut [&mut a, &mut b]);
        for (j, x) in a.iter_mut().enumerate() { *x = if (i * 512 + j) % 2341 < 6 { 1.2 } else { 0.5 }; }
        crest.process(&mut [&mut a, &mut b]);
        if i == 1000 { v.fade_in(); one.reset(); fader.fade_in(); quick.reset(); two.reset(); crest.reset(); }
    }
    assert_eq!(CALLS.get(), before);
    assert!(one.events() > 0 && b[0].is_finite());
}
