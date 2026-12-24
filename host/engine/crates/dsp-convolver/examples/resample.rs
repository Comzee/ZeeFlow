// SPDX-License-Identifier: MIT
//! Converts a file of raw little-endian 64-bit floats, channels interleaved.
//!
//!   resample IN OUT --from HZ --to HZ [--channels N] [--two-stage | --two-stage-dsd | --bridged]
//!            [--taps FILE --centre N]   an FIR of your own at from * up, 64-bit floats; else a stand-in
//!            [--periods N] [--cut X] [--beta X]              the stand-in's settings
//!            [--direct | --transform] [--whole]              how to run it; keep delay and tail
//!            [--write-taps PREFIX]                           save every stage's taps
#[path = "../tests/common/standin.rs"]
mod standin;

use dsp_api::{Fir, FirDesign, Phase, Resampler};
use dsp_convolver::plan::{Options, Plan, Run, Timing};
use dsp_convolver::route::{BRIDGED, Stages, TWO_STAGE, TWO_STAGE_FOR_DSD, chain, ratio};
use standin::WindowedSinc;
use std::error::Error;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};

/// Taps from a file, for the one pair of rates they were made for.
struct Given(Vec<f64>, f64);
impl FirDesign for Given {
    fn name(&self) -> &'static str {
        "from file"
    }
    fn design(&self, source_hz: u32, output_hz: u32) -> Option<Fir> {
        let (up, down) = ratio(source_hz, output_hz);
        Some(Fir { name: self.name(), up, down, taps: self.0.clone(), centre: self.1, phase: Phase::Linear })
    }
}

fn floats(bytes: &[u8]) -> impl Iterator<Item = f64> + '_ {
    bytes.as_chunks::<8>().0.iter().map(|b| f64::from_le_bytes(*b))
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    let flag = |name: &str| args.iter().any(|a| a == name);
    let number = |name: &str, default: f64| value(name).map_or(Ok(default), |v| v.parse::<f64>());
    let usage = "usage: resample IN OUT --from HZ --to HZ [options]; see the top of examples/resample.rs";
    let [input, output, ..] = &args[..] else { return Err(usage.into()) };
    let (from, to) = (number("--from", 0.0)? as u32, number("--to", 0.0)? as u32);
    let channels = number("--channels", 1.0)? as usize;
    if from == 0 || to == 0 || channels == 0 {
        return Err(usage.into());
    }

    let design: Box<dyn FirDesign> = match value("--taps") {
        Some(file) => {
            let taps: Vec<f64> = floats(&std::fs::read(file)?).collect();
            let middle = (taps.len().max(1) - 1) as f64 / 2.0;
            Box::new(Given(taps, number("--centre", middle)?))
        }
        None => Box::new(WindowedSinc { periods: number("--periods", 128.0)?, cut: number("--cut", 0.92)?, beta: number("--beta", 16.0)? }),
    };
    let stages = match args.iter().map(String::as_str).find(|a| ["--two-stage", "--two-stage-dsd", "--bridged"].contains(a)) {
        Some("--two-stage") => TWO_STAGE,
        Some("--two-stage-dsd") => TWO_STAGE_FOR_DSD,
        Some(_) => BRIDGED,
        None => Stages::One,
    };
    let options = Options {
        timing: if flag("--whole") { Timing::Whole } else { Timing::Aligned },
        run: if flag("--direct") { Run::Direct } else if flag("--transform") { Run::Transform } else { Run::Auto },
        ..Options::default()
    };
    let firs = chain(&*design, from, to, stages)?;
    if let Some(prefix) = value("--write-taps") {
        for (i, fir) in firs.iter().enumerate() {
            std::fs::write(format!("{prefix}{i}.f64"), fir.taps.iter().flat_map(|t| t.to_le_bytes()).collect::<Vec<u8>>())?;
        }
    }
    let plan = Plan::new(&firs.iter().collect::<Vec<_>>(), &options)?;
    for (fir, method) in firs.iter().zip(plan.methods()) {
        eprintln!("{}: x{}/{}, {} taps, {method:?}", fir.name, fir.up, fir.down, fir.taps.len());
    }

    let mut lanes: Vec<_> = (0..channels).map(|_| plan.channel()).collect();
    let mut results = vec![Vec::new(); channels];
    let (mut reader, mut writer) = (BufReader::new(File::open(input)?), BufWriter::new(File::create(output)?));
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        reader.by_ref().take((4096 * channels * 8) as u64).read_to_end(&mut bytes)?;
        let last = bytes.is_empty();
        for (c, (lane, result)) in lanes.iter_mut().zip(&mut results).enumerate() {
            result.clear();
            if last {
                lane.flush(result);
            } else {
                lane.process(&floats(&bytes).skip(c).step_by(channels).collect::<Vec<_>>(), result);
            }
        }
        for m in 0..results.iter().map(Vec::len).min().unwrap_or(0) {
            for result in &results {
                writer.write_all(&result[m].to_le_bytes())?;
            }
        }
        if last {
            return Ok(writer.flush()?);
        }
    }
}
