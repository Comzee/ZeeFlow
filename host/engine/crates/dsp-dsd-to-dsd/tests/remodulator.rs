// SPDX-License-Identifier: MIT
//! The whole way through a new modulator.
mod common;
use common::*;
use dsp_dsd_meter::Transform;
use dsp_dsd_to_dsd::{Remodulator, SILENCE, Settings, filters::by_name};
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

/// The music fades out, and then the bits have to stop as well.
#[test]
fn the_end_of_a_stream_does_not_click() {
    // the fade, and 2 ms of silence behind it
    let fade = (0.007 * DSD64 as f64 / 8.0).ceil() as usize;
    for (to, name, worst_allowed) in [(DSD64, "seven-pair", -58.0), (DSD64, "seven-follow", -58.0), (4 * DSD64, "seven-pair", -78.0)] {
        let (m, late) = modulator(name, to, 5);
        let mut r = Remodulator::new(&Settings::new(DSD64, to, by_name("matched").unwrap()), m, late).unwrap();
        let (mut quiet, mut cut) = (f64::MIN, f64::MIN);
        for k in 0..8 {
            let track = recording("seven-pair", DSD64, 9000 + 137 * k, sine(440.0, 0.5));
            let mut play = |ending: fn(&mut Remodulator, &mut Vec<u8>)| {
                r.reset();
                let mut out = Vec::with_capacity(r.max_output(track.len()) + 2 * r.max_output(1) + r.max_end());
                let before = ALLOCATIONS.with(Cell::get);
                r.play();
                r.process(&track[..track.len() - fade], &mut out);
                r.pause();
                r.process(&track[track.len() - fade..], &mut out);
                ending(&mut r, &mut out);
                assert_eq!(ALLOCATIONS.with(Cell::get), before);
                // the last millisecond of the track and everything after it, with the pattern behind that
                let mut rest = out.split_off(((track.len() * (to / DSD64) as usize) - to as usize / 8000).min(out.len()));
                rest.resize(rest.len() + to as usize / 8 / 300, SILENCE);
                db(loudest_heard(&samples(&rest), to).0 / HALF)
            };
            quiet = quiet.max(play(|r, out| r.end(out)));
            cut = cut.max(play(|r, out| r.finish(out)));
        }
        assert!(quiet < worst_allowed && quiet < cut - 10.0, "{name} at {to}: {quiet:.1} dB, plainly cut {cut:.1}");
    }
}

#[test]
fn a_stream_after_the_end_is_like_the_first() {
    let track = recording("seven-pair", DSD64, 20_000, sine(3000.0, 0.8));
    let mut r = remodulator(DSD64, 2 * DSD64, 0.0).with_limiter(Box::new(Limiter::new(2 * DSD64, LimiterSettings::MODULATOR)));
    let mut run = || { let mut out = Vec::new(); r.play(); r.process(&track, &mut out); r.end(&mut out); out };
    let first = run();
    assert!(first.len() > 2 * track.len() && first == run());
}
