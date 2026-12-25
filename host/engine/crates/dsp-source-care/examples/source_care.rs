// SPDX-License-Identifier: MIT
//! Try the library on files of raw 64-bit floats (little-endian, channels interleaved).

use dsp_api::Process;
use dsp_source_care::cleanup::CleanupFilter;
use dsp_source_care::clip::Limiting;
use dsp_source_care::declip::{Declip, PeakLift};
use dsp_source_care::dsp::from_db;
use dsp_source_care::edge::EdgeCounter;
use dsp_source_care::edge_repair::EdgeRepair;
use dsp_source_care::loudness::Loudness;
use dsp_source_care::meter::{LevelMeter, Spectrogram, Word};
use dsp_source_care::scan::{Album, Report, Scan};
use std::fs::File;
use std::io::{BufWriter, Error, Read, Write};
use std::time::Instant;

const HELP: &str = "source_care COMMAND RATE CHANNELS ...
  scan RATE CH FILE...                 analyse tracks; several files also give an album line
  incidents RATE CH FILE               time (s), edge (Hz) and level (dBFS) of every incident
  clean FILTER RATE CH IN OUT          run a clean-up filter (names: source_care filters RATE)
  repair RATE CH IN OUT [EDGE_HZ]      remove converter faults at the band edge, where they happen; copies the file
                                       if the scan finds no folding filter, unless an edge is given
  declip-adaptive[-half] RATE CH IN OUT  adaptive recovery (optional fixed half gain)
  declip RATE CH IN OUT                rebuild cut-off peaks (output exceeds full scale)
  lift RATE CH IN OUT CEILING_DB DB    raise limited peaks by DB
  meter RATE CH FILE                   level meters, one line per second
  spectrogram RATE CH FILE OUT         columns of the first channel as raw 32-bit floats, dBFS
  filters RATE                         the clean-up filters at a rate
  taps FILTER RATE OUT                 one filter's taps as raw 64-bit floats";

fn read(path: &str, channels: usize) -> Result<Vec<Vec<f64>>, Error> {
    let mut bytes = Vec::new();
    File::open(path)?.read_to_end(&mut bytes)?;
    let mut out = vec![Vec::with_capacity(bytes.len() / 8 / channels); channels];
    for frame in bytes.chunks_exact(8 * channels) {
        for (o, b) in out.iter_mut().zip(frame.chunks_exact(8)) {
            o.push(f64::from_le_bytes(b.try_into().expect("8 bytes")));
        }
    }
    Ok(out)
}

fn write(path: &str, data: &[Vec<f64>]) -> Result<(), Error> {
    let mut w = BufWriter::new(File::create(path)?);
    for i in 0..data[0].len() {
        for c in data {
            w.write_all(&c[i].to_le_bytes())?;
        }
    }
    w.flush()
}

fn scan(rate: u32, data: &[Vec<f64>]) -> (Report, Loudness) {
    let mut scan = Scan::new(rate, data.len());
    let mut at = 0;
    while at < data[0].len() {
        let to = (at + 65_536).min(data[0].len());
        scan.push(&data.iter().map(|c| &c[at..to]).collect::<Vec<_>>());
        at = to;
    }
    scan.finish()
}

/// Runs a process over each channel in blocks and removes its delay, so that input and output line up.
fn run(data: &mut [Vec<f64>], mut make: impl FnMut() -> Box<dyn Process>) -> f64 {
    let start = Instant::now();
    for c in data.iter_mut() {
        let (mut p, n) = (make(), c.len());
        c.resize(n + p.delay(), 0.0);
        c.chunks_mut(1024).for_each(|b| p.process(b));
        c.drain(..p.delay());
    }
    start.elapsed().as_secs_f64()
}

fn json(r: &Report, file: &str, seconds: f64) -> String {
    let opt = |v: Option<f64>| v.map_or("null".into(), |v| format!("{v:.3}"));
    format!(
        "{{\"file\":\"{file}\",\"frames\":{},\"true_peak_db\":{:.4},\"sample_peak_db\":{:.4},\"rms_db\":{:.3},\"peak_rms_db\":{:.3},\"integrated_lufs\":{},\"range_lu\":{},\
         \"max_momentary_lufs\":{:.3},\"max_short_term_lufs\":{:.3},\"incidents\":{},\"incident_edge_hz\":{},\"needs_apodizing\":{},\"folded_edge_hz\":{},\"top\":\"{:?}\",\"rising_noise\":{},\
         \"clipped_runs\":{},\"clipped_samples\":{},\"limiter_ceiling\":{},\"limiter_excess_db\":{},\"word_bits\":{},\"dc\":{:.3e},\"bad_samples\":{},\"suggested_cleanup\":{},\"gain_to_-18_lufs\":{},\"scan_seconds\":{seconds:.3}}}",
        r.frames, r.true_peak_db, r.sample_peak_db, r.rms_db, r.peak_rms_db, opt(r.integrated_lufs), opt(r.range_lu),
        r.max_momentary_lufs, r.max_short_term_lufs, r.incidents, r.incident_edge_hz, r.needs_apodizing(), opt(r.folded_edge()), r.top, r.rising_noise,
        r.clipped_runs, r.clipped_samples, opt(r.limiting.map(|l| l.ceiling)), opt(r.limiting.map(|l| l.mean_excess_db)),
        r.word_bits.map_or("null".into(), |b| b.to_string()), r.dc, r.bad_samples,
        r.suggested_cleanup().map_or("null".into(), |f| format!("\"{}\"", f.name())), opt(r.gain_db(-18.0, 0.0)),
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match a[..] {
        ["scan", rate, ch, ref files @ ..] if !files.is_empty() => {
            let (rate, ch): (u32, usize) = (rate.parse()?, ch.parse()?);
            let mut album = Album::default();
            for f in files {
                let data = read(f, ch)?;
                let start = Instant::now();
                let (report, loudness) = scan(rate, &data);
                println!("{}", json(&report, f, start.elapsed().as_secs_f64()));
                album.add(&report, &loudness);
            }
            if files.len() > 1 {
                println!("{{\"album\":true,\"true_peak_db\":{:?},\"peak_rms_db\":{:?},\"integrated_lufs\":{:?},\"range_lu\":{:?},\"incidents\":{}}}",
                    album.true_peak_db, album.peak_rms_db, album.integrated_lufs(), album.range_lu(), album.incidents);
            }
        }
        ["incidents", rate, ch, file] => {
            let rate: u32 = rate.parse()?;
            for (i, c) in read(file, ch.parse()?)?.iter().enumerate() {
                EdgeCounter::new(rate).push(c, |s| {
                    if s.start {
                        println!("{i} {:.4} {} {:.1}", s.sample as f64 / rate as f64, s.edge_hz, s.level_db);
                    }
                });
            }
        }
        ["clean", name, rate, ch, input, output] => {
            let (rate, filter) = (rate.parse()?, CleanupFilter::parse(name).ok_or("no such filter")?);
            let mut data = read(input, ch.parse()?)?;
            let fir = filter.fir(rate).ok_or("this filter has nothing to remove at this rate")?;
            let s = run(&mut data, || dsp_convolver::processes(&fir, 1, &Default::default()).expect("a sound filter").remove(0));
            eprintln!("{s:.3} s");
            write(output, &data)?;
        }
        ["repair", rate, ch, input, output, ref edge @ ..] => {
            let rate: u32 = rate.parse()?;
            let mut data = read(input, ch.parse()?)?;
            let edge = match edge.first() {
                Some(e) => Some(e.parse()?),
                None => scan(rate, &data).0.folded_edge(),
            };
            match edge {
                Some(edge) => eprintln!("{:.3} s", run(&mut data, || Box::new(EdgeRepair::new(rate, edge).expect("an edge inside the file")))),
                None => eprintln!("no sign of a filter that folds; copying"),
            }
            write(output, &data)?;
        }
        [name @ ("declip-adaptive" | "declip-adaptive-half"), rate, ch, input, output] => {
            use dsp_source_care::adaptive::AdaptiveDeclip;
            let rate = rate.parse()?;
            let mut data = read(input, ch.parse()?)?;
            let s = run(&mut data, || Box::new(if name == "declip-adaptive-half" {
                AdaptiveDeclip::with_headroom(rate)
            } else {
                AdaptiveDeclip::new(rate)
            }));
            eprintln!("{s:.3} s");
            write(output, &data)?;
        }
        ["declip", rate, ch, input, output] => {
            let rate = rate.parse()?;
            let mut data = read(input, ch.parse()?)?;
            let s = run(&mut data, || Box::new(Declip::new(rate)));
            eprintln!("{s:.3} s");
            write(output, &data)?;
        }
        ["lift", rate, ch, input, output, ceiling, db] => {
            let (rate, what) = (rate.parse()?, Limiting { ceiling: from_db(ceiling.parse()?), mean_excess_db: db.parse()? });
            let mut data = read(input, ch.parse()?)?;
            run(&mut data, || Box::new(PeakLift::new(rate, what)));
            write(output, &data)?;
        }
        ["meter", rate, ch, file] => {
            let rate: u32 = rate.parse()?;
            for (i, c) in read(file, ch.parse()?)?.iter().enumerate() {
                let mut m = LevelMeter::new(rate);
                for (s, second) in c.chunks(rate as usize).enumerate() {
                    m.push(second);
                    println!("{i} {} {:?}", s + 1, m.levels());
                }
            }
        }
        ["spectrogram", rate, ch, file, output] => {
            let data = read(file, ch.parse()?)?;
            let mut s = Spectrogram::new(rate.parse()?, Word::Float64);
            let mut w = BufWriter::new(File::create(output)?);
            let mut result = Ok(());
            s.push(&data[0], |column| {
                for v in column {
                    if result.is_ok() {
                        result = w.write_all(&v.to_le_bytes());
                    }
                }
            });
            result?;
            w.flush()?;
            println!("{} levels a column, a column every {} samples", 2 * s.hop() + 1, s.hop());
        }
        ["filters", rate] => {
            for f in CleanupFilter::ALL {
                match f.fir(rate.parse()?) {
                    Some(fir) => println!("{:16} {:7} taps, centre {:.1}, {:?}", f.name(), fir.taps.len(), fir.centre, fir.phase),
                    None => println!("{:16} nothing to remove at this rate", f.name()),
                }
            }
        }
        ["taps", name, rate, output] => {
            let fir = CleanupFilter::parse(name).ok_or("no such filter")?.fir(rate.parse()?).ok_or("nothing to remove at this rate")?;
            write(output, &[fir.taps])?;
        }
        _ => {
            eprintln!("{HELP}");
            std::process::exit(2);
        }
    }
    Ok(())
}
