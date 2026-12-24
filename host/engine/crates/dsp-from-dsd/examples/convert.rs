// SPDX-License-Identifier: MIT
//! A DSF or DSDIFF file to raw 64-bit floats, channels interleaved, 0 dB SACD at full scale less 3 dB:
//! `cargo run --release --example convert -- music.dsf music.f64 [output rate] [conversion] [noise filter]`

use dsp_api::Resampler;
use dsp_from_dsd::recipes::{conversion, noise_filter};
use dsp_from_dsd::{DsdToPcm, Settings, files::DsdFile};
use std::fs::File;
use std::io::{BufReader, BufWriter, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, output, rest @ ..] = &args[..] else { return Err("convert IN OUT [output rate] [conversion] [noise filter]".into()) };
    let mut file = DsdFile::open(BufReader::new(File::open(input)?))?;
    let mut settings = Settings::recommended(file.dsd_hz);
    if let Some(hz) = rest.first() { settings.output_hz = Some(hz.parse()?) }
    if let Some(name) = rest.get(1) { settings.conversion = Some(conversion(name).ok_or("no such conversion")?) }
    if let Some(name) = rest.get(2) { settings.noise = Some(noise_filter(name).ok_or("no such noise filter")?) }
    let first = DsdToPcm::new(&settings).ok_or("these rates cannot be served")?;
    let mut converters: Vec<_> = (0..file.channels).map(|_| first.clone()).collect();
    let (mut bits, mut pcm) = (vec![vec![]; file.channels], vec![vec![]; file.channels]);
    let mut out = BufWriter::new(File::create(output)?);
    loop {
        bits.iter_mut().for_each(Vec::clear);
        let more = file.read(&mut bits)? > 0;
        for ((c, b), p) in converters.iter_mut().zip(&bits).zip(&mut pcm) {
            p.clear();
            if more { c.process(b, p) } else { c.flush(p) }
        }
        for i in 0..pcm[0].len() {
            for p in &pcm { out.write_all(&(p[i] * std::f64::consts::SQRT_2).to_le_bytes())? }
        }
        if !more { break }
    }
    println!("{} channels, {} Hz", file.channels, settings.output_hz.unwrap_or(file.dsd_hz / 16));
    Ok(out.flush()?)
}
