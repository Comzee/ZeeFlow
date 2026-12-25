// SPDX-License-Identifier: MIT
//! Runs the limiter on files of raw little-endian 64-bit floats, channels interleaved.

use dsp_overs::limiter::{Settings, UltrasonicLimiter};
use std::{sync::OnceLock, time::Instant};

const HELP: &str = "\
overs limit IN OUT RATE CHANNELS [most=DB] [look=MS] [hold=MS:MS] [work=N] [rise=HZ:HZ] [fall=HZ:HZ] [half=MS] [beta=B] [ceiling=X]";

type Failure = Box<dyn std::error::Error>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["limit", input, output, rate, channels, ref options @ ..] => limit(input, output, rate, channels, options),
        _ => Err(HELP.into()),
    };
    if let Err(e) = done { eprintln!("{e}"); std::process::exit(1) }
}

/// Seconds of processor time this thread has had, so that other work on the machine does not count. Where the system does not say: the clock.
fn seconds() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    let had = std::fs::read_to_string("/proc/thread-self/schedstat").ok().and_then(|s| s.split(' ').next()?.parse::<f64>().ok());
    had.map_or_else(|| START.get_or_init(Instant::now).elapsed().as_secs_f64(), |ns| ns * 1e-9)
}

fn read(path: &str, channels: usize) -> Result<Vec<Vec<f64>>, Failure> {
    if channels == 0 { return Err("CHANNELS must be at least 1".into()) }
    let raw = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let samples: Vec<f64> = raw.chunks_exact(8).map(|b| f64::from_le_bytes(b.try_into().unwrap())).collect();
    Ok((0..channels).map(|c| samples.chunks_exact(channels).map(|frame| frame[c]).collect()).collect())
}

fn settings(options: &[&str]) -> Result<Settings, Failure> {
    let pair = |v: &str| -> Result<(f64, f64), Failure> { let (a, b) = v.split_once(':').ok_or(HELP)?; Ok((a.parse()?, b.parse()?)) };
    let mut s = Settings::PCM;
    for o in options {
        match o.split_once('=').ok_or(HELP)? {
            ("most", v) => s.most_ultrasound_db = v.parse()?,
            ("look", v) => s.lookahead_ms = v.parse()?,
            ("hold", v) => s.hold_ms = pair(v)?,
            ("work", v) => s.work = v.parse()?,
            ("rise", v) => s.shape.rise_hz = pair(v)?,
            ("fall", v) => s.shape.fall_hz = pair(v)?,
            ("half", v) => s.shape.half_ms = v.parse()?,
            ("beta", v) => s.shape.beta = v.parse()?,
            ("ceiling", v) => s.ceiling = v.parse()?,
            _ => return Err(HELP.into()),
        }
    }
    Ok(s)
}

fn limit(input: &str, output: &str, rate: &str, channels: &str, options: &[&str]) -> Result<(), Failure> {
    let mut audio = read(input, channels.parse()?)?;
    let rate: u32 = rate.parse()?;
    let mut limiter = UltrasonicLimiter::new(rate, audio.len(), settings(options)?);
    let (delay, len) = (limiter.delay(), audio[0].len());
    for c in &mut audio { c.resize(len + delay, 0.0); }
    let start = seconds();
    limiter.process(&mut audio.iter_mut().map(|c| &mut c[..]).collect::<Vec<_>>());
    let ns = (seconds() - start) * 1e9 / (len * audio.len()) as f64;
    let c = limiter.counters();
    println!("{} events, deepest {:.3} dB, ultrasound at most {:.1} dBFS, {:.1} ns and {:.2} units per us, short of work {} times, late {:.3} dB",
        c.events, limiter.deepest_db(), 10.0 * c.ultrasound.max(1e-30).log10(), ns, c.work / (len as f64 / rate as f64 * 1e6), c.short, c.late_db);
    let bytes: Vec<u8> = (delay..len + delay).flat_map(|i| audio.iter().flat_map(move |c| c[i].to_le_bytes())).collect();
    Ok(std::fs::write(output, bytes)?)
}
