// SPDX-License-Identifier: MIT
//! Try the level stage on files of raw little-endian 64-bit floats, channels interleaved.

use dsp_api::{LinkedProcess, Process};
use dsp_level::{advice, analysis::*, crest::CrestLimiter, fader::Fader, knee::*, limiter::*, units::*, volume::Volume};
use std::time::Instant;

const HELP: &str = "\
level volume IN OUT RATE CHANNELS DB [DB2 SECONDS]      play at DB; go to DB2 after SECONDS ('mute' works too)
level limit  IN OUT RATE CHANNELS [pcm|modulator|peaks|quick|steady|keep|simple|crest] [look=MS] [hold=MS:MS] [grace=MS] [scale=FACTOR]
level scan   RATE CHANNELS FILE...                      loudness, true peak and advice per track and for the album
level speed                                             nanoseconds per sample, volume and limiter";

type Failure = Box<dyn std::error::Error>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["volume", input, output, rate, channels, ref levels @ ..] if matches!(levels.len(), 1 | 3) => volume(input, output, rate, channels, levels),
        ["limit", input, output, rate, channels, ref options @ ..] => limit(input, output, rate, channels, options),
        ["scan", rate, channels, ref files @ ..] if !files.is_empty() => scan(rate, channels, files),
        ["speed"] => { speed(); Ok(()) }
        _ => Err(HELP.into()),
    };
    if let Err(e) = done { eprintln!("{e}"); std::process::exit(1) }
}

fn read(path: &str, channels: usize) -> Result<Vec<Vec<f64>>, Failure> {
    if channels == 0 { return Err("CHANNELS must be at least 1".into()) }
    let raw = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let samples: Vec<f64> = raw.chunks_exact(8).map(|b| f64::from_le_bytes(b.try_into().unwrap())).collect();
    Ok((0..channels).map(|c| samples.chunks_exact(channels).map(|frame| frame[c]).collect()).collect())
}

fn write(path: &str, audio: &[Vec<f64>], skip: usize) -> Result<(), Failure> {
    let bytes: Vec<u8> = (skip..audio[0].len()).flat_map(|i| audio.iter().flat_map(move |c| c[i].to_le_bytes())).collect();
    Ok(std::fs::write(path, bytes)?)
}

fn volume(input: &str, output: &str, rate: &str, channels: &str, levels: &[&str]) -> Result<(), Failure> {
    let gain = |text: &str| -> Result<f64, Failure> { Ok(if text == "mute" { 0.0 } else { db_to_gain(text.parse()?) }) };
    let rate: u32 = rate.parse()?;
    let mut audio = read(input, channels.parse()?)?;
    for c in &mut audio {
        let mut stage = Volume::new(rate, gain(levels[0])?);
        let turn = match levels { [_, _, at] => ((at.parse::<f64>()? * rate as f64) as usize).min(c.len()), _ => c.len() };
        stage.process(&mut c[..turn]);
        if levels.len() == 3 { stage.set_gain(gain(levels[1])?); }
        stage.process(&mut c[turn..]);
    }
    write(output, &audio, 0)
}

fn limit(input: &str, output: &str, rate: &str, channels: &str, options: &[&str]) -> Result<(), Failure> {
    let mut s = LimiterSettings::PCM;
    let mut scale = 1.0;
    for &o in options {
        match o.split_once('=') {
            None if matches!(o, "quick" | "steady" | "keep" | "simple" | "crest") => {}
            None if o == "pcm" => s = LimiterSettings::PCM,
            None if o == "modulator" => s = LimiterSettings::MODULATOR,
            None if o == "peaks" => s = LimiterSettings::MODULATOR_WITH_PEAKS,
            Some(("look", v)) => s.lookahead_ms = v.parse()?,
            Some(("grace", v)) => s.grace_ms = v.parse()?,
            Some(("scale", v)) => scale = v.parse()?,
            Some(("hold", v)) => { let (a, b) = v.split_once(':').ok_or(HELP)?; s.hold_ms = (a.parse()?, b.parse()?) }
            _ => return Err(HELP.into()),
        }
    }
    let mut audio = read(input, channels.parse()?)?;
    if options.first() == Some(&"crest") {
        let mut limiter = CrestLimiter::new(rate.parse()?, audio.len());
        let delay = limiter.delay();
        for c in &mut audio { c.resize(c.len() + delay, 0.0); }
        limiter.process(&mut audio.iter_mut().map(|c| &mut c[..]).collect::<Vec<_>>());
        return write(output, &audio, delay);
    }
    if let Some(&name @ ("quick" | "steady" | "keep" | "simple")) = options.first() {
        let hz = rate.parse()?;
        for c in &mut audio {
            let mut l: Box<dyn Process> = match name {
                "simple" => Box::new(dsp_basic::limiter::Limiter::new(hz)),
                _ => Box::new(KneeLimiter::new(hz, match name { "quick" => Hold::Short, "steady" => Hold::Long, _ => Hold::Always })),
            };
            let delay = l.delay();
            c.resize(c.len() + delay, 0.0);
            l.process(c);
            c.drain(..delay);
        }
        return write(output, &audio, 0);
    }
    let mut limiter = LinkedLimiter::new(rate.parse()?, audio.len(), s.scaled(scale));
    let delay = limiter.delay();
    for c in &mut audio { c.resize(c.len() + delay, 0.0); }
    limiter.process(&mut audio.iter_mut().map(|c| &mut c[..]).collect::<Vec<_>>());
    println!("{} events, deepest {:.3} dB", limiter.events(), limiter.deepest_db());
    write(output, &audio, delay)
}

fn scan(rate: &str, channels: &str, files: &[&str]) -> Result<(), Failure> {
    let channels: usize = channels.parse()?;
    let weights = if channels == 6 { FIVE_ONE.to_vec() } else { vec![1.0; channels] };
    let mut tracks = vec![];
    for file in files {
        let audio = read(file, channels)?;
        let mut a = Analyser::new(rate.parse()?, &weights);
        a.feed(&audio.iter().map(|c| &c[..]).collect::<Vec<_>>());
        tracks.push(a.finish());
        report(file, &tracks[tracks.len() - 1]);
    }
    if tracks.len() > 1 { report("album", &Analysis::join(&tracks)); }
    Ok(())
}

fn report(name: &str, a: &Analysis) {
    let chain = advice::Chain { phase: dsp_api::Phase::Linear, boost_db: 0.0 };
    let loudness = a.loudness().map_or("too short or silent".into(), |l| format!("{l:.2} LUFS"));
    println!("{name}: {loudness}, sample peak {:.3} dBFS, true peak {:.3} dBFS, highest volume {:.2} dB",
        gain_to_db(a.sample_peak), gain_to_db(a.true_peak), advice::highest_volume_db(a.level().peak, &chain));
}

fn speed() {
    println!("ns per sample; busy: music 40 % over full scale");
    println!("rate Hz        volume: rest moving   fader: moving   patient: idle  busy   linked: idle  busy   quick: idle  busy   simple: idle  busy");
    for rate in [44_100, 192_000, 705_600, 22_579_200, 98_304_000u32] {
        let len = (rate as usize / 4).clamp(1 << 18, 1 << 23);
        let quiet: Vec<f64> = (0..len).map(|i| 0.9 * (i as f64 * 0.01).sin()).collect();
        let loud: Vec<f64> = quiet.iter().map(|x| x * 1.4 / 0.9).collect();
        let mut block = quiet.clone();
        let mut time = |input: &[f64], work: &mut dyn FnMut(&mut [f64])| {
            (0..3).map(|_| {
                block.copy_from_slice(input);
                let start = Instant::now();
                block.chunks_mut(4096).for_each(&mut *work);
                start.elapsed().as_nanos() as f64 / len as f64
            }).fold(f64::MAX, f64::min)
        };
        let mut v = Volume::new(rate, 0.5);
        print!("{rate:<14} {:>12.2}", time(&quiet, &mut |b| v.process(b)));
        let mut up = false;
        print!(" {:>6.2}", time(&quiet, &mut |b| { up = !up; v.set_gain(if up { 0.7 } else { 0.4 }); v.process(b) }));
        let mut f = Fader::new(rate, 0.5);
        print!(" {:>15.2}", time(&quiet, &mut |b| { up = !up; f.set(if up { 0.7 } else { 0.4 }); f.process(b) }));
        let mut one = Limiter::new(rate, LimiterSettings::PCM);
        print!(" {:>15.2} {:>5.2}", time(&quiet, &mut |b| one.process(b)), time(&loud, &mut |b| one.process(b)));
        // Per channel, so half of what the pair takes.
        let (mut two, mut other) = (LinkedLimiter::new(rate, 2, LimiterSettings::PCM), vec![0.0; 4096]);
        let mut pair = |b: &mut [f64]| {
            let other = &mut other[..b.len()];
            other.copy_from_slice(b);
            two.process(&mut [b, other]);
        };
        print!(" {:>15.2} {:>5.2}", time(&quiet, &mut pair) / 2.0, time(&loud, &mut pair) / 2.0);
        for l in [&mut KneeLimiter::new(rate, Hold::Short) as &mut dyn Process, &mut dsp_basic::limiter::Limiter::new(rate)] {
            print!(" {:>15.2} {:>5.2}", time(&quiet, &mut |b| l.process(b)), time(&loud, &mut |b| l.process(b)));
        }
        println!();
    }
}
