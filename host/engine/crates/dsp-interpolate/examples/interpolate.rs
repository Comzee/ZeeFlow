// SPDX-License-Identifier: MIT
//! `interpolate figures [SOURCE_HZ OUTPUT_HZ]`: the figures of docs/dsp/interpolate.md, measured on what comes out of a click.
//! `interpolate speed [SOURCE_HZ OUTPUT_HZ]`: the share of one core that one channel takes, through the engine's convolver.
//! `interpolate taps NAME SOURCE_HZ OUTPUT_HZ FILE`: a click at 1 s of 3 s, as raw 64-bit floats, for the studies in design/.

use dsp_api::{Fir, Kind, Phase, Registry, Resampler, registry::Convolver};
use dsp_fir_tools::measure::{figures, gain};
use std::{error::Error, sync::Arc, time::Instant};

fn registry() -> Registry {
    let mut registry = Registry::new();
    dsp_interpolate::register(&mut registry, &(Arc::new(dsp_convolver::resamplers) as Convolver));
    registry
}

fn make(name: &str, source: u32, output: u32) -> Option<Box<dyn Resampler>> {
    registry().filter(name).ok()?(source, output, 1)?.pop()
}

/// The answer to a single 1 after `source` zeros, with as much silence after it.
fn click(name: &str, source: u32, output: u32) -> Option<Vec<f64>> {
    let mut channel = make(name, source, output)?;
    let mut input = vec![0.0; 2 * source as usize];
    input[source as usize] = 1.0;
    let mut out = Vec::new();
    channel.process(&input, &mut out);
    channel.flush(&mut out);
    Some(out)
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let names = registry().names(Kind::Filter);
    let rates = |s: &str, o: &str| -> Result<(u32, u32), Box<dyn Error>> { Ok((s.parse()?, o.parse()?)) };
    if let ["taps", name, source, output, file] = args[..] {
        let (source, output) = rates(source, output)?;
        let out = click(name, source, output).ok_or("no such filter, or not for these rates")?;
        std::fs::write(file, out.iter().flat_map(|h| h.to_le_bytes()).collect::<Vec<u8>>())?;
        return Ok(());
    }
    let (source, output) = if let [_, source, output] = args[..] { rates(source, output)? } else { (44_100, 705_600) };
    println!("{source} -> {output} Hz");
    if args.first() == Some(&"speed") {
        for name in names {
            let started = Instant::now();
            let Some(mut channel) = make(&name, source, output) else { continue };
            let made = started.elapsed().as_secs_f64();
            // In blocks of 512, first until the filter is full of music, then for a whole number of transform blocks.
            let input: Vec<f64> = (0..512).map(|n| (n as f64 * 0.1).sin() * 0.5).collect();
            let mut out = Vec::with_capacity(channel.max_output(input.len()));
            let blocks = if name.ends_with("16m") { (1 << 28) / output as usize * source as usize / 512 } else { 10 * source as usize / 512 };
            let mut calls = |blocks: usize| {
                let (mut all, mut longest) = (0.0, 0.0f64);
                for _ in 0..blocks {
                    out.clear();
                    let started = Instant::now();
                    channel.process(&input, &mut out);
                    let took = started.elapsed().as_secs_f64();
                    (all, longest) = (all + took, longest.max(took));
                }
                (all / (blocks * 512) as f64 * source as f64, longest * 1e3)
            };
            calls(blocks / 4);
            let (share, longest) = calls(blocks);
            // Silence at the start is output too: this is what the engine collects before it can work.
            let mut channel = make(&name, source, output).ok_or("made once, but not twice")?;
            let mut wait = 0;
            while { out.clear(); channel.process(&[0.1; 16], &mut out); out.is_empty() } { wait += 16 }
            out.clear();
            let wait = (wait as f64 / source as f64 + channel.delay() / output as f64) * 1e3;
            println!("{name:18} {:6.2} % of a core, {:5.1} ns a sample, longest call {longest:.1} ms, made in {:.1} ms, music comes out after {wait:.1} ms", share * 100.0, share * 1e9 / output as f64, made * 1e3);
        }
        return Ok(());
    }
    println!("| Name | -0.1 dB | -3 dB | -100 dB from | At 20 kHz | At Nyquist | Images of 0-20 kHz | Rings before | Rings after | Overshoot |");
    // The longest reaches over 12 s to each side; its figures are those of -1m at 16 times the output rate.
    for name in names.into_iter().filter(|name| !name.ends_with("16m")) {
        let Some(out) = click(&name, source, output) else { continue };
        let up = output / source;
        // Only the part that is not silence, to the last bit of anything.
        let heard = |h: &f64| h.abs() > 1e-19;
        let start = out.iter().position(heard).unwrap_or(0) / up as usize * up as usize;
        let out = &out[start..=out.iter().rposition(heard).unwrap_or(0)];
        let peak = (0..out.len()).max_by(|&a, &b| out[a].abs().total_cmp(&out[b].abs())).unwrap_or(0);
        let fir = Fir { name: "", up, down: 1, taps: out.to_vec(), centre: peak as f64, phase: Phase::Intermediate };
        let g = figures(&fir, source);
        let level = |hz: f64| 20.0 * gain(&fir, hz, output as f64).max(1e-20).log10();
        let images = (1..=up / 2)
            .flat_map(|k| (-80..=80).map(move |i| k as f64 * source as f64 + i as f64 * 250.0))
            .filter(|hz| *hz <= output as f64 / 2.0)
            .map(level)
            .fold(f64::NEG_INFINITY, f64::max);
        let jump = (0..up as usize)
            .flat_map(|p| fir.taps[p..].iter().step_by(up as usize).scan(0.0, |sum, h| { *sum += h; Some(*sum) }))
            .fold(0.0, f64::max);
        println!(
            "| `{name}` | {:.2} | {:.2} | {:.2} | {:.3} dB | {:.1} dB | {images:.0} dB | {:.2} / {:.2} / {:.2} | {:.2} / {:.2} / {:.2} | {:.0} % |",
            g.edges[0] / 1e3, g.edges[1] / 1e3, g.edges[3] / 1e3, level(20_000.0), level(source as f64 / 2.0),
            g.before[0], g.before[1], g.before[2], g.after[0], g.after[1], g.after[2], (jump - 1.0) * 100.0
        );
    }
    Ok(())
}
