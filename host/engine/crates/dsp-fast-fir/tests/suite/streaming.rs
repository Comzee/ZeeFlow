// SPDX-License-Identifier: MIT
//! What a player relies on: the same bits whatever the block sizes and threads, a clean reset, no trouble from bad
//! input, and no memory taken while running.
use crate::common::{noise, random_fir};
use dsp_api::{Process, Resampler};
use dsp_fast_fir::num::{Dd, Real};
use dsp_fast_fir::stream::FastFir;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local!(static ALLOCATIONS: Cell<usize> = const { Cell::new(0) });
struct Counting;
// SAFETY: hands everything to the system allocator.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCATIONS.with(|a| a.set(a.get() + 1));
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCATIONS.with(|a| a.set(a.get() + 1));
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static GLOBAL: Counting = Counting;

const PLANS: [&str; 6] = ["direct", "save:256:128:1", "add:1024:256:3", "save:4096:3072:1", "graded-save:16:4", "graded-add:32:8"];
const RATES: [(u32, u32); 4] = [(1, 1), (16, 1), (1, 8), (5, 3)];

fn stream<T: Real>(c: &mut impl Resampler, x: &[f64], mut sizes: impl Iterator<Item = usize>) -> Vec<f64> {
    let (mut y, mut rest) = (vec![], x);
    while !rest.is_empty() {
        let n = sizes.next().unwrap().min(rest.len());
        c.process(&rest[..n], &mut y);
        rest = &rest[n..];
    }
    c.flush(&mut y);
    y
}

#[test]
fn same_bits_for_any_blocks_any_threads_and_after_reset() {
    let x = noise(6000, 21);
    for (up, down) in RATES {
        for plan in PLANS {
            // One partition holds the 1025 taps per branch at most.
            let fir = random_fir(up, down, 900 * (up * down) as usize);
            let make = |threads| FastFir::<f64>::new(&fir, plan.parse().unwrap(), threads).unwrap().converter();
            let mut c = make(1);
            let whole = stream::<f64>(&mut c, &x, std::iter::repeat(x.len()));
            // `flush` has reset the converter; use it again, with odd pieces, and stop halfway once.
            let mut s = 1usize;
            let odd = std::iter::from_fn(move || { s = s * 5 % 1009; Some(s) });
            assert!(stream::<f64>(&mut c, &x, odd) == whole, "{plan} {up}/{down}: pieces");
            c.process(&x[..1234], &mut vec![]);
            c.reset();
            assert!(stream::<f64>(&mut c, &x, std::iter::repeat(1)) == whole, "{plan} {up}/{down}: reset");
            assert!(stream::<f64>(&mut make(2), &x, std::iter::repeat(700)) == whole, "{plan} {up}/{down}: threads");
        }
    }
}

#[test]
fn in_place_equals_converter_after_the_wait() {
    let x = noise(9000, 5);
    let fir = random_fir(1, 1, 1000);
    for plan in PLANS {
        let f = FastFir::<f64>::new(&fir, plan.parse().unwrap(), 1).unwrap();
        let want = stream::<f64>(&mut f.converter(), &x, std::iter::repeat(999));
        let mut p = f.same_rate().unwrap();
        for _ in 0..2 {
            let mut y = x.clone();
            let mut rest = &mut y[..];
            for n in (1..).map(|i| i * 7 % 301 + 1) {
                let (now, later) = rest.split_at_mut(n.min(rest.len()));
                p.process(now);
                rest = later;
                if rest.is_empty() {
                    break;
                }
            }
            let wait = p.wait();
            assert!(y[..wait].iter().all(|&y| y == 0.0));
            assert!(y[wait..] == want[..9000 - wait], "{plan}");
            p.reset();
        }
    }
}

/// Bad samples count as silence, so what comes out is the output for the cleaned input, bit for bit.
#[test]
fn bad_input_is_silence() {
    let mut bad = noise(5000, 8);
    let mut good = bad.clone();
    for (i, v) in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e308, -1e100, 5e-324, 1e-200].into_iter().enumerate() {
        bad[600 * i + 13] = v;
        good[600 * i + 13] = 0.0;
    }
    for (up, down) in RATES {
        let fir = random_fir(up, down, 2000);
        for plan in PLANS.into_iter().filter(|p| *p != "save:4096:3072:1" || up * down > 1) {
            let mut c = FastFir::<f64>::new(&fir, plan.parse().unwrap(), 1).unwrap().converter();
            let (a, b) = (stream::<f64>(&mut c, &bad, std::iter::repeat(512)), stream::<f64>(&mut c, &good, std::iter::repeat(512)));
            assert!(a == b && a.iter().all(|y| y.is_finite()), "{plan} {up}/{down}");
        }
    }
}

/// After the music the output is zero to the last bit once the filter has run out.
#[test]
fn silence_after_the_end() {
    let fir = random_fir(16, 1, 9000);
    for plan in PLANS {
        let mut c = FastFir::<f64>::new(&fir, plan.parse().unwrap(), 1).unwrap().converter();
        let mut y = vec![];
        c.process(&noise(3000, 1), &mut y);
        c.process(&vec![0.0; 40000], &mut y);
        assert!(y[(3000 + 563 + 8192) * 16..].iter().all(|&y| y == 0.0), "{plan}");
    }
}

fn allocations<T: Real>() {
    for (up, down) in RATES {
        let fir = random_fir(up, down, 900 * (up * down) as usize);
        for plan in PLANS {
            let f = FastFir::<T>::new(&fir, plan.parse().unwrap(), 1).unwrap();
            let mut c = f.converter();
            let x = noise(20000, 3);
            let mut y = Vec::with_capacity(c.max_output(700));
            let before = ALLOCATIONS.with(|a| a.get());
            for x in x.chunks(700) {
                y.clear();
                c.process(x, &mut y);
            }
            c.reset();
            assert_eq!(ALLOCATIONS.with(|a| a.get()), before, "{plan} {up}/{down}");
        }
    }
}

#[test]
fn takes_no_memory_while_running() {
    allocations::<f64>();
    allocations::<Dd<f64>>();
}

#[test]
fn refuses_nonsense() {
    let fir = random_fir(1, 1, 100);
    for plan in ["save:100:50:1", "save:64:66:1", "save:64:30:1", "save:64:32:0", "graded-save:24:4", "graded-save:64:1", "add:16:8:1"] {
        assert!(FastFir::<f64>::new(&fir, plan.parse().unwrap(), 1).is_err(), "{plan}");
    }
    let mut broken = fir.clone();
    broken.taps[3] = f64::NAN;
    assert!(FastFir::<f64>::new(&broken, "direct".parse().unwrap(), 1).is_err());
    assert!(FastFir::<f64>::new(&random_fir(2, 1, 9), "direct".parse().unwrap(), 1).unwrap().same_rate().is_err());
    assert!("save:64".parse::<dsp_fast_fir::plan::Plan>().is_err());
}

/// Speed, in absolute terms: a million taps, 16 times up, at least 10 times faster than 705.6 kHz on one thread.
/// Measured here at about 100 times; the test only catches accidents.
#[test]
fn fast_enough() {
    let f = FastFir::<f64>::new(&random_fir(16, 1, 1 << 20), "save:65536:32768:1".parse().unwrap(), 1);
    // This plan has two partitions per branch.
    let mut c = f.unwrap().converter();
    let x = noise(4 * 32768, 2);
    let mut y = Vec::with_capacity(c.max_output(x.len()));
    let start = std::time::Instant::now();
    c.process(&x, &mut y);
    let times = y.len() as f64 / 705600.0 / start.elapsed().as_secs_f64();
    assert!(times > 10.0, "{times} times real time");
}

#[test]
fn a_filter_shorter_than_the_ratio_can_be_flushed() {
    let fir = random_fir(16, 1, 7);
    for plan in ["direct", "save:64:32:1"] {
        let mut c = FastFir::<f64>::new(&fir, plan.parse().unwrap(), 1).unwrap().converter();
        let mut y = Vec::new();
        c.process(&[1.0; 32], &mut y);
        let n = y.len();
        c.flush(&mut y);
        assert_eq!((n, y.len()), (512, 512), "{plan}: nothing that was given out is taken back");
    }
}
