// SPDX-License-Identifier: MIT
//! The figures of the pages long-sinc.md, edge-sinc.md, classic-sinc.md and plateau.md in docs/dsp: what each filter does
//! to the sound, and what it costs when the engine's convolver runs it.
//!   cargo run --release -p dsp-fir-tools --example options -- sound [part of a name]
//!   cargo run --release -p dsp-fir-tools --example options -- cost [part of a name]
use dsp_api::{Fir, Kind, Registry, registry::Convolver};
use dsp_fir_tools::measure::{figures, gain};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static HELD: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        HELD.fetch_add(layout.size(), Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        HELD.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(p, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Loud, dense music pushed into a limiter: noise that falls 3 dB per octave, 12 dB too loud, clipped at full scale.
fn loud(samples: usize) -> Vec<f64> {
    let (mut state, mut b) = (1u64, [0.0f64; 3]);
    let x: Vec<f64> = (0..samples)
        .map(|_| {
            // SOURCE: common | xorshift64; three first-order sections that make noise about 1/f (P. Kellet's filter)
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let white = state as f64 / u64::MAX as f64 * 2.0 - 1.0;
            b[0] = 0.99765 * b[0] + white * 0.0990460;
            b[1] = 0.96300 * b[1] + white * 0.2965164;
            b[2] = 0.57000 * b[2] + white * 1.0526913;
            b[0] + b[1] + b[2] + white * 0.1848
        })
        .collect();
    let rms = (x.iter().map(|v| v * v).sum::<f64>() / samples as f64).sqrt();
    x.iter().map(|v| (v / rms).clamp(-1.0, 1.0)).collect()
}

fn db(v: f64) -> f64 {
    20.0 * v.log10()
}

fn sound(name: &str, fir: &Fir, source: u32, music: &[f64], run: &mut dyn dsp_api::Resampler) {
    let up = fir.up as usize;
    let f = figures(fir, source);
    // The highest point of a step from 0 to full scale, and the highest any full-scale signal can reach.
    let (mut step, mut most) = (0.0f64, 0.0f64);
    for phase in 0..up {
        let (mut sum, mut all) = (0.0, 0.0);
        for h in fir.taps[phase.min(fir.taps.len())..].iter().step_by(up) {
            sum += h;
            all += h.abs();
            step = step.max(sum);
        }
        most = most.max(all);
    }
    let mut out = Vec::with_capacity(run.max_output(music.len()));
    run.process(music, &mut out);
    let peak = out.iter().fold(0.0f64, |a, v| a.max(v.abs()));
    let at_20k = db(gain(fir, 20_000.0, source as f64 * fir.up as f64));
    let at_nyquist = db(gain(fir, source as f64 / 2.0, source as f64 * fir.up as f64));
    let khz = |i: usize| f.edges[i] / 1e3;
    println!(
        "{name:26} {:6.2} {:6.2} {:6.2} {:6.2} | {at_20k:7.2} {at_nyquist:7.1} {:7.1} | {:6.2} {:6.2} {:6.2} | {:6.2} {:6.2} {:6.2} | {:4.1} {:5.1} {:5.1}",
        khz(0), khz(1), khz(3), khz(4), f.lobes, f.before[0], f.before[1], f.before[2], f.after[0], f.after[1], f.after[2],
        (step - 1.0) * 100.0, db(peak), db(most)
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mode, part) = (args.first().map_or("sound", |s| s), args.get(1).map_or("", |s| s));
    let convolver: Convolver = Arc::new(|fir: &Fir, channels| dsp_convolver::resamplers(fir, channels));
    let mut registry = Registry::new();
    dsp_long_sinc::register(&mut registry, &convolver);
    dsp_edge_sinc::register(&mut registry, &convolver);
    dsp_classic_sinc::register(&mut registry, &convolver);
    dsp_plateau::register(&mut registry, &convolver);
    let names = || registry.names(Kind::Filter).into_iter().filter(|n| n.contains(part));

    if mode == "sound" {
        let source = args.get(2).map_or(44_100, |s| s.parse().expect("a source rate"));
        let music = loud(1 << 17);
        println!("{source} -> {}: kHz at -0.1, -3, -100, -240 dB | dB at 20 kHz, at Nyquist, highest lobe | ms of ringing before, above -60, -100, -140 dB | after | step over in %, loud music's peak dB, highest possible dB", source * 16);
        for name in names() {
            // One stage, so the convolver is given the design itself.
            let taken = Arc::new(std::sync::Mutex::new(None));
            let keep = taken.clone();
            let spy: Convolver = Arc::new(move |fir: &Fir, _| {
                keep.lock().unwrap().get_or_insert_with(|| fir.clone());
                dsp_convolver::resamplers(fir, 1)
            });
            let mut other = Registry::new();
            dsp_long_sinc::register(&mut other, &spy);
            dsp_edge_sinc::register(&mut other, &spy);
            dsp_classic_sinc::register(&mut other, &spy);
            dsp_plateau::register(&mut other, &spy);
            let mut run = other.filter(&name).unwrap()(source, source * 16, 1).unwrap();
            let fir = taken.lock().unwrap().take().unwrap();
            sound(&name, &fir, source, &music, &mut *run[0]);
        }
        return;
    }
    println!("each of two channels: ns per output sample | ms to make | MB held | ms of music held back, for each pair of rates; best of several runs");
    let pairs = [(44_100, 176_400), (44_100, 705_600), (44_100, 768_000), (96_000, 768_000), (44_100, 11_289_600)];
    for name in names() {
        print!("{name:26}");
        for (source, output) in pairs {
            let before = HELD.load(Relaxed);
            let begin = Instant::now();
            let Some(mut run) = registry.filter(&name).unwrap()(source, output, 2) else {
                print!(" |       -       -       -       -");
                continue;
            };
            let make = begin.elapsed().as_secs_f64() * 1e3;
            let held = (HELD.load(Relaxed) - before) as f64 / 2e6;
            let block = 1 << 14;
            let input = loud(block);
            let mut out = Vec::with_capacity(2 * run[0].max_output(block));
            // Music that went in and has not come out: half the filter's length, the convolver's block, and for the filters that
            // listen one block of ours (372 ms from 44.1 kHz; the player's are 40 ms).
            let (mut fed, mut given, mut waits) = (0u64, 0u64, 0.0f64);
            let (mut best, start) = (f64::MAX, Instant::now());
            let (mut spent, mut made) = (0.0, 0usize);
            while start.elapsed().as_secs_f64() < 0.4 || best == f64::MAX {
                out.clear();
                let t = Instant::now();
                run.iter_mut().for_each(|r| r.process(&input, &mut out));
                fed += block as u64;
                if out.is_empty() {
                    continue;
                }
                given += out.len() as u64 / 2;
                waits = waits.max(fed as f64 / source as f64 - given as f64 / output as f64);
                (spent, made) = (spent + t.elapsed().as_secs_f64(), made + out.len());
                // Whole blocks of a transform: judge stretches of at least 2 blocks and 5 ms.
                if made >= 4 * block * (output / source) as usize && spent > 5e-3 {
                    best = f64::min(best, spent * 1e9 / made as f64);
                    (spent, made) = (0.0, 0);
                }
            }
            print!(" | {best:7.1} {make:7.1} {held:7.2} {:7.1}", waits * 1e3);
        }
        println!();
    }
}
