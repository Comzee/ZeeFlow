// SPDX-License-Identifier: MIT
//! Try a setup on files of raw 64-bit floats (little-endian, channels interleaved):
//! `cargo run --release -p dsp-tone --example tone -- show setup.tone 44100`

use std::path::Path;
use dsp_api::LinkedProcess;
use dsp_tone::matrix::{Matrix, design, response};
use dsp_tone::output::OutputStage;
use dsp_tone::setup::Setup;
use dsp_tone::{Error, Result, all_channels, eqfile, ir::Ir, to_db};

const HELP: &str = "tone run    SETUP RATE IN.f64 OUT.f64 [in=2] [out=2] [volume=0] [block=4096]   run the pipes, cross-feed and loudness
tone output SETUP RATE IN.f64 OUT.f64 [out=2] [block=4096]                     run levels, distances and corrections
tone show   SETUP RATE [in=2] [out=2]           what each pipe became, and what is taken off so that nothing clips
tone plot   SETUP RATE [from=0] [to=0]          Hz, dB, degrees from one input to one output
tone ears   SETUP RATE                          with a stage or headphone line: Hz, near and far ear in dB, microseconds between them, from a sound on the left
tone whole  SETUP RATE IN.f64 OUT.f64 [out=2] [headphones=off] [block=4096]    run everything as the host does, limiter included
tone eq     FILTERS.txt                         a REW or AutoEq file as pipe stages
tone ir     FILE.wav [channel=0] [rate=HZ] [expand=yes] [edge=sharp] [save=OUT.f64]   gain of an impulse response, rate change
tone fir    SETUP RATE OUT.f64 [pipe=1]         save the FIR filter of a pipe
tone fix    SETUP RATE OUT.f64 [correct=1]      save the filter of a `correct` line, or with headphone=1 of a `headphone` line";

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let (pairs, plain): (Vec<String>, Vec<String>) = words.into_iter().partition(|w| w.split_once('=').is_some_and(|(k, _)| k.chars().all(|c| c.is_ascii_alphabetic())));
    let get = |key: &str| pairs.iter().find_map(|p| p.strip_prefix(key).and_then(|p| p.strip_prefix('=')).map(str::to_string));
    if let Err(e) = run(&plain, &get) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn number<T: std::str::FromStr>(text: Option<String>, default: T) -> Result<T> {
    text.map_or(Ok(default), |t| t.parse().map_err(|_| Error(format!("\"{t}\" is not a number"))))
}

fn run(plain: &[String], get: &dyn Fn(&str) -> Option<String>) -> Result<()> {
    let arg = |i: usize| plain.get(i).ok_or_else(|| Error(HELP.into()));
    let rate = || number(Some(arg(2)?.clone()), 0u32);
    let setup = || Setup::read(Path::new(arg(1)?));
    match arg(0)?.as_str() {
        "run" => {
            let (ins, outs) = (number(get("in"), 2)?, number(get("out"), 2)?);
            let mut m = Matrix::new(&setup()?, rate()?, ins, outs, number(get("volume"), 0.0)?)?;
            let input = split(&load(arg(3)?)?, ins)?;
            let len = input[0].len() + m.delay();
            let input: Vec<Vec<f64>> = input.into_iter().map(|mut x| { x.resize(len, 0.0); x }).collect();
            let mut output = vec![vec![0.0; len]; outs];
            let block = number(get("block"), 4096usize)?.max(1);
            let start = std::time::Instant::now();
            for at in (0..len).step_by(block) {
                let end = len.min(at + block);
                let i: Vec<&[f64]> = input.iter().map(|x| &x[at..end]).collect();
                let mut o: Vec<&mut [f64]> = output.iter_mut().map(|x| &mut x[at..end]).collect();
                m.process(&i, &mut o);
            }
            report(start, len, rate()?, m.delay());
            save(arg(4)?, &output, m.delay())
        }
        "output" => {
            let outs = number(get("out"), 2)?;
            let mut stage = OutputStage::new(&setup()?, rate()?, outs)?;
            let mut audio = split(&load(arg(3)?)?, outs)?;
            let len = audio[0].len() + stage.delay();
            audio.iter_mut().for_each(|x| x.resize(len, 0.0));
            let block = number(get("block"), 4096usize)?.max(1);
            let start = std::time::Instant::now();
            for at in (0..len).step_by(block) {
                let mut o: Vec<&mut [f64]> = audio.iter_mut().map(|x| &mut x[at..len.min(at + block)]).collect();
                stage.process(&mut o);
            }
            report(start, len, rate()?, stage.delay());
            save(arg(4)?, &audio, stage.delay())
        }
        "whole" => {
            let outs = number(get("out"), 2)?;
            let mut all = all_channels(&setup()?, rate()?, outs)?.0;
            all.set_headphones(get("headphones").as_deref() != Some("off"));
            all.reset();
            let mut audio = split(&load(arg(3)?)?, outs)?;
            let len = audio[0].len() + all.delay();
            audio.iter_mut().for_each(|x| x.resize(len, 0.0));
            let block = number(get("block"), 4096usize)?.max(1);
            let start = std::time::Instant::now();
            for at in (0..len).step_by(block) {
                all.process(&mut audio.iter_mut().map(|x| &mut x[at..len.min(at + block)]).collect::<Vec<_>>());
            }
            report(start, len, rate()?, all.delay());
            if let Some(g) = all.guard() {
                println!("its limiter: {} times, {:.2} dB at most", g.events(), g.deepest_db());
            }
            save(arg(4)?, &audio, all.delay())
        }
        "ears" => {
            let (setup, rate) = (setup()?, rate()?);
            let [l, r] = setup.ears()?.ok_or(Error("the setup has no `stage` and no `headphone` line".into()))?;
            let outs = l.max(r) + 1;
            let (mut all, trim_db) = all_channels(&setup, rate, outs)?;
            let e = all.ears().ok_or(Error(HELP.into()))?;
            eprintln!("{:.2} dB taken off; the plain sound to compare with is at {:.2} dB", 0.0 - trim_db, trim_db - e.trim_db() + e.without_db());
            let mut x = vec![vec![0.0; all.delay() + rate as usize / 5]; outs];
            x[l][0] = 0.1;
            all.process(&mut x.iter_mut().map(|x| &mut x[..]).collect::<Vec<_>>());
            println!("Hz,near dB,far dB,far later by us");
            let mut turn = 0.0;
            for i in 0..=200 {
                let f = 20.0 * (20_000f64.min(0.48 * rate as f64) / 20.0).powf(i as f64 / 200.0);
                let w = std::f64::consts::TAU * f / rate as f64;
                let at = |x: &[f64]| x.iter().enumerate().fold([0.0; 2], |[c, s], (n, x)| [c + 10.0 * x * (w * n as f64).cos(), s - 10.0 * x * (w * n as f64).sin()]);
                let ([a, b], [c, d]) = (at(&x[l]), at(&x[r]));
                // The phase between the ears, followed from frequency to frequency.
                let phase = (a * d - b * c).atan2(a * c + b * d);
                turn += (phase - turn + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
                println!("{f:.1},{:.2},{:.2},{:.0}", to_db(a.hypot(b).max(1e-15)), to_db(c.hypot(d).max(1e-15)), -turn / (std::f64::consts::TAU * f) * 1e6);
            }
            Ok(())
        }
        "show" => {
            let (rate, ins, outs) = (rate()?, number(get("in"), 2usize)?, number(get("out"), 2usize)?);
            let setup = setup()?;
            let designs = design(&setup, rate)?;
            for (i, d) in designs.iter().enumerate() {
                let fir = d.fir.as_ref().map_or("no FIR".into(), |h| format!("FIR of {} taps, {} before time zero", h.taps.len(), h.lead));
                println!("pipe {}: gain {:.3} dB, {} running sections, {fir}, delay {} samples", i + 1, to_db(d.gain.abs()), d.sections.len(), d.delay);
            }
            let m = Matrix::new(&setup, rate, ins, outs, 0.0)?;
            let h = m.headroom();
            for (o, r) in h.reach_db.iter().enumerate() {
                println!("out{o}: steady tones would reach {r:+.2} dB");
            }
            println!("taken off all outputs: {:.2} dB; with the filters switched off {:.2} dB more", 0.0 - h.trim_db, 0.0 - h.bypass_trim_db);
            println!("at the output rate {:.2} dB more", 0.0 - OutputStage::new(&setup, rate, outs)?.trim_db());
            Ok(())
        }
        "plot" => {
            let (rate, from, to) = (rate()?, number(get("from"), 0usize)?, number(get("to"), 0usize)?);
            let designs = design(&setup()?, rate)?;
            println!("Hz,dB,degrees");
            for i in 0..=480 {
                let f = 10.0 * (0.48 * rate as f64 / 10.0).powf(i as f64 / 480.0);
                let h = response(&designs, rate, from, to, f);
                println!("{f:.3},{:.5},{:.4}", to_db(h.norm().max(1e-15)), h.arg().to_degrees());
            }
            Ok(())
        }
        "eq" => {
            let file = eqfile::read(Path::new(arg(1)?))?;
            file.notes.iter().for_each(|n| eprintln!("note: {n}"));
            print!("gain {}dB", file.preamp_db);
            file.sections.iter().for_each(|s| print!(" > {s}"));
            println!();
            Ok(())
        }
        "ir" => {
            let mut h = Ir::from_wav(Path::new(arg(1)?), number(get("channel"), 0)?)?;
            if let Some(rate) = get("rate") {
                let (rate, expand) = (number(Some(rate), 0)?, get("expand").as_deref() == Some("yes"));
                h = if get("edge").as_deref() == Some("sharp") { h.at_rate_sharp(rate, expand)? } else { h.at_rate(rate, expand)? };
            }
            describe(&h);
            get("save").map_or(Ok(()), |path| save(&path, std::slice::from_ref(&h.taps), 0))
        }
        "fir" => {
            let n: usize = number(get("pipe"), 1)?;
            let designs = design(&setup()?, rate()?)?;
            let h = designs.get(n.wrapping_sub(1)).and_then(|d| d.fir.as_ref()).ok_or(Error("that pipe has no FIR filter".into()))?;
            describe(h);
            save(arg(3)?, std::slice::from_ref(&h.taps), 0)
        }
        "fix" => {
            let setup = setup()?;
            if let Some(n) = get("headphone") {
                let c = setup.headphone.get(number(Some(n), 1usize)?.wrapping_sub(1)).ok_or(Error("the setup has no such `headphone` line".into()))?;
                let h = dsp_tone::headphone::filter(&c.load()?, rate()?)?;
                describe(&h);
                return save(arg(3)?, std::slice::from_ref(&h.taps), 0);
            }
            let n = number(get("correct"), 1usize)?;
            let c = setup.correct.get(n.wrapping_sub(1)).ok_or(Error("the setup has no such `correct` line".into()))?;
            let h = c.load()?.fir(&c.spec, rate()?)?;
            describe(&h);
            save(arg(3)?, std::slice::from_ref(&h.taps), 0)
        }
        _ => Err(Error(HELP.into())),
    }
}

fn describe(h: &Ir) {
    let g = h.gain();
    println!("{} Hz, {} taps, {} before time zero; highest gain {:+.3} dB at {:.1} Hz, no signal gains more than {:+.3} dB", h.rate, h.taps.len(), h.lead, g.peak_db, g.peak_hz, g.bound_db);
}

fn report(start: std::time::Instant, len: usize, rate: u32, delay: usize) {
    let t = start.elapsed().as_secs_f64();
    println!("{len} samples in {t:.3} s, {:.1} times real time; delay {delay} samples, taken out of the file", len as f64 / rate as f64 / t);
}

fn load(path: &str) -> Result<Vec<f64>> {
    let bytes = std::fs::read(path).map_err(|e| Error(format!("{path}: {e}")))?;
    Ok(bytes.as_chunks::<8>().0.iter().map(|b| f64::from_le_bytes(*b)).collect())
}

fn split(samples: &[f64], channels: usize) -> Result<Vec<Vec<f64>>> {
    if channels == 0 || samples.len() < channels {
        return Err(Error("the input file is empty".into()));
    }
    Ok((0..channels).map(|c| samples.chunks_exact(channels).map(|f| f[c]).collect()).collect())
}

fn save(path: &str, channels: &[Vec<f64>], skip: usize) -> Result<()> {
    let bytes: Vec<u8> = (skip..channels[0].len()).flat_map(|i| channels.iter().flat_map(move |c| c[i].to_le_bytes())).collect();
    std::fs::write(path, bytes).map_err(|e| Error(format!("{path}: {e}")))
}
