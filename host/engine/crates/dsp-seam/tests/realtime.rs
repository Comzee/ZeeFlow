// SPDX-License-Identifier: MIT
//! Nothing asks for memory or gives it back while music runs, changes included. Making a `Next` does; that is done elsewhere.

use dsp_api::{Fir, Phase};
use dsp_seam::{Next, Seam};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counting;
static CALLS: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call goes to the system's allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.dealloc(at, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn next(up: u32, down: u32, taps: usize, centre: usize, fade: usize) -> Next {
    let fir = Fir { name: "test", up, down, taps: (0..taps).map(|i| 1.0 / (1.0 + i.abs_diff(centre) as f64)).collect(), centre: centre as f64, phase: Phase::Linear };
    Next::new(dsp_convolver::resamplers(&fir, 1).unwrap().pop(), up as usize, down as usize, fade, 2000)
}

#[test]
fn nothing_allocates_while_music_runs() {
    // Short, long, minimum phase, another rate; every pair of neighbours is a change, whichever is further behind its input.
    let make = || {
        vec![
            next(4, 1, 300, 150, 0), next(4, 1, 100_000, 50_000, 882), next(4, 1, 300, 150, 882), next(4, 1, 60_000, 10, 882), next(2, 1, 90_000, 45_000, 0),
            next(2, 1, 400, 200, 0), next(320, 147, 40_000, 20_000, 0), next(320, 147, 90_000, 200, 441), next(4, 1, 300, 150, 0),
        ]
    };
    for block in [1, 64, 441, 5000] {
        let mut chain = make().into_iter();
        let mut seam = Seam::new(chain.next().unwrap());
        let input = vec![0.3; block];
        let mut out = Vec::with_capacity(2_000_000);
        for mut waiting in chain {
            let before = CALLS.load(Relaxed);
            let mut fed = 0;
            seam.feed(&input, &mut out);
            assert!(seam.change(waiting).is_ok());
            while seam.is_changing() || fed < 5000 {
                out.clear();
                seam.feed(&input, &mut out);
                fed += block;
            }
            waiting = seam.take_retired().unwrap();
            assert_eq!(CALLS.load(Relaxed), before, "blocks of {block}");
            drop(waiting);
        }
        out.clear();
        let before = CALLS.load(Relaxed);
        seam.end(&mut out);
        assert_eq!(CALLS.load(Relaxed), before, "the end, blocks of {block}");
    }
}
