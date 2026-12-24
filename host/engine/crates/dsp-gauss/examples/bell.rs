// SPDX-License-Identifier: MIT
//! Tries the filters on files of raw 64-bit floats (native byte order, interleaved).
//!
//! ```text
//! cargo run --release --example bell -- list
//! cargo run --release --example bell -- taps NAME SOURCE_HZ OUTPUT_HZ FILE [chain]
//! cargo run --release --example bell -- run NAME SOURCE_HZ OUTPUT_HZ CHANNELS IN OUT
//! cargo run --release --example bell -- survey SOURCE_HZ IN      (one channel: where would `bell-clean` cut?)
//! ```
//! `run` reads and writes as it goes, so files may be longer than memory.

use dsp_api::{FirDesign, Resampler};
use dsp_gauss::{FILTERS, Follow, Survey, find, polyphase::Polyphase};
use std::error::Error;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};

const NOT_OFFERED: &str = "this filter does not offer that rate pair";

fn write(file: &mut impl Write, mut data: impl Iterator<Item = f64>) -> std::io::Result<()> {
    data.try_for_each(|x| file.write_all(&x.to_ne_bytes()))
}

/// The next `count` numbers, or what is left.
fn read(file: &mut impl Read, count: usize) -> std::io::Result<Vec<f64>> {
    let mut bytes = Vec::new();
    file.take(8 * count as u64).read_to_end(&mut bytes)?;
    Ok(bytes.chunks_exact(8).map(|b| f64::from_ne_bytes(b.try_into().expect("eight bytes"))).collect())
}

enum Converter {
    Fixed(Vec<Polyphase>),
    Following(Box<Follow>),
}

fn run(name: &str, source: u32, output: u32, channels: usize, from: &str, to: &str) -> Result<(), Box<dyn Error>> {
    let mut converter = if name == "bell-clean-follow" {
        Converter::Following(Box::new(Follow::new(source, output, channels).ok_or(NOT_OFFERED)?))
    } else {
        let fir = find(name).ok_or("no such filter")?.design(source, output).ok_or(NOT_OFFERED)?;
        Converter::Fixed((0..channels).map(|_| Polyphase::new(&fir)).collect())
    };
    let (mut from, mut to) = (BufReader::new(File::open(from)?), BufWriter::new(File::create(to)?));
    let mut out = vec![Vec::new(); channels];
    let (mut done, mut second) = (0, 0);
    loop {
        // Tenths of a second, so that the cut can be shown once a second.
        let data = read(&mut from, (source as usize).div_ceil(10) * channels)?;
        let split: Vec<Vec<f64>> = (0..channels).map(|c| data.iter().skip(c).step_by(channels).copied().collect()).collect();
        let end = data.is_empty();
        match &mut converter {
            Converter::Fixed(all) => {
                for ((c, x), y) in all.iter_mut().zip(&split).zip(&mut out) {
                    if end { c.flush(y) } else { c.process(x, y) }
                }
            }
            Converter::Following(all) if end => all.flush(&mut out),
            Converter::Following(all) => {
                all.process(&split.iter().map(Vec::as_slice).collect::<Vec<_>>(), &mut out);
                done += split[0].len();
                if done / source as usize > second {
                    second += 1;
                    println!("{second:4} s  cut {:.4} of Nyquist, {:.0} Hz", all.cut(), all.cut() * source as f64 / 2.0);
                }
            }
        }
        let frames = out.iter().map(Vec::len).min().unwrap_or(0);
        write(&mut to, (0..frames).flat_map(|i| out.iter().map(move |c| c[i])))?;
        out.iter_mut().for_each(Vec::clear);
        if end {
            break;
        }
    }
    let delay = match &converter {
        Converter::Fixed(all) => all.first().map_or(0.0, |c| c.delay()),
        Converter::Following(all) => all.delay(),
    };
    println!("delay {delay} output samples");
    Ok(to.flush()?)
}

fn taps(name: &str, source: u32, output: u32, path: &str, chain: bool) -> Result<(), Box<dyn Error>> {
    let filter = find(name).ok_or("no such filter")?;
    let firs = if chain { filter.chain(source, output) } else { filter.design(source, output).map(|f| vec![f]) };
    for (i, fir) in firs.ok_or(NOT_OFFERED)?.iter().enumerate() {
        let path = if i == 0 { path.to_string() } else { format!("{path}.{i}") };
        let mut file = BufWriter::new(File::create(path)?);
        write(&mut file, fir.taps.iter().copied())?;
        file.flush()?;
        println!("{} up {} down {} taps {} centre {} {:?}", fir.name, fir.up, fir.down, fir.taps.len(), fir.centre, fir.phase);
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["list"] => {
            for f in &FILTERS {
                let (base, hires) = (f.base.cut_nyquists(), f.hires.cut_nyquists());
                println!(
                    "{:20} {:?}, cut {base:.4} (hi-res {hires:.4}) Nyquist, sigma {:.2} ({:.2}) samples, minimum-phase share {}",
                    f.name, f.rates, f.base.sigma, f.hires.sigma, f.minimum
                );
            }
            Ok(())
        }
        ["taps", name, source, output, path] => taps(name, source.parse()?, output.parse()?, path, false),
        ["taps", name, source, output, path, "chain"] => taps(name, source.parse()?, output.parse()?, path, true),
        ["run", name, source, output, channels, from, to] => {
            run(name, source.parse()?, output.parse()?, channels.parse::<usize>()?.max(1), from, to)
        }
        ["survey", source, from] => {
            let (mut file, mut survey) = (BufReader::new(File::open(from)?), Survey::default());
            loop {
                let x = read(&mut file, 65_536)?;
                if x.is_empty() {
                    break;
                }
                survey.observe(&x);
            }
            println!("strength {:.2}, cut {:.4} of Nyquist", survey.strength(), survey.filter().bell(source.parse()?).cut_nyquists());
            Ok(())
        }
        _ => Err("list | taps NAME SOURCE OUTPUT FILE [chain] | run NAME SOURCE OUTPUT CHANNELS IN OUT | survey SOURCE IN".into()),
    }
}
