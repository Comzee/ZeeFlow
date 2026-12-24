// SPDX-License-Identifier: MIT
//! Reduces raw interleaved 64-bit floats (little-endian, full scale +-1) to words, left-justified in signed 32-bit integers.

use dsp_dither::{design::Noise, quantiser, Mode};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::{env, fs::File, process::ExitCode};

const HELP: &str = "\
cargo run --release --example requantise -- IN.f64 OUT.s32 [options]     raw little-endian 64-bit floats in, left-justified 32-bit words out
  --mode NAME      any name of docs/dsp/dither.md                               (default triangular)
  --rate HZ        output rate, for the shapers                                     (default 705600)
  --bits N         word length, 16 to 32: the bits the DAC is linear to             (default 24)
  --channels N     interleaved channels                                             (default 2)
  --seed N         of the dither                                                    (default 0)
  --gain DB        applied first                                                    (default 0)
    ... --table [--bits N]           noise in 0 to 20 kHz of every mode at every rate";

const RATES: [u32; 12] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000, 705_600, 768_000, 1_411_200, 1_536_000];

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let (mut mode, mut rate, mut bits, mut channels, mut seed, mut gain) = (Mode::Tri, 705_600u32, 24u32, 2usize, 0u64, 0.0f64);
    let (mut files, mut table) = (Vec::new(), false);
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--mode" => mode = value().and_then(|v| Mode::from_name(&v).ok_or(format!("unknown mode {v}")))?,
            "--rate" => rate = number(&value()?)?,
            "--bits" => bits = number(&value()?)?,
            "--channels" => channels = number(&value()?)?,
            "--seed" => seed = number(&value()?)?,
            "--gain" => gain = number(&value()?)?,
            "--table" => table = true,
            _ if arg.starts_with("--") => return Err(HELP.into()),
            _ => files.push(arg),
        }
    }
    if table {
        return print_table(bits);
    }
    let [input, output] = files.as_slice() else { return Err(HELP.into()) };
    if channels == 0 {
        return Err("--channels must be at least 1".into());
    }
    let mut voices = (0..channels as u32)
        .map(|c| quantiser(mode, rate, bits, seed, c))
        .collect::<Option<Vec<_>>>()
        .ok_or("--bits must be 16 to 32, and the mode must be offered at this --rate")?;
    let gain = 10f64.powf(gain / 20.0);
    let failed = |name: &str| { let name = name.to_string(); move |e: io::Error| format!("{name}: {e}") };
    let mut reader = BufReader::new(File::open(input).map_err(failed(input))?);
    let mut writer = BufWriter::new(File::create(output).map_err(failed(output))?);

    const FRAMES: usize = 4096;
    let mut bytes = vec![0u8; FRAMES * channels * 8];
    let mut samples = vec![vec![0.0; FRAMES]; channels];
    let mut words = vec![vec![0i32; FRAMES]; channels];
    loop {
        let filled = fill(&mut reader, &mut bytes).map_err(failed(input))?;
        if filled % (channels * 8) != 0 {
            return Err(format!("{input}: the last frame is incomplete"));
        }
        let frames = filled / (channels * 8);
        for (i, b) in bytes[..filled].chunks_exact(8).enumerate() {
            samples[i % channels][i / channels] = f64::from_le_bytes(b.try_into().unwrap()) * gain;
        }
        for ((voice, x), y) in voices.iter_mut().zip(&samples).zip(&mut words) {
            voice.process(&x[..frames], &mut y[..frames]);
        }
        for frame in 0..frames {
            for channel in &words {
                writer.write_all(&channel[frame].to_le_bytes()).map_err(failed(output))?;
            }
        }
        if frames < FRAMES {
            return writer.flush().map_err(failed(output));
        }
    }
}

fn number<T: std::str::FromStr>(text: &str) -> Result<T, String> {
    text.parse().map_err(|_| format!("not a valid number: {text}"))
}

/// Reads until the buffer is full or the input ends.
fn fill(reader: &mut impl Read, buffer: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buffer.len() {
        match reader.read(&mut buffer[filled..])? {
            0 => break,
            n => filled += n,
        }
    }
    Ok(filled)
}

fn print_table(bits: u32) -> Result<(), String> {
    if !(16..=32).contains(&bits) {
        return Err("--bits must be 16 to 32".into());
    }
    println!("Noise in 0 to 20 kHz, dB re a full-scale sine, {bits}-bit words (6.02 dB less for each further bit)");
    print!("{:>8}", "kHz");
    Mode::ALL.iter().for_each(|m| print!(" {:>9.9}", m.name()));
    println!();
    for rate in RATES {
        print!("{:>8}", rate as f64 / 1000.0);
        for m in Mode::ALL {
            if rate < m.lowest_rate() { print!("{:>10}", "-") } else { print!("{:>10.1}", Noise::new(m, rate).in_band(bits)) }
        }
        println!();
    }
    Ok(())
}
