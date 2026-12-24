// SPDX-License-Identifier: MIT
//! Runs a FIR filter over files of raw 64-bit floats (little-endian), for trying things out.

#[path = "../tests/suite/stand_in.rs"]
mod stand_in;

use dsp_api::{Fir, Phase, Resampler};
use dsp_fast_fir::measure::{choose, Limits, Speed};
use dsp_fast_fir::num::{Dd, Real};
use dsp_fast_fir::plan::Plan;
use dsp_fast_fir::stream::FastFir;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};

const HELP: &str = "run sinc UP DOWN TAPS OUT.f64            write a stand-in filter to try
run choose TAPS.f64 UP DOWN [option]     print the plan that suits this machine
run run TAPS.f64 UP DOWN IN.f64 OUT.f64 [option]

options:
  plan=PLAN      direct, save:TRANSFORM:BLOCK:BLOCKS, add:TRANSFORM:BLOCK:BLOCKS, graded-save:BLOCK:GROWTH,
                 graded-add:BLOCK:GROWTH; default: chosen by measuring
  wait=SECONDS   longest wait allowed when the plan is chosen (default 1)
  rate=HZ        input rate, to turn seconds into samples (default 44100)
  channels=N     interleaved channels (default 1)
  threads=N      threads per channel (default 1)
  precise        double-double arithmetic: the exact sum, rounded once
  trim           take the filter's delay off, so that output and input line up";

type Failure = Box<dyn std::error::Error>;

struct Options {
    plan: Option<Plan>,
    wait: f64,
    rate: f64,
    channels: usize,
    threads: usize,
    precise: bool,
    trim: bool,
}

fn options(words: &[String]) -> Result<Options, Failure> {
    let mut o = Options { plan: None, wait: 1.0, rate: 44100.0, channels: 1, threads: 1, precise: false, trim: false };
    for w in words {
        match w.split_once('=') {
            Some(("plan", v)) => o.plan = Some(v.parse()?),
            Some(("wait", v)) => o.wait = v.parse()?,
            Some(("rate", v)) => o.rate = v.parse()?,
            Some(("channels", v)) => o.channels = v.parse::<usize>()?.max(1),
            Some(("threads", v)) => o.threads = v.parse()?,
            None if w == "precise" => o.precise = true,
            None if w == "trim" => o.trim = true,
            _ => return Err(format!("unknown option '{w}'\n{HELP}").into()),
        }
    }
    Ok(o)
}

fn read_fir(path: &str, up: &str, down: &str) -> Result<Fir, Failure> {
    let bytes = std::fs::read(path)?;
    let taps: Vec<f64> = bytes.chunks_exact(8).map(|b| f64::from_le_bytes(b.try_into().unwrap())).collect();
    // The centre is taken as the largest tap; the file does not say.
    let centre = taps.iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).map_or(0, |p| p.0) as f64;
    Ok(Fir { name: "file", up: up.parse()?, down: down.parse()?, taps, centre, phase: Phase::Linear })
}

fn plan<T: Real>(fir: &Fir, o: &Options) -> Plan {
    o.plan.unwrap_or_else(|| {
        let wait = (o.wait * o.rate).max(0.0) as usize;
        let speed = Speed::measure::<T>((4 * wait).next_power_of_two().clamp(1 << 10, 1 << 22));
        choose::<T>(fir, &Limits { wait, bytes: 1 << 30 }, &speed)
    })
}

fn run<T: Real>(fir: &Fir, input: &str, output: &str, o: &Options) -> Result<(), Failure> {
    let plan = plan::<T>(fir, o);
    let filter = FastFir::<T>::new(fir, plan, o.threads)?;
    let mut channels: Vec<_> = (0..o.channels).map(|_| filter.converter()).collect();
    let (mut from, mut to) = (BufReader::new(File::open(input)?), BufWriter::new(File::create(output)?));
    let n = o.channels;
    let mut out = vec![Vec::new(); n];
    let (mut skip, mut frames_in, mut frames_out) = (if o.trim { channels[0].delay().round() as usize } else { 0 }, 0, 0);
    let mut bytes = Vec::new();
    let mut busy = 0.0;
    loop {
        bytes.clear();
        from.by_ref().take(8 * 8192 * n as u64).read_to_end(&mut bytes)?;
        let x: Vec<f64> = bytes.chunks_exact(8).map(|b| f64::from_le_bytes(b.try_into().unwrap())).collect();
        let last = x.len() < 8192 * n;
        frames_in += x.len() / n;
        let start = std::time::Instant::now();
        for (c, (converter, y)) in channels.iter_mut().zip(&mut out).enumerate() {
            let mono: Vec<f64> = x.chunks_exact(n).map(|f| f[c]).collect();
            converter.process(&mono, y);
            if last {
                converter.flush(y);
            }
        }
        busy += start.elapsed().as_secs_f64();
        let from = skip.min(out[0].len());
        skip -= from;
        let mut until = out[0].len();
        if o.trim {
            let wanted = (frames_in * fir.up as usize).div_ceil(fir.down as usize);
            until = until.min(from + wanted.saturating_sub(frames_out));
        }
        for i in from..until {
            for y in &out {
                to.write_all(&y[i].to_le_bytes())?;
            }
        }
        frames_out += until - from;
        out.iter_mut().for_each(Vec::clear);
        if last {
            break;
        }
    }
    to.flush()?;
    let seconds = frames_in as f64 / o.rate;
    println!("{} plan {plan}, {}: {frames_in} frames in, {frames_out} out, {:.1} x real time", T::NAME, if o.trim { "delay removed" } else { "whole convolution" }, seconds / busy);
    Ok(())
}

fn main() -> Result<(), Failure> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    match words[..] {
        ["sinc", up, down, taps, path] => {
            let fir = stand_in::sinc(up.parse()?, down.parse()?, taps.parse()?);
            std::fs::write(path, fir.taps.iter().flat_map(|h| h.to_le_bytes()).collect::<Vec<u8>>())?;
        }
        ["choose", taps, up, down, ..] => {
            let (fir, o) = (read_fir(taps, up, down)?, options(&a[4..])?);
            println!("{}", if o.precise { plan::<Dd<f64>>(&fir, &o) } else { plan::<f64>(&fir, &o) });
        }
        ["run", taps, up, down, input, output, ..] => {
            let (fir, o) = (read_fir(taps, up, down)?, options(&a[6..])?);
            if o.precise {
                run::<Dd<f64>>(&fir, input, output, &o)?;
            } else {
                run::<f64>(&fir, input, output, &o)?;
            }
        }
        _ => println!("{HELP}"),
    }
    Ok(())
}
