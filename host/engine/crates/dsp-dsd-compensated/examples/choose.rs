// SPDX-License-Identifier: MIT
//! Where the numbers in the catalogue come from: one dial of a modulator is moved, and what it does is measured.
//!
//! ```text
//! cargo run --release -p dsp-dsd-compensated --example choose -- strength five-single 1.7,1.8,1.9,2.0   stable up to where?
//! cargo run --release -p dsp-dsd-compensated --example choose -- strength seven-strong 1.94 28          the same for 2^28 samples of each signal
//! cargo run --release -p dsp-dsd-compensated --example choose -- damping seven-quad 0.5,0.65,0.8,1.0
//! cargo run --release -p dsp-dsd-compensated --example choose -- dither seven-single 0.05,0.1,0.2,0.3   idle lines against noise
//! cargo run --release -p dsp-dsd-compensated --example choose -- band seven-pair 0.003,0.004,0.005
//! cargo run --release -p dsp-dsd-compensated --example choose -- curve seven-single 0,1                 compensation off and on
//! cargo run --release -p dsp-dsd-compensated --example choose -- range five-hush 0.505,0.55,0.6         how loud may it be?
//! cargo run --release -p dsp-dsd-compensated --example choose -- lost seven-even 3,4,6,10               when to start again
//! ```

use dsp_api::Modulator;
use dsp_dsd_compensated::{Shape, Spec, by_name, delay, modulator};
use dsp_dsd_meter::{Meter, signals::*};

/// 128 times 44.1 kHz: the loops look the same at every rate, so the slower one saves time.
const RATE: u32 = 5_644_800;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (Some(dial), Some(spec), Some(values)) = (a.first(), a.get(1).and_then(|n| by_name(n)), a.get(2)) else {
        return println!("arguments: strength | damping | dither | busy | band | curve | range | lost, a name, values with commas between; see the top of this file");
    };
    let m = Meter::new(RATE);
    for value in values.split(',').map(|v| v.parse::<f64>().expect("a number")) {
        let mut s: Spec = *spec;
        match dial.as_str() {
            "range" => s.range = value,
            "dither" => s.quiet_dither = value,
            "busy" => s.busy_dither = value,
            _ => {}
        }
        if let Shape::Designed { strength, damping, band } = &mut s.shape {
            match dial.as_str() {
                "strength" => *strength = value,
                "damping" => *damping = value,
                "band" => band.share = value,
                _ => {}
            }
        }
        let mut tuning = s.tune(RATE).expect("the rate is offered");
        if dial == "curve" && value == 0.0 {
            tuning.curve = [0.0; 4];
        }
        if dial == "lost" {
            tuning.lost = value;
        }
        let make = |seed: u64| -> Box<dyn Modulator> { modulator(&tuning, s.paths, seed) };
        let (one, late) = (|| make(1), delay(s.paths));
        print!("{dial} {value:<6}");
        match dial.as_str() {
            "strength" | "range" | "lost" => {
                // each signal at the full range
                let samples = 1 << a.get(3).map_or(24, |n| n.parse::<u32>().expect("a power of two"));
                print!(" overloads, steady/997/20k/square/jumps: {:?}", m.stress(&one, 2.0 * s.range, samples));
            }
            "dither" => {
                let (height, hz, input) = m.idle_line(&one);
                print!(" highest idle line {height:4.1} dB at {hz:5.0} Hz, input {input:.5}");
            }
            "curve" => {
                let signals: [Signal; 3] = [&tone(997.0, 0.0), &twin(19e3, 20e3, 0.0), &programme(0.0)];
                for signal in signals {
                    let (all, common, least) = m.repeatable(&make, signal, &[], late, 16);
                    print!("  all {all:.1}, repeats {}{:.1}", if common < least { "<" } else { "" }, common.max(least));
                }
            }
            _ => {}
        }
        let e = m.error(&m.run(&one, &programme(0.0), late));
        println!("  | music: audio {:6.1} dB, 50/100/200 kHz {:4.0} {:4.0} {:4.0} dB per Hz", e.audio(&[]), e.density(50e3), e.density(100e3), e.density(200e3));
    }
}
