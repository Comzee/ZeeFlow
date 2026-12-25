// SPDX-License-Identifier: MIT
//! The figures of docs/dsp/clear.md and docs/dsp/clear-faint.md:  cargo run --release -p dsp-clear --example figures
//! The words themselves, for a check in higher precision:  ... --example figures -- IN.f64 OUT.s32 SOURCE_HZ [FILTER SHAPER]
//! (one channel of raw 64-bit floats at 44.1 to 352.8 kHz in; words at 705.6 or 768 kHz out, 24 bits left-justified in 32).

use dsp_api::{FirDesign, Quantiser, Resampler};
use dsp_clear::{Clear, Clear24, Clear24Even, ClearFaint, ClearHires, shaper::{Deep, Even, noise_gain}};
use dsp_fir_tools::measure::{figures, gain};
use std::time::Instant;

fn resampler(filter: &dyn FirDesign, source_hz: u32, output_hz: u32) -> Box<dyn Resampler> {
    dsp_convolver::resamplers(&filter.design(source_hz, output_hz).unwrap(), 1).unwrap().remove(0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [input, output, source, parts @ ..] = args.as_slice() {
        let filter: &dyn FirDesign = match parts.first().map(String::as_str) {
            None | Some("clear") => &Clear,
            Some("clear-hires") => &ClearHires,
            Some("clear-faint") => &ClearFaint,
            Some(other) => panic!("no filter {other}"),
        };
        let source: u32 = source.parse().expect("a source rate");
        let rate = if source.is_multiple_of(44_100) { 705_600 } else { 768_000 };
        let x: Vec<f64> = std::fs::read(input).unwrap().chunks_exact(8).map(|b| f64::from_le_bytes(b.try_into().unwrap())).collect();
        let (mut run, mut y) = (resampler(filter, source, rate), Vec::new());
        run.process(&x, &mut y);
        run.flush(&mut y);
        let mut words = vec![0; y.len()];
        match parts.get(1).map(String::as_str) {
            None | Some("clear-24") => Clear24::new(rate, 24, 1, 0).unwrap().process(&y, &mut words),
            Some("clear-24-even") => Clear24Even::new(rate, 24, 1, 0).unwrap().process(&y, &mut words),
            Some(other) => panic!("no shaper {other}"),
        }
        std::fs::write(output, words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
        std::fs::write(format!("{output}.f64"), y.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
        return;
    }
    // the filter, the file's rate, and up to where it is to be flat
    let designs: [(&dyn FirDesign, u32, f64); 12] = [
        (&ClearFaint, 44_100, 20e3), (&ClearFaint, 48_000, 20e3), (&ClearFaint, 88_200, 28e3), (&ClearFaint, 96_000, 28e3), (&ClearFaint, 176_400, 28e3), (&ClearFaint, 192_000, 28e3),
        (&Clear, 44_100, 20e3), (&Clear, 48_000, 21.77e3), (&Clear, 88_200, 40e3), (&Clear, 96_000, 43.54e3), (&ClearHires, 88_200, 40e3), (&ClearHires, 192_000, 87.07e3),
    ];
    for (filter, source, flat) in designs {
        let output = if source % 44_100 == 0 { 705_600 } else { 768_000 };
        let started = Instant::now();
        let fir = filter.design(source, output).unwrap();
        let made = started.elapsed();
        println!("{}: {source} -> {output}, made in {made:.0?}: {:.2?}", filter.name(), figures(&fir, source));
        let half = source as f64 / 2.0;
        // crowded towards the edge, where the lobes are highest
        let worst = (0..=300).map(|i| half + (output as f64 / 2.0 - half) * (i as f64 / 300.0).powi(3)).map(|hz| gain(&fir, hz, output as f64)).fold(0.0, f64::max);
        let pass = (0..=100).map(|i| (gain(&fir, flat * i as f64 / 100.0, output as f64) - 1.0).abs()).fold(0.0, f64::max);
        let edge = |least: f64| {
            let (mut lo, mut hi) = (flat, half);
            while hi - lo > 0.01 {
                let mid = 0.5 * (lo + hi);
                if gain(&fir, mid, output as f64) > 10f64.powf(-least / 20.0) { lo = mid } else { hi = mid }
            }
            lo
        };
        println!("  images {:.0} dB at most, off by {:.0} dB at most to {:.0} kHz; -0.001 dB at {:.0} Hz", 20.0 * worst.log10(), 20.0 * pass.log10(), flat / 1e3, edge(0.001));
    }

    println!("noise of clear-24 and clear-24-even against plain triangular dither, dB, at 705.6 kHz");
    for khz in [0.1, 1.0, 3.0, 10.0, 19.0, 20.0, 25.0, 50.0, 100.0, 145.0, 200.0, 300.0, 350.0] {
        print!("  {khz}k: {:.1}/{:.1}", 10.0 * noise_gain::<Deep>(khz / 705.6).log10(), 10.0 * noise_gain::<Even>(khz / 705.6).log10());
    }
    println!();

    for (filter, source, output) in [(&Clear as &dyn FirDesign, 44_100, 176_400), (&Clear, 44_100, 705_600), (&Clear, 96_000, 768_000), (&ClearHires, 96_000, 768_000)] {
        let x: Vec<f64> = (0..source as usize * 4).map(|n| 0.5 * (n as f64 * 0.1).sin()).collect();
        let mut run = resampler(filter, source, output);
        let mut y = Vec::with_capacity(run.max_output(x.len()));
        let best = (0..12).map(|_| {
            y.clear();
            let t = Instant::now();
            run.process(&x, &mut y);
            t.elapsed().as_secs_f64() / y.len() as f64 * 1e9
        });
        println!("{} {source} -> {output}: {:.2} ns per output sample and channel", filter.name(), best.fold(f64::MAX, f64::min));
    }
    let x: Vec<f64> = (0..768_000).map(|n| 0.5 * (n as f64 * 0.0082).sin()).collect();
    let (mut q, mut words) = (Clear24::new(768_000, 24, 1, 0).unwrap(), vec![0; x.len()]);
    let best = (0..20).map(|_| {
        let t = Instant::now();
        q.process(&x, &mut words);
        t.elapsed().as_secs_f64() / x.len() as f64 * 1e9
    });
    println!("clear-24: {:.2} ns per sample and channel", best.fold(f64::MAX, f64::min));
}
