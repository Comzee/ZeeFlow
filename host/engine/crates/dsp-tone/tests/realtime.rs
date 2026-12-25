// SPDX-License-Identifier: MIT
//! Nothing that streams may allocate. The allocator counts.
mod common;
use common::*;
use dsp_api::LinkedProcess;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use dsp_tone::matrix::Matrix;
use dsp_tone::output::{dsd_alignment, OutputStage};
use dsp_tone::setup::Setup;

struct Counting;
thread_local!(static CALLS: Cell<usize> = const { Cell::new(0) });
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        CALLS.with(|c| c.set(c.get() + 1));
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        CALLS.with(|c| c.set(c.get() + 1));
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn streaming_does_not_allocate() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("realtime");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("m.txt"), "20 -1\n1000 0\n20000 1.5\n").unwrap();
    let text = "options fir=linear prering=5ms
        pipe in0 > lshelf f=100 g=4 > out0
        pipe in1 > peak f=1000 q=2 g=-3 > delay 0.2ms > out1
        crossfeed out0 out1 preset=2
        loudness out0 out1 from=-60 to=-20 > lshelf f=80 s=0.5 g=20 > hshelf f=5000 s=1 g=6
        level out0 distance=2m gain=-1dB
        level out1 distance=2.3m
        correct out0 out1 \"m.txt\"";
    let setup = Setup::parse(text, &dir).unwrap();
    let mut matrix = Matrix::new(&setup, 96_000, 2, 2, 0.0).unwrap();
    let mut stage = OutputStage::new(&setup, 96_000, 2).unwrap();
    let mut tone = OutputStage::new(&Setup::parse("testtone level=-30dB each=1s", &dir).unwrap(), 96_000, 2).unwrap();
    let ears = Setup::parse("stage out0 out1 room=yes\nheadphone out0 out1 \"m.txt\"\ncrossfeed out0 out1", &dir).unwrap();
    let mut ears = dsp_tone::all_channels(&ears, 96_000, 2).unwrap().0;
    let measured = dsp_tone::correction::Measured::parse("20 -5\n400 2\n5000 -3\n10000 -6").unwrap();
    let mut timed = dsp_tone::timed::Timed::new(96_000, dsp_tone::timed::Stage::TimedRoom, &[measured], None).unwrap();
    let mut bits = dsd_alignment(&setup, 2, 2_822_400);
    std::fs::remove_dir_all(&dir).unwrap();
    let (a, b) = (Noise(1).vec(4096), Noise(2).vec(4096));
    let (mut x, mut y) = (vec![0.0; 4096], vec![0.0; 4096]);
    let mut dsd = vec![0x69u8; 512];

    let before = CALLS.with(|c| c.get());
    for round in 0..60 {
        for block in [4096, 1000, 1] {
            matrix.process(&[&a[..block], &b[..block]], &mut [&mut x[..block], &mut y[..block]]);
            stage.process(&mut [&mut x[..block], &mut y[..block]]);
            tone.process(&mut [&mut x[..block], &mut y[..block]]);
            ears.process(&mut [&mut x[..block], &mut y[..block]]);
            timed.process(&mut [&mut x[..block], &mut y[..block]]);
        }
        bits.iter_mut().for_each(|d| d.process(&mut dsd));
        matrix.set_volume(-round as f64);
        matrix.set_filters(round % 7 != 0);
        ears.set_headphones(round % 5 != 0);
        if round == 40 {
            matrix.reset();
            stage.reset();
            ears.reset();
            timed.reset();
        }
    }
    let calls = CALLS.with(|c| c.get()) - before;
    assert_eq!(calls, 0, "allocations while streaming");
    assert!(x.iter().chain(&y).any(|v| *v != 0.0));
}
