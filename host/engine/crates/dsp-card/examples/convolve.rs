// SPDX-License-Identifier: MIT
//! Filters a file: raw 64-bit floats in, raw 64-bit floats out (little-endian, one channel).
//!
//! convolve INPUT TAPS OUTPUT [--up U] [--down D] [--second TAPS2 --up2 U2] [--rate HZ] [--block N] [--blocks-per-cycle N]
//!          [--where processor | card | card:NUMBER] [--memory-limit MB]
//! convolve --list                     the cards of this computer
//!
//! TAPS is a file of raw 64-bit floats too. For a rate change its values should sum to U.

use dsp_api::{Fir, Phase, Resampler};
use dsp_card::{cards, layout::Cut, Offload, Place, Placement, Settings, Which, Work};
use std::{error::Error, fs, process::ExitCode, time::Instant};

fn read(path: &str) -> Result<Vec<f64>, Box<dyn Error>> {
    let bytes = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if bytes.len() % 8 != 0 { return Err(format!("{path}: not a whole number of 64-bit values").into()); }
    Ok(bytes.chunks_exact(8).map(|b| f64::from_le_bytes(b.try_into().unwrap())).collect())
}

fn run() -> Result<(), Box<dyn Error>> {
    let (mut files, mut options) = (Vec::new(), std::collections::HashMap::new());
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.strip_prefix("--") {
            Some("list") => { for c in cards()? { println!("{}: {}, {} of {} MB free", c.number, c.name, c.memory_free >> 20, c.memory_total >> 20); } return Ok(()); }
            Some(name) => { options.insert(name.to_string(), args.next().ok_or(format!("--{name} needs a value"))?); }
            None => files.push(a),
        }
    }
    let [input, taps, output] = &files[..] else { return Err("give INPUT, TAPS and OUTPUT; see the top of examples/convolve.rs".into()) };
    let number = |name: &str, default: usize| options.get(name).map_or(Ok(default), |v| v.parse::<usize>().map_err(|_| format!("--{name}: {v} is not a number")));
    let place = match options.get("where").map(String::as_str) {
        None | Some("card") => Place::Card(Which::Best),
        Some("processor") => Place::Processor,
        Some(w) => Place::Card(Which::Number(w.strip_prefix("card:").ok_or("--where: processor, card or card:NUMBER")?.parse()?)),
    };
    let fir = |path: &str, up: usize, down: usize| -> Result<Fir, Box<dyn Error>> {
        Ok(Fir { name: "file", up: up as u32, down: down as u32, taps: read(path)?, centre: 0.0, phase: Phase::Linear })
    };
    let first = fir(taps, number("up", 1)?, number("down", 1)?)?;
    let second = options.get("second").map(|p| fir(p, number("up2", 1)?, 1)).transpose()?;
    let firs: Vec<&Fir> = std::iter::once(&first).chain(&second).collect();
    let mut settings = Settings::new(number("rate", 44_100)? as u32);
    settings.cut = Cut { block: options.contains_key("block").then_some(number("block", 0)?), blocks_per_cycle: number("blocks-per-cycle", 1)?, ..Cut::default() };
    let memory_limit = options.contains_key("memory-limit").then_some(number("memory-limit", 0)? as u64).map_or(u64::MAX, |mb| mb << 20);

    let x = read(input)?;
    let offload = Offload::new(Placement { filters: place, convolutions: place, memory_limit });
    let mut open = offload.open(Work::Filter, &firs, 1, settings);
    let channel = &mut open.channels[0];
    eprintln!("{}; blocks of {} samples, {} partitions, {} blocks per cycle; {} source samples held back", open.outcome, open.layouts[0].block, open.layouts[0].parts, open.layouts[0].blocks_per_cycle, channel.lag());
    let (start, mut y) = (Instant::now(), Vec::new());
    channel.process(&x, &mut y);
    channel.flush(&mut y);
    let time = start.elapsed().as_secs_f64();
    fs::write(output, y.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()).map_err(|e| format!("{output}: {e}"))?;
    let c = channel.counts();
    eprintln!("{} samples in, {} out, {:.1} x real time; cycles: {} card, {} processor ({} late); {} bad input samples replaced",
        x.len(), y.len(), x.len() as f64 / settings.source_hz.unwrap_or(44_100) as f64 / time, c.card, c.processor, c.late, c.repaired);
    Ok(())
}

fn main() -> ExitCode {
    match run() { Ok(()) => ExitCode::SUCCESS, Err(e) => { eprintln!("{e}"); ExitCode::FAILURE } }
}
