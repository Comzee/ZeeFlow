// SPDX-License-Identifier: MIT
//! `clear-faint`: first that nothing makes it loud, then its figures, then the moments of change.
use dsp_api::{FirDesign, Kind, Registry, Resampler};
use dsp_clear::{Clear, ClearFaint};
use dsp_fir_tools::measure::{figures, gain};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

/// Counts what this thread allocates.
struct Counting;
thread_local!(static COUNT: Cell<usize> = const { Cell::new(0) });
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = COUNT.try_with(|c| c.set(c.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// As the player gets it: by name, with the player's convolver.
fn player(source: u32, output: u32) -> Box<dyn Resampler> {
    let mut r = Registry::new();
    dsp_clear::register(&mut r, &(Arc::new(dsp_convolver::resamplers) as dsp_api::registry::Convolver));
    assert!(r.about(Kind::Filter, "clear-faint").unwrap().offers.as_ref().unwrap()(source, output));
    r.filter("clear-faint").unwrap()(source, output, 1).unwrap().remove(0)
}

fn run(f: &mut dyn Resampler, x: &[f64], block: usize) -> Vec<f64> {
    let mut y = Vec::new();
    for x in x.chunks(block) {
        let (before, room) = (y.len(), f.max_output(x.len()));
        f.process(x, &mut y);
        assert!(y.len() - before <= room, "{} samples came, {room} promised", y.len() - before);
    }
    f.flush(&mut y);
    y
}

fn noise(n: usize, seed: u64) -> Vec<f64> {
    let mut s = seed;
    (0..n).map(|_| { s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407); (s >> 11) as f64 / (1u64 << 52) as f64 - 1.0 }).collect()
}

const RATES: [(u32, u32); 6] = [(44_100, 705_600), (48_000, 768_000), (88_200, 705_600), (96_000, 768_000), (176_400, 705_600), (192_000, 768_000)];

/// The worst any samples within +-1 can do is the sum of the sizes of the taps that meet them.
#[test]
fn no_input_makes_it_loud() {
    for (source, output) in RATES {
        let fir = ClearFaint.design(source, output).unwrap();
        let up = fir.up as usize;
        let most = (0..up).map(|p| fir.taps[p..].iter().step_by(up).map(|t| t.abs()).sum::<f64>()).fold(0.0, f64::max);
        println!("{source}: at most {:+.2} dB", 20.0 * most.log10());
        assert!(20.0 * most.log10() < 9.1, "{source}: {most}");
        // Broken samples count as silence: nothing comes out louder than the worst from good ones, and it is over when they are.
        let mut x = noise(60_000, 5);
        for (i, v) in x[10_000..30_000].iter_mut().enumerate() {
            *v = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, 5e-324, *v][i % 7];
        }
        let y = run(&mut *player(source, output), &x, 1764);
        assert!(y.iter().all(|v| v.is_finite() && v.abs() <= most + 1e-9), "{source}");
        x[..30_000].fill(0.0);
        let clean = run(&mut *player(source, output), &x, 1764);
        let after = (30_000 + 2 * fir.taps.len() / up) * up;
        assert!(y[after..].iter().zip(&clean[after..]).all(|(a, b)| (a - b).abs() < 1e-12), "{source}: broken samples left something behind");
    }
}

#[test]
fn it_has_the_figures_of_its_page() {
    // source; within 0.001 dB up to; -0.1, -3, -100 dB at; ringing above -60, -100, -140 dB; closed at
    let table = [
        (44_100u32, 20_000.0, [20_180.0, 20_745.0, 21_884.0], [0.82, 2.45, 3.45], 22_050.0),
        (48_000, 20_000.0, [20_434.0, 21_581.0, 23_670.0], [0.61, 1.30, 1.70], 24_000.0),
        (88_200, 28_400.0, [30_639.0, 33_943.0, 42_316.0], [0.17, 0.25, 0.31], 44_100.0),
        (96_000, 28_400.0, [30_639.0, 33_943.0, 42_316.0], [0.17, 0.25, 0.31], 44_100.0),
        (176_400, 33_300.0, [39_820.0, 49_682.0, 74_554.0], [0.05, 0.08, 0.10], 80_000.0),
        (192_000, 33_300.0, [39_820.0, 49_682.0, 74_554.0], [0.05, 0.08, 0.10], 80_000.0),
        (352_800, 33_300.0, [39_820.0, 49_682.0, 74_554.0], [0.05, 0.08, 0.10], 80_000.0),
    ];
    for (source, flat, edges, rings, closed) in table {
        let output = if source % 44_100 == 0 { 705_600 } else { 768_000 };
        let (fir, hz) = (ClearFaint.design(source, output).unwrap(), output as f64);
        let f = figures(&fir, source);
        println!("{source}: {f:.2?}");
        for (got, want) in [f.edges[0], f.edges[1], f.edges[3]].into_iter().zip(edges) {
            assert!((got - want).abs() < 3e-4 * want, "{source}: {got} Hz, not {want}");
        }
        for (got, want) in f.before.into_iter().zip(rings) {
            assert!(got < want + 0.02, "{source}: rings {got} ms, not {want}");
        }
        assert!(f.before.iter().zip(f.after).all(|(a, b)| (a - b).abs() < 1e-9), "{source}: both sides alike");
        // On a grid nobody designed on: 137 Hz apart, and crowded at the edge.
        let level = |x: f64| gain(&fir, x, hz);
        let off = (0..).map(|i| 3.0 + 137.0 * i as f64).take_while(|x| *x < flat).map(|x| (20.0 * level(x).log10()).abs()).fold(0.0, f64::max);
        let top = (0..=300).map(|i| level(flat + (closed - flat) * i as f64 / 300.0)).fold(0.0, f64::max);
        let left = (0..=300).map(|i| level(closed + (hz / 2.0 - closed) * (i as f64 / 300.0).powi(3))).fold(0.0, f64::max);
        println!("  off by {off:.6} dB to {flat} Hz, top {:+.6} dB, from {closed} Hz on {:.0} dB", 20.0 * top.log10(), 20.0 * left.log10());
        assert!(off < 0.00101 && 20.0 * top.log10() < 0.00101 && 20.0 * left.log10() < -290.0);
        // and far below the edge it is exact
        assert!((1..=40).all(|i| (level(443.0 * i as f64) - 1.0).abs() < 3e-15), "{source}");
    }
}

#[test]
fn it_rings_shorter_than_clear_at_every_rate_and_depth() {
    for (source, output) in RATES {
        let (a, b) = (figures(&ClearFaint.design(source, output).unwrap(), source), figures(&Clear.design(source, output).unwrap(), source));
        assert!(a.before.iter().zip(b.before).all(|(a, b)| *a < 0.85 * b), "{source}: {:?} against {:?}", a.before, b.before);
        assert!(a.delay_ms < 0.61 * b.delay_ms);
    }
}

/// What the host has taken in and not yet given back, with blocks of 40 ms: a track starts that much later.
#[test]
fn it_answers_soon() {
    for (source, output, most_ms) in [(44_100u32, 352_800u32, 51.0), (44_100, 705_600, 51.0), (88_200, 705_600, 9.0)] {
        let (mut f, mut y, mut held) = (player(source, output), Vec::new(), 0.0f64);
        for (i, x) in noise(source as usize, 7).chunks(source as usize / 25).enumerate() {
            f.process(x, &mut y);
            held = held.max((i + 1) as f64 * 40.0 - y.len() as f64 / output as f64 * 1e3);
        }
        assert!(held < most_ms, "{source} -> {output}: holds back {held:.1} ms");
    }
}

/// Rates between the four it is drawn for: always flat to 20 kHz where the file holds that, and closed at half the lower rate.
#[test]
fn any_two_rates() {
    for (source, output) in [(32_000u32, 768_000u32), (44_056, 705_600), (50_000, 400_000), (64_000, 768_000), (44_100, 48_000), (44_100, 768_000), (48_000, 705_600), (88_200, 96_000), (192_000, 44_100), (96_000, 48_000), (176_400, 88_200), (705_600, 176_400)] {
        let chain = dsp_fir_tools::stages::stages(&ClearFaint, source, output).unwrap();
        let steep = chain.iter().find(|f| f.name == "clear-faint").unwrap();
        let low = source.min(output) as f64;
        let table = low * steep.up.max(steep.down) as f64;
        // the taps add up to `up`; on the way down the table runs at the higher rate all the same
        let level = |x: f64| 20.0 * gain(steep, x, table).log10();
        let flat = 20_000f64.min(20_000.0 / 44_100.0 * low);
        let off = (0..40).map(|i| level(flat * i as f64 / 39.0).abs()).fold(0.0, f64::max);
        let left = (0..60).map(|i| level(low / 2.0 + (table / 2.0 - low / 2.0) * (i as f64 / 59.0).powi(3))).fold(-400.0, f64::max);
        println!("{source} -> {output}: off {off:.6} dB, left {left:.0} dB");
        assert!(off < 0.00101 && left < -280.0);
    }
    assert_eq!(ClearFaint.design(44_100, 44_100).unwrap().taps, [1.0]);
    assert!(ClearFaint.design(0, 44_100).is_none() && ClearFaint.design(44_100, 0).is_none());
}

/// First and last sample, a reset in the middle, any size of block, two stages or one: the same as one long sum.
#[test]
fn the_moments_of_change() {
    for (source, output) in [(44_100u32, 705_600u32), (44_100, 768_000), (96_000, 768_000), (192_000, 48_000)] {
        // loud at both ends, so that a tail cut off would show
        let x: Vec<f64> = noise(9_001, 11).iter().map(|v| v.signum()).collect();
        let mut f = player(source, output);
        let whole = run(&mut *f, &x, x.len());
        assert_eq!(whole.len() as u64, (x.len() as u64 * output as u64).div_ceil(source as u64), "{source} -> {output}");
        for block in [1, 77, 4096] {
            assert!(run(&mut *f, &x, block) == whole, "{source} -> {output}, blocks of {block}");
        }
        // Between two silences it is the same stream: nothing is lost at the ends.
        let pad = 5 * source as usize / 25;
        let mut long = vec![0.0; pad];
        long.extend(&x);
        long.resize(2 * pad + x.len(), 0.0);
        let long = run(&mut *f, &long, 999);
        let at = (pad as u64 * output as u64 / source as u64) as usize;
        let far = whole.iter().zip(&long[at..]).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        assert!(far < 1e-11, "{source} -> {output}: the ends are off by {far:e}");
        // A seek: half a track, reset, another.
        let mut lost = Vec::new();
        f.process(&noise(5_000, 3), &mut lost);
        f.reset();
        assert!(run(&mut *f, &x, 500) == whole, "{source} -> {output}: something of the old track is left");
        // Silence after loud is silence.
        let mut end = x.clone();
        end.resize(x.len() + source as usize / 5, 0.0);
        let end = run(&mut *f, &end, 1000);
        assert!(end[end.len() - output as usize / 50..].iter().all(|v| v.abs() < 1e-14));
    }
}

#[test]
fn the_audio_path_never_allocates() {
    for (source, output) in [(44_100u32, 705_600u32), (44_100, 768_000), (192_000, 768_000)] {
        let (x, mut f) = (noise(1_764, 9), player(source, output));
        let mut y = Vec::with_capacity(f.max_output(x.len()) * 2);
        f.process(&x, &mut y);
        let before = COUNT.with(Cell::get);
        for n in [1_764, 1, 640, 1_764, 13] {
            y.clear();
            f.process(&x[..n], &mut y);
        }
        f.reset();
        y.clear();
        f.process(&x, &mut y);
        assert_eq!(COUNT.with(Cell::get), before, "{source} -> {output}");
    }
}
