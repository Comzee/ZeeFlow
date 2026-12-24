// SPDX-License-Identifier: MIT
//! `short figures [SOURCE_HZ OUTPUT_HZ]`: the measured figures of every filter, as the table of docs/dsp/short.md.
//! `short speed [SOURCE_HZ OUTPUT_HZ]`: the share of one core that one channel takes, through the engine's convolver.
//! `short taps NAME SOURCE_HZ OUTPUT_HZ FILE`: writes one design as raw 64-bit floats, for the studies in design/.

use dsp_api::{Fir, Kind, Registry, registry::Convolver};
use dsp_fir_tools::measure::{figures, gain};
use std::{error::Error, sync::Arc, time::Instant};

/// Over all output phases: the peak of a jump from 0 to 1, and the peak for the worst input within +-1.
fn peaks(fir: &Fir) -> (f64, f64) {
    let (mut jump, mut worst) = (0.0f64, 0.0f64);
    for phase in 0..fir.up as usize {
        let (mut sum, mut all) = (0.0, 0.0);
        for h in fir.taps[phase..].iter().step_by(fir.up as usize) {
            sum += h;
            all += h.abs();
            jump = jump.max(sum);
        }
        worst = worst.max(all);
    }
    (jump, worst)
}

fn speed(source: u32, output: u32) {
    let mut registry = Registry::new();
    dsp_short::register(&mut registry, &(Arc::new(dsp_convolver::resamplers) as Convolver));
    let input: Vec<f64> = (0..source / 2).map(|n| (n as f64 * 0.1).sin() * 0.5).collect();
    for name in registry.names(Kind::Filter) {
        let started = Instant::now();
        let Some(mut channel) = registry.filter(&name).ok().and_then(|make| make(source, output, 1)) else { continue };
        let made = started.elapsed().as_secs_f64();
        let mut out = Vec::with_capacity(channel[0].max_output(input.len()));
        let mut once = |_| {
            out.clear();
            let started = Instant::now();
            channel[0].process(&input, &mut out);
            started.elapsed().as_secs_f64()
        };
        let best = (0..7).map(&mut once).fold(f64::MAX, f64::min);
        println!("{name:22} {:6.2} % of a core, made in {:.1} ms", best / 0.5 * 100.0, made * 1e3);
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (source, output) = match args[..] {
        ["taps", name, source, output, file] => {
            let design = dsp_short::all().into_iter().find(|d| d.name() == name).ok_or("no such filter")?;
            let fir = design.design(source.parse()?, output.parse()?).ok_or("this filter does not offer that rate pair")?;
            std::fs::write(file, fir.taps.iter().flat_map(|h| h.to_le_bytes()).collect::<Vec<u8>>())?;
            println!("up {} down {} taps {} centre {}", fir.up, fir.down, fir.taps.len(), fir.centre);
            return Ok(());
        }
        ["speed"] => {
            speed(44_100, 705_600);
            return Ok(());
        }
        ["speed", source, output] => {
            speed(source.parse()?, output.parse()?);
            return Ok(());
        }
        ["figures", source, output] => (source.parse()?, output.parse()?),
        _ => (44_100, 705_600),
    };
    println!("{source} -> {output} Hz. Frequencies in kHz, ringing in ms above -60 / -100 dB\n");
    println!("| Name | -0.1 dB | -3 dB | -100 dB from | At 20 kHz | At Nyquist | Images of 0-20 kHz | Rings before | Rings after | Overshoot | Worst peak | Taps per output |");
    println!("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");
    for design in dsp_short::all() {
        let Some(fir) = design.design(source, output) else { continue };
        let g = figures(&fir, source);
        let table_hz = source as f64 * fir.up as f64;
        let level = |hz: f64| 20.0 * gain(&fir, hz, table_hz).max(1e-20).log10();
        // Images of the audible band lie within 20 kHz of every multiple of the source rate.
        let images = (1..=fir.up / 2)
            .flat_map(|k| (-800..=800).map(move |i| k as f64 * source as f64 + i as f64 * 25.0))
            .filter(|hz| *hz <= table_hz / 2.0)
            .map(level)
            .fold(f64::NEG_INFINITY, f64::max);
        let (jump, worst) = peaks(&fir);
        println!(
            "| `{}` | {:.2} | {:.2} | {:.2} | {:.2} dB | {:.1} dB | {images:.0} dB | {:.2} / {:.2} | {:.2} / {:.2} | {:.0} % | +{:.1} dB | {} |",
            fir.name, g.edges[0] / 1e3, g.edges[1] / 1e3, g.edges[3] / 1e3, level(20_000.0), level(source as f64 / 2.0),
            g.before[0], g.before[1], g.after[0], g.after[1], (jump - 1.0) * 100.0, 20.0 * worst.log10(), fir.taps.len().div_ceil(fir.up as usize)
        );
    }
    Ok(())
}
