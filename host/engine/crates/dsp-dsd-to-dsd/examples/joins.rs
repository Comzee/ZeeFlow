// SPDX-License-Identifier: MIT
//! How loud the joins of the direct path are, and what they cost. Many short tracks are played through it, and the ideal, the track with its fades, is taken away from the output.
//!
//! cargo run --release -p dsp-dsd-to-dsd --example joins -- [multiple of 44.1 kHz] [name of the copy's modulator]
//!
//! `joins record <Hz> <modulator> <seed>` only makes a stream, for design/joins.py.

use dsp_api::Modulator;
use dsp_dsd_to_dsd::{DirectPath, direct::Playing};
use std::{f64::consts::TAU, io::{Read, Write}, time::Instant};

fn modulator(name: &str, hz: u32, seed: u64) -> (Box<dyn Modulator>, usize) {
    if let Some(tables) = dsp_dsd_follow::tables(name, hz) { return (Box::new(dsp_dsd_follow::Follow::new(tables, seed)), 0) }
    let s = dsp_dsd_compensated::by_name(name).unwrap();
    (dsp_dsd_compensated::modulator(&s.tune(hz).unwrap(), s.paths, seed), dsp_dsd_compensated::delay(s.paths))
}

fn median(mut v: Vec<f64>) -> f64 { v.sort_by(f64::total_cmp); v[v.len() / 2] }

/// 64-bit floats from the standard input, 1.0 for 0 dBFS, as packed bits to the standard output.
fn record(hz: u32, name: &str, seed: u64) {
    let mut bytes = vec![];
    std::io::stdin().read_to_end(&mut bytes).unwrap();
    let x: Vec<f64> = bytes.as_chunks::<8>().0.iter().map(|b| f64::from_le_bytes(*b)).collect();
    let mut out = vec![0; x.len() / 8];
    modulator(name, hz, seed).0.process(&x, &mut out);
    std::io::stdout().write_all(&out).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "record") {
        return record(args[1].parse().unwrap(), &args[2], args[3].parse().unwrap());
    }
    let hz = args.first().map_or(64, |a| a.parse().unwrap()) * 44_100u32;
    let copy = args.get(1).map_or("seven-follow", |s| s);
    let ear = dsp_from_dsd::design::windowed_sinc(17e3 / hz as f64, 22e3 / hz as f64, 120.0, dsp_from_dsd::design::Window::Kaiser);
    let (m, late) = modulator(copy, hz, 1);
    let mut p = DirectPath::new(hz, m, late).unwrap();
    let bytes = hz as usize / 8 / 10;
    let fade = 0.005 * hz as f64;
    let smooth = |t: f64| { let u = (t / fade).clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) };
    let (mut traces, mut waits, mut busy, mut starts) = ([vec![], vec![], vec![]], [vec![], vec![]], vec![], vec![]);
    for (source, tone, level) in ["five-single", "seven-pair", "seven-strong"].iter().flat_map(|s| [(*s, 0.0, 0.0), (s, 0.0, 0.2), (s, 997.0, 0.9), (s, 3100.0, 0.7), (s, 60.0, 0.95), (s, 440.0, 0.01), (s, 7000.0, 0.5), (s, 150.0, 0.4)]) {
        // the steady level is the case `tone` 0
        let ideal = |n: f64| 0.5 * level * if tone == 0.0 { 1.0 } else { (TAU * tone * n / hz as f64).sin() };
        let (mut m, late) = modulator(source, hz, 9);
        let x: Vec<f64> = (0..8 * bytes + late).map(|n| 2.0 * ideal(n as f64)).collect();
        let mut track = vec![0; x.len() / 8];
        m.process(&x, &mut track);
        let track = track.split_off(late / 8);
        let mut out = track.clone();
        let split = bytes - p.notice();
        let t = Instant::now();
        p.play();
        starts.push(t.elapsed().as_secs_f64() * 1e3);
        let mut states = vec![];
        // an eighth of a millisecond at a time
        let block = hz as usize / 64_000;
        let mut run = |p: &mut DirectPath, b: &mut [u8]| { let t = Instant::now(); p.process(b); if p.playing() == Playing::Copy { busy.push(t.elapsed().as_secs_f64() / 125e-6) } states.push(p.playing()); };
        out[..split].chunks_mut(block).for_each(|b| run(&mut p, b));
        p.stop_after(bytes - split);
        out[split..].chunks_mut(block).for_each(|b| run(&mut p, b));
        while !p.silent() {
            let mut b = vec![0xff; block];
            run(&mut p, &mut b);
            out.extend(b);
        }
        assert_eq!(p.copy_overloads(), 0);
        let first = states.iter().position(|s| *s == Playing::Original).unwrap();
        let last = states.iter().rposition(|s| *s == Playing::Original).unwrap();
        waits[0].push(first as f64 / 8.0 - 5.0);
        waits[1].push(((bytes / block) - last) as f64 / 8.0);
        let mut y = vec![0.0; 8 * out.len()];
        dsp_from_dsd::bits::unpack(&out, &mut y);
        let late = 8 * p.latency();
        for (i, v) in y[late..].iter_mut().take(8 * bytes).enumerate() {
            *v -= ideal(i as f64) * smooth(i as f64 + 1.0) * smooth((8 * bytes - i) as f64 - 1.0);
        }
        let mut worst = [0f64; 3];
        for at in (0..y.len() - ear.len()).step_by(hz as usize / 117_600) {
            let v = 2.0 * ear.iter().zip(&y[at..]).map(|(h, v)| h * v).sum::<f64>().abs();
            let ms = (at + ear.len() / 2) as f64 / hz as f64 * 1e3;
            let part = if ms < 42.0 { 0 } else if ms < 58.0 { 1 } else { 2 };
            worst[part] = worst[part].max(v);
        }
        (0..3).for_each(|k| traces[k].push(20.0 * worst[k].log10()));
    }
    for (name, mut t) in ["start", "between (the recording itself)", "end"].into_iter().zip(traces) {
        t.sort_by(f64::total_cmp);
        println!("DSD{} {copy}, {name}: loudest below 17 kHz against 0 dBFS: median {:.1}, worst {:.1} dB", hz / 44_100, t[t.len() / 2], t[t.len() - 1]);
    }
    let longest = |w: &[f64]| w.iter().fold(0f64, |a, b| a.max(*b));
    println!("longest: original from {:.1} ms after the fade-in, left at most {:.1} ms before the end; latency {:.1} ms; starting the copy takes {:.2} ms at once, then {:.0} % of a core while it runs (medians)", longest(&waits[0]), longest(&waits[1]), p.latency() as f64 * 8e3 / hz as f64, median(starts), 100.0 * median(busy));
}
