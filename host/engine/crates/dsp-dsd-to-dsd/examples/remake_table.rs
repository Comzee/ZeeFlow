// SPDX-License-Identifier: MIT
//! Measures the noise filters and the conversions:
//!
//! cargo run --release -p dsp-dsd-to-dsd --example remake_table -- filters | rates <from> <to> | loud | speed    (rates in multiples of 44.1 kHz; 69.66 is 64 in the other family)

use dsp_api::{Modulator, Resampler};
use dsp_dsd_meter::{Transform, signals::{silence, tone}};
use dsp_dsd_to_dsd::{Remodulator, Settings, Width, convert::plan, filters::FILTERS};
use std::{f64::consts::TAU, time::Instant};

const DSD64: u32 = 2_822_400;

fn modulator(name: &str, hz: u32) -> (Box<dyn Modulator>, usize) {
    if let Some(tables) = dsp_dsd_follow::tables(name, hz) { return (Box::new(dsp_dsd_follow::Follow::new(tables, 1)), 0) }
    let s = dsp_dsd_compensated::by_name(name).unwrap();
    (dsp_dsd_compensated::modulator(&s.tune(hz).unwrap(), s.paths, 1), dsp_dsd_compensated::delay(s.paths))
}

/// A recording: this signal in one bit, without delay.
fn recording(name: &str, hz: u32, signal: impl Fn(f64) -> f64, bytes: usize) -> Vec<u8> {
    let (mut m, late) = modulator(name, hz);
    let x: Vec<f64> = (0..8 * bytes + late).map(|k| signal(k as f64 / hz as f64)).collect();
    let mut out = vec![0; x.len() / 8];
    m.process(&x, &mut out);
    out.split_off(late / 8)
}

fn samples(bytes: &[u8]) -> Vec<f64> {
    let mut x = vec![0.0; 8 * bytes.len()];
    dsp_from_dsd::bits::unpack(bytes, &mut x);
    x
}

fn gain_db(taps: &[f64], hz: f64) -> f64 {
    let (c, s) = taps.iter().enumerate().fold((0.0, 0.0), |(c, s), (n, t)| {
        let (sin, cos) = (TAU * hz / DSD64 as f64 * n as f64).sin_cos();
        (c + t * cos, s + t * sin)
    });
    20.0 * f64::hypot(c, s).log10()
}

fn filters() {
    let sources = ["five-single", "seven-pair", "seven-strong"].map(|m| samples(&recording(m, DSD64, tone(997.0, 0.0), 1 << 17)));
    println!("dB at 20, 30, 50, 100 kHz | rings before / after its peak above a thousandth of it, us | overshoot | noise 24 to 100 kHz and 24 kHz up, dB against 0 dBFS, and largest sample (0 dBFS = 1), of a tone at 0 dBFS made by five-single, seven-pair, seven-strong at DSD64");
    for f in &FILTERS {
        let (taps, _) = f.taps();
        let peak = taps.iter().fold(0f64, |a, t| a.max(t.abs()));
        let loud = |t: &f64| t.abs() > 1e-3 * peak;
        let (first, top, last) = (taps.iter().position(loud).unwrap(), taps.iter().position(|t| t.abs() == peak).unwrap(), taps.iter().rposition(loud).unwrap());
        let over = taps.iter().scan(0.0, |s, t| { *s += t; Some(*s) }).fold(0f64, f64::max) - 1.0;
        print!("{:16}", f.name);
        [20e3, 30e3, 50e3, 100e3].iter().for_each(|hz| print!("{:9.3}", gain_db(&taps, *hz)));
        print!(" | {:4.0} /{:4.0} | {:5.1} % |", (top - first) as f64 / 2.8224, (last - top) as f64 / 2.8224, 100.0 * over);
        for x in &sources {
            let mut out = Vec::new();
            plan(f, Width::Medium, DSD64, DSD64, None).unwrap().channel().process(x, &mut out);
            let part = &out[1 << 17..][..1 << 19];
            let s = Transform::new(part, DSD64 as f64).powers();
            print!("{:7.1}{:7.1}{:6.3}", s.band(24e3, 100e3, &[]), s.band(24e3, 1.4e6, &[]), part.iter().fold(0f64, |a, v| a.max(v.abs())));
        }
        println!();
    }
}

/// The whole way with a real modulator: what is added to a recording.
fn rates(from: u32, to: u32) {
    println!("{} to {} MHz, recorded by seven-pair, made again by seven-pair. Audio-band noise in silence, with 997 Hz at -1 dBFS, and at -20 dB volume against the music; new stream 24 to 100 kHz", from as f64 / 1e6, to as f64 / 1e6);
    let bytes = from as usize / 8 / 4;
    let quiet = recording("seven-pair", from, silence(), bytes);
    let loud = recording("seven-pair", from, tone(997.0, -1.0), bytes);
    let measure = |bits: &[u8], hz: u32, volume: f64| {
        let x = samples(bits);
        let n = (hz as usize / 8).next_power_of_two();
        let gain = 0.5 * 10f64.powf(volume / 20.0);
        let e: Vec<f64> = (0..n).map(|k| x[hz as usize / 50 + k] / gain * 0.5).collect();
        let s = Transform::new(&e, hz as f64).powers();
        (s.audio(&[997.0]), s.band(24e3, 100e3, &[]))
    };
    let (a, b) = (measure(&quiet, from, 0.0), measure(&loud, from, 0.0));
    println!("{:28}{:8.1}{:8.1}{:18.1}", "the recording", a.0, b.0, b.1);
    for f in &FILTERS {
        for (word, width) in Width::ALL {
            if from == to && width != Width::Medium { continue; }
            let made = |bits: &[u8], volume_db: f64| {
                let (m, late) = modulator("seven-pair", to);
                let mut r = Remodulator::new(&Settings { width, volume_db, ..Settings::new(from, to, f) }, m, late).unwrap();
                r.play_at_once();
                let mut out = Vec::new();
                r.process(bits, &mut out);
                assert_eq!(r.overloads(), 0);
                measure(&out, to, volume_db)
            };
            let (a, b, c) = (made(&quiet, 0.0), made(&loud, 0.0), made(&loud, -20.0));
            println!("{:28}{:8.1}{:8.1}{:8.1}{:10.1}", format!("{} {word}", f.name), a.0, b.0, c.0, b.1);
        }
    }
}

/// The loudest recording that each modulator takes behind each filter without an overload, in steps of 0.25 dB.
fn loud() {
    println!("loudest 997 Hz, dB against 0 dBFS, of a DSD64 recording made by seven-roomy that the new modulator takes without an overload in a fifth of a second");
    let sources: Vec<(f64, Vec<u8>)> = (-4..=12).map(|k| k as f64 / 4.0).map(|db| (db, recording("seven-roomy", DSD64, tone(997.0, db), DSD64 as usize / 40))).collect();
    let cases = [("seven-single", 1), ("seven-pair", 1), ("seven-roomy", 1), ("seven-follow", 1), ("seven-single", 4), ("seven-pair", 4), ("seven-roomy", 4), ("seven-follow", 4)];
    println!("{:16}{}", "", cases.map(|(m, k)| format!("{m:>14} {:<4}", 64 * k)).concat());
    for f in &FILTERS {
        print!("{:16}", f.name);
        for (name, k) in cases {
            let best = sources.iter().take_while(|(_, bits)| {
                let (m, late) = modulator(name, k * DSD64);
                let mut r = Remodulator::new(&Settings::new(DSD64, k * DSD64, f), m, late).unwrap();
                r.play_at_once();
                r.process(bits, &mut Vec::new());
                r.overloads() == 0
            }).last();
            print!("{:>14}     ", best.map_or("none".into(), |b| format!("{:+.2}", b.0)));
        }
        println!();
    }
}

fn speed() {
    println!("filter and change of rate without a modulator, one channel, % of a core");
    for (from, to) in [(64, 64), (64, 128), (64, 256), (64, 1024), (256, 256), (256, 64), (1024, 1024)] {
        for (family, to_hz) in [("", to * 44_100), (" other family", to * 48_000)] {
            print!("DSD{from} to DSD{to}{family}:");
            for name in ["matched", "gentle", "wall", "early-25k"] {
                let mut c = plan(dsp_dsd_to_dsd::filters::by_name(name).unwrap(), Width::Medium, from * 44_100, to_hz, None).unwrap().channel();
                let x = vec![1.0; 1 << 20];
                let mut out = Vec::with_capacity(c.max_output(x.len()));
                let best = (0..7).map(|_| { out.clear(); let t = Instant::now(); c.process(&x, &mut out); t.elapsed().as_secs_f64() }).fold(f64::MAX, f64::min);
                print!("  {name} {:.1} %", 100.0 * best * (from * 44_100) as f64 / x.len() as f64);
            }
            println!();
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rate = |i: usize| (args[i].parse::<f64>().unwrap() * 44_100.0 / 1000.0).round() as u32 * 1000;
    match args.first().map(String::as_str) {
        Some("filters") => filters(),
        Some("rates") => {
            let known = |hz: u32| (0..6).flat_map(|k| [2_822_400u32 << k, 3_072_000 << k]).min_by_key(|r| r.abs_diff(hz)).unwrap();
            rates(known(rate(1)), known(rate(2)))
        }
        Some("loud") => loud(),
        _ => speed(),
    }
}
