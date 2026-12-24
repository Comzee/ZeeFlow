// SPDX-License-Identifier: MIT
//! A table for the terminal, one modulator per line.

use crate::{Fault, Meter, signals::*};
use dsp_api::{Kind, Registry, Setup};

const HELP: &str = "arguments: noise | repeat | converter | level | idle | stress | speed, then the rate as a multiple of 44,100 (64 to 2048), then part of a name (optional)";

/// Runs one measurement on every modulator of `registry`; `arguments` as in the help text.
pub fn report(registry: &Registry, arguments: impl Iterator<Item = String>) {
    let a: Vec<String> = arguments.collect();
    let Some(multiple) = a.get(1).and_then(|m| m.parse::<u32>().ok()) else { return println!("{HELP}") };
    let rate_hz = 44_100 * multiple;
    let m = Meter::new(rate_hz);
    let part = a.get(2).map_or("", |s| s);
    match a[0].as_str() {
        "noise" => println!(
            "dB against a 0 dBFS sine. Audio band: silence, 997 Hz at -60 and -1 dBFS, 19+20 kHz and music at 0 dBFS.\nUnder music, dB per Hz at 25, 50, 100, 200, 500 and 1000 kHz; 20-100 kHz; SACD rule; ultrasound behind 2nd order 100 kHz; edges per bit"
        ),
        "repeat" => println!("audio-band error: all of it, the part that repeats, and that without the tones themselves (< : below what 8 runs can show), for 1 kHz, 6 kHz, 19+20 kHz and music, 0 dBFS"),
        "converter" => println!(
            "audio-band error behind a converter with a fault, 997 Hz at 0 dBFS and 19+20 kHz at 0 dBFS: none | rise 100 ps late | jitter 5 ps rms | settling 1.1/1.0 ns | settling 7.7/7.0 ns | edges per bit"
        ),
        "level" => println!("highest level in dBFS, recovery from an overload in microseconds, delay in bits"),
        "idle" => println!("highest line above the noise in dB, its frequency, the steady input (noise alone: up to 1.9)"),
        "stress" => println!("overloads in 2^24 samples each of steady level, 997 Hz, 20 kHz, square, jumps, at 0, +0.8, +1.6 and +2.9 dBFS"),
        "speed" => println!("ns per bit and channel"),
        _ => return println!("{HELP}"),
    }
    for name in registry.names(Kind::Modulator).into_iter().filter(|n| n.contains(part)) {
        let make = registry.modulator(&name).expect("the name is from the list");
        // channel by channel the dither differs, which gives as many different runs as wanted
        let setup = Setup { rate_hz, bits: 1, channels: 8 };
        if make(&setup).is_none() {
            continue;
        }
        let channel = |i: u64| make(&setup).expect("made before").swap_remove(i as usize);
        let one = || channel(0);
        print!("{name:24}");
        match a[0].as_str() {
            "noise" => {
                let delay = m.delay(&one);
                let audio = |s: Signal, without: &[f64]| m.error(&m.run(&one, s, delay)).audio(without);
                print!("{:7.1}{:7.1}{:7.1}", audio(&silence(), &[]), audio(&tone(997.0, -60.0), &[997.0]), audio(&tone(997.0, -1.0), &[997.0]));
                let r = m.run(&one, &programme(0.0), delay);
                let e = m.error(&r);
                print!("{:7.1}{:7.1} |", audio(&twin(19e3, 20e3, 0.0), &[19e3, 20e3]), e.audio(&[]));
                [25e3, 50e3, 100e3, 200e3, 500e3, 1e6].iter().for_each(|f| print!("{:5.0}", e.density(*f)));
                print!(" |{:7.1}{:7.1}{:7.1}{:7.3}", e.band(20e3, 100e3, &[]), e.sacd_noise(), e.ultrasound_behind(100e3, 2), r.edges());
            }
            "repeat" => {
                let delay = m.delay(&one);
                let signals: [(Signal, &[f64]); 4] = [(&tone(997.0, 0.0), &[997.0]), (&tone(6e3, 0.0), &[6e3]), (&twin(19e3, 20e3, 0.0), &[19e3, 20e3]), (&programme(0.0), &[])];
                for (s, tones) in signals {
                    let shown = |(_, common, least): (f64, f64, f64)| format!("{}{:.1}", if common < least { "<" } else { " " }, common.max(least));
                    let every = m.repeatable(&channel, s, &[], delay, 8);
                    print!("{:8.1} {}", every.0, shown(every));
                    if !tones.is_empty() { print!(" {} |", shown(m.repeatable(&channel, s, tones, delay, 8))); }
                }
            }
            "converter" => {
                let delay = m.delay(&one);
                let faults = [
                    Fault::default(),
                    Fault { late_rise: 100e-12, ..Default::default() },
                    Fault { jitter: 5e-12, ..Default::default() },
                    Fault { settling: Some((1.1e-9, 1e-9)), ..Default::default() },
                    Fault { settling: Some((7.7e-9, 7e-9)), ..Default::default() },
                ];
                let (a, b) = (m.run(&one, &tone(997.0, 0.0), delay), m.run(&one, &twin(19e3, 20e3, 0.0), delay));
                for f in &faults {
                    print!("{:8.1}{:7.1} |", m.error_behind(&a, f).audio(&[997.0]), m.error_behind(&b, f).audio(&[19e3, 20e3]));
                }
                print!("{:7.3}", a.edges());
            }
            "level" => {
                let delay = m.delay(&one);
                print!("{:>6}{:8.1}{delay:6}", m.highest_level(&one, delay).map_or("fails".into(), |l| format!("{l:+.1}")), m.recovery(&one, delay));
            }
            "idle" => {
                let (height, hz, input) = m.idle_line(&one);
                print!("{height:5.1}{hz:9.0}{input:10.5}");
            }
            "stress" => [1.0, 1.1, 1.2, 1.4].iter().for_each(|p| print!(" {:?}", m.stress(&one, *p, 1 << 24))),
            _ => print!("{:6.1}", m.speed(&one)),
        }
        println!();
    }
}
