// SPDX-License-Identifier: MIT
//! Nothing that runs during playback may allocate; and all of it must be much faster than the music.
mod common;
use common::*;
use dsp_api::Process;
use dsp_source_care::cleanup::CleanupFilter;
use dsp_source_care::clip::{ClipFinder, Limiting};
use dsp_source_care::declip::{Declip, PeakLift};
use dsp_source_care::edge::EdgeCounter;
use dsp_source_care::edge_repair::EdgeRepair;
use dsp_source_care::loudness::Loudness;
use dsp_source_care::meter::{LevelMeter, Spectrogram, Word};
use dsp_source_care::scan::Scan;
use dsp_source_care::truepeak::TruePeak;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::time::Instant;

struct Counting;
thread_local! {
    static CALLS: Cell<u64> = const { Cell::new(0) };
    static HELD: Cell<i64> = const { Cell::new(0) };
}

// SAFETY: hands everything to the system's allocator and only counts.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        CALLS.with(|c| c.set(c.get() + 1));
        HELD.with(|h| h.set(h.get() + l.size() as i64));
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        CALLS.with(|c| c.set(c.get() + 1));
        HELD.with(|h| h.set(h.get() - l.size() as i64));
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Processor time of this thread, so that other programs on the machine do not count; else the time since `start`.
fn seconds(start: Instant, cpu: Option<f64>) -> f64 {
    let wall = start.elapsed().as_secs_f64();
    match (cpu, cpu_time()) {
        (Some(a), Some(b)) if b - a > 0.02 => b - a, // it advances in steps of some milliseconds
        _ => wall,
    }
}

fn cpu_time() -> Option<f64> {
    let text = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    Some(text.split(' ').next()?.parse::<f64>().ok()? * 1e-9)
}

/// Makes something and prints the memory it keeps.
fn weigh<T>(name: &str, rate: u32, make: impl FnOnce() -> T) -> T {
    let before = HELD.with(|h| h.get());
    let made = make();
    println!("{name:34} at {rate:7} Hz: {:7.0} kB", (HELD.with(|h| h.get()) - before) as f64 / 1024.0);
    made
}

/// Allocations and speed (times real time) of a job over some blocks.
fn watch(name: &str, rate: u32, x: &[f64], mut job: impl FnMut(&mut [f64])) {
    let mut y = x.to_vec();
    let (cpu, start) = (cpu_time(), Instant::now());
    let before = CALLS.with(|c| c.get());
    y.chunks_mut(441).for_each(&mut job);
    let calls = CALLS.with(|c| c.get()) - before;
    let speed = x.len() as f64 / rate as f64 / seconds(start, cpu);
    println!("{name:34} at {rate:7} Hz: {speed:7.0} times real time, {calls} allocations");
    assert_eq!(calls, 0, "{name}");
    assert!(speed > 1.5, "{name}: {speed}"); // a loose limit: the machine may be busy
}

#[test]
fn streaming_does_not_allocate_and_keeps_up() {
    for rate in [44_100, 192_000, 768_000] {
        let x = music(rate, if rate > 200_000 { 2.0 } else { 6.0 }, 1);
        let ceiling = 0.4 * x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let cut: Vec<f64> = x.iter().map(|v| v.clamp(-ceiling, ceiling)).collect();
        let mut d = weigh("declipping", rate, || Declip::new(rate));
        watch("declipping, 8 dB over", rate, &cut, |b| d.process(b));
        assert!(d.rebuilt() > 0);
        let mut e = weigh("edge repair", rate, || EdgeRepair::new(rate, rate as f64 / 2.0).unwrap());
        watch("edge repair", rate, &x, |b| e.process(b));
        let mut p = weigh("peak lift", rate, || PeakLift::new(rate, Limiting { ceiling, mean_excess_db: 1.0 }));
        watch("peak lift", rate, &cut, |b| p.process(b));
        let mut e = weigh("incident counter", rate, || EdgeCounter::new(rate));
        watch("incident counter", rate, &x, |b| e.push(b, |_| {}));
        let mut f = ClipFinder::new(rate);
        watch("clipping finder", rate, &cut, |b| f.push(b, |_| {}));
        let mut l = weigh("loudness", rate, || Loudness::new(rate, &[1.0]));
        watch("loudness", rate, &x, |b| l.push(&[b]));
        let mut t = TruePeak::new();
        watch("true peak", rate, &x, |b| t.push(b));
        let mut m = LevelMeter::new(rate);
        watch("level meter", rate, &x, |b| m.push(b));
        let mut s = weigh("spectrogram", rate, || Spectrogram::new(rate, Word::Float64));
        watch("spectrogram", rate, &x, |b| s.push(b, |_| {}));
        // the offline scan may allocate, but not without bound
        let mut scan = weigh("whole scan, stereo", rate, || Scan::new(rate, 2));
        let (cpu, start) = (cpu_time(), Instant::now());
        let held = HELD.with(|h| h.get());
        x.chunks(65_536).for_each(|b| scan.push(&[b, b]));
        assert!(HELD.with(|h| h.get()) == held, "the scan keeps growing");
        println!("{:34} at {rate:7} Hz: {:7.0} times real time", "whole scan, stereo", x.len() as f64 / rate as f64 / seconds(start, cpu));
    }
}

#[test]
fn clean_up_filters_do_not_allocate_and_keep_up() {
    for (rate, filter) in [(44_100, CleanupFilter::Wall18Linear), (705_600, CleanupFilter::Edge20Linear), (705_600, CleanupFilter::Wall18Minimum), (11_289_600, CleanupFilter::Edge20Minimum)] {
        let mut rng = Rng(2);
        let x: Vec<f64> = (0..(rate as usize).clamp(400_000, 3_000_000)).map(|_| 0.1 * rng.gauss()).collect();
        let options = dsp_convolver::Options { max_block: Some(rate as usize / 5), ..Default::default() };
        let mut c = dsp_convolver::processes(&filter.fir(rate).unwrap(), 1, &options).unwrap().remove(0);
        println!("{} ms of delay", 1000 * c.delay() / rate as usize);
        watch(filter.name(), rate, &x, |b| c.process(b));
    }
}

// SOURCE: own | docs/dsp/source-care-notes.md "Spectrum memory". Includes active FFTs.
#[test]
fn the_spectrum_has_a_preallocated_workspace() {
    use dsp_source_care::band::LongSpectrum;
    let mut spectrum = LongSpectrum::new(96_000, 2);
    let x = [0.25; 1024];
    let start = CALLS.get();
    for _ in 0..200 {
        spectrum.push(&[&x, &x]);
    }
    assert_eq!(CALLS.get(), start);
    assert!(spectrum.level(0.0, 500.0).is_finite());
}

#[test]
fn adaptive_passages_allocate_nothing() {
    use dsp_source_care::adaptive::AdaptiveDeclip;
    for rate in [44100, 705600] {
        let mut p = weigh("adaptive declipping", rate, || AdaptiveDeclip::new(rate));
        let mut x = music(rate, 1.5, 77);
        // The noise level in this fixture decreases with increasing rate.
        // Drive the repair just as hard in both families.
        let peak = x.iter().fold(0.0_f64, |m,v| m.max(v.abs()));
        let ceiling = 0.60 * peak;
        for v in &mut x { *v = v.clamp(-ceiling, ceiling); }
        let before = CALLS.get();
        p.process(&mut x);
        let n = p.rebuilt();
        p.reset();
        p.process(&mut x);
        assert_eq!(CALLS.get(), before);
        assert!(n > 0, "no repairs at {rate} Hz, peak {peak}");
    }
}
