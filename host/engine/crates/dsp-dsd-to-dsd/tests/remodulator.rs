// SPDX-License-Identifier: MIT
//! The whole way through a new modulator.
mod common;
use common::*;
use dsp_dsd_meter::Transform;
use dsp_dsd_to_dsd::{Remodulator, Settings, filters::by_name};
use dsp_level::limiter::{Limiter, LimiterSettings};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

/// Counts allocations of the thread that asks for it.
struct Counting;
thread_local!(static ALLOCATIONS: Cell<usize> = const { Cell::new(0) });
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { let _ = ALLOCATIONS.try_with(|c| c.set(c.get() + 1)); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) } }
}
#[global_allocator]
static COUNTING: Counting = Counting;

fn remodulator(from: u32, to: u32, volume_db: f64) -> Remodulator {
    let (m, late) = modulator("seven-pair", to, 5);
    Remodulator::new(&Settings { volume_db, ..Settings::new(from, to, by_name("matched").unwrap()) }, m, late).unwrap()
}

/// Audio-band level, against a sine at 0 dBFS, of `bits` less `ideal`.
fn error(bits: &[u8], hz: u32, ideal: impl Fn(f64) -> f64) -> f64 {
    let x = samples(bits);
    let n = (hz as usize / 16).next_power_of_two();
    let e: Vec<f64> = (0..n).map(|k| x[hz as usize / 100 + k] - HALF * ideal((hz as usize / 100 + k) as f64 / hz as f64)).collect();
    Transform::new(&e, hz as f64).powers().audio(&[])
}

#[test]
fn level_time_and_noise_are_right() {
    for (from, to, volume, worst) in [(DSD64, DSD64, 0.0, -115.0), (DSD64, 4 * DSD64, -20.0, -115.0), (4 * DSD64, 6_144_000, -6.0, -115.0)] {
        let track = recording("seven-pair", from, from as usize / 8 / 8, sine(997.0, 0.9));
        let mut r = remodulator(from, to, volume);
        r.play_at_once();
        let mut out = Vec::new();
        r.process(&track, &mut out);
        r.finish(&mut out);
        assert_eq!(out.len() as u64, (track.len() as u64 * to as u64).div_ceil(from as u64));
        // a wrong level by 0.0001 dB, or a shift by one bit at DSD64, would show here
        let gain = 10f64.powf(volume / 20.0);
        let e = error(&out, to, |t| gain * sine(997.0, 0.9)(t));
        assert!(e < worst, "{from} to {to}: {e}");
        assert_eq!(r.overloads(), 0);
    }
}

#[test]
fn block_sizes_change_nothing_and_reset_starts_afresh() {
    let track = recording("seven-pair", DSD64, 40_000, sine(3000.0, 0.8));
    let run = |r: &mut Remodulator, size: usize| {
        let mut out = Vec::new();
        r.play();
        track.chunks(size).for_each(|b| r.process(b, &mut out));
        r.finish(&mut out);
        out
    };
    let whole = run(&mut remodulator(DSD64, 3_072_000, -3.0), track.len());
    let mut r = remodulator(DSD64, 3_072_000, -3.0);
    r.play();
    r.process(&track[..10_001], &mut Vec::new());
    r.reset();
    assert!(run(&mut r, 77) == whole);
}

#[test]
fn volume_moves_and_pauses_make_no_click_and_allocate_nothing() {
    let level = 0.8;
    let track = recording("seven-pair", DSD64, 1 << 16, |_| level);
    let mut r = remodulator(DSD64, 2 * DSD64, 0.0);
    let mut out = Vec::with_capacity(4 * track.len());
    let before = ALLOCATIONS.with(Cell::get);
    r.play();
    for (k, block) in track.chunks(5000).enumerate() {
        match k { 3 => r.set_volume_db(-12.0), 5 => r.pause(), 7 => r.play(), 9 => r.set_volume_db(f64::NAN), 10 => r.set_volume_db(-3.0), _ => {} }
        r.process(block, &mut out);
        assert!(k != 6 || r.silent());
    }
    assert_eq!(ALLOCATIONS.with(Cell::get), before);
    // every change is 5 ms long, so nothing of it may be left above 3 kHz: 1 ms of a sine there, moved along
    let (x, hz) = (samples(&out), 2.0 * DSD64 as f64);
    let n = (hz * 0.002) as usize;
    let probe: Vec<(f64, f64)> = (0..n).map(|k| { let w = (std::f64::consts::PI * (k as f64 + 0.5) / n as f64).sin().powi(4) * 16.0 / 3.0 / n as f64; let a = std::f64::consts::TAU * 5000.0 * k as f64 / hz; (w * a.cos(), w * a.sin()) }).collect();
    let worst = (n..x.len() - 2 * n).step_by(n / 7).map(|at| { let (c, s) = probe.iter().zip(&x[at..]).fold((0.0, 0.0), |(c, s), (p, v)| (c + p.0 * v, s + p.1 * v)); f64::hypot(c, s) }).fold(0.0, f64::max);
    assert!(db(worst) < -85.0, "{}", db(worst));
}

#[test]
fn a_limiter_holds_the_peaks_of_a_loud_disc() {
    // an SACD may reach +3.1 dB
    let track = recording("seven-roomy", DSD64, 1 << 16, sine(400.0, 1.38));
    let run = |limited: bool| {
        let mut r = remodulator(DSD64, DSD64, 0.0);
        if limited { r = r.with_limiter(Box::new(Limiter::new(DSD64, LimiterSettings::MODULATOR))) }
        r.play();
        r.process(&track, &mut Vec::new());
        r.overloads()
    };
    assert!(run(false) > 0);
    assert_eq!(run(true), 0);
}
