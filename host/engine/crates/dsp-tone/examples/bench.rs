// SPDX-License-Identifier: MIT
//! Prints the cost of what a setup can hold, in ns per sample and channel: the best of nine runs each.
//! `cargo run --release -p dsp-tone --example bench`
use dsp_api::LinkedProcess;
use dsp_tone::all_channels;
use dsp_tone::matrix::Matrix;
use dsp_tone::output::OutputStage;
use dsp_tone::setup::Setup;
use std::time::Instant;

fn main() {
    let peaks = |n: usize| (0..n).map(|i| format!("peak f={:.0} q=1 g=-3 > ", 30.0 * 500f64.powf((i as f64 + 0.5) / n as f64))).collect::<String>();
    let both = |options: &str, stages: &str, rest: &str| format!("{options}\npipe in0 > {stages}out0\npipe in1 > {stages}out1\n{rest}");
    let dir = std::env::temp_dir().join(format!("dsp-tone-bench-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder for one file");
    std::fs::write(dir.join("measured.txt"), "20 -2\n1000 0\n10000 1\n20000 -3\n").expect("one file");
    let cases = [
        ("routing only", both("", "", "")),
        ("1 peak", both("", "peak f=8000 q=1 g=-3 > ", "")),
        ("1 peak, curve=exact", both("options curve=exact", "peak f=8000 q=1 g=-3 > ", "")),
        ("10 peaks", both("", &peaks(10), "")),
        ("10 peaks, curve=exact", both("options curve=exact", &peaks(10), "")),
        ("10 peaks, curve=bilinear", both("options curve=bilinear", &peaks(10), "")),
        ("20 peaks", both("", &peaks(20), "")),
        ("20 peaks, curve=exact", both("options curve=exact", &peaks(20), "")),
        ("10 peaks, fir=linear", both("options fir=linear", &peaks(10), "")),
        ("10 peaks, fir=linear prering=5ms", both("options fir=linear prering=5ms", &peaks(10), "")),
        ("cross-feed", both("", "", "crossfeed out0 out1")),
        ("cross-feed, middle=kept", both("", "", "crossfeed out0 out1 middle=kept")),
        ("loudness", both("", "", "loudness out0 out1")),
        ("correction from a measurement", "correct out0 out1 \"measured.txt\"".into()),
        ("stage", "stage out0 out1".into()),
        ("stage, room=yes", "stage out0 out1 room=yes".into()),
        ("headphone", "headphone out0 out1 \"measured.txt\"".into()),
        ("stage, room=yes, headphone", "stage out0 out1 room=yes\nheadphone out0 out1 \"measured.txt\"".into()),
    ];
    println!("{:36}{:>22}{:>22}{:>22}", "ns per sample; delay; start-up", 44_100, 192_000, 705_600);
    // One word as an argument: only the cases with it in their name.
    let only = std::env::args().nth(1).unwrap_or_default();
    for (name, text) in cases.into_iter().filter(|(name, _)| name.contains(&only)) {
        print!("{name:36}");
        let setup = Setup::parse(&text, &dir).expect("the cases are valid");
        for rate in [44_100u32, 192_000, 705_600] {
            let begun = Instant::now();
            let mut ears = setup.ears().expect("a valid setup").map(|_| all_channels(&setup, rate, 2).expect("a valid setup").0);
            let mut matrix = (!setup.pipes.is_empty()).then(|| Matrix::new(&setup, rate, 2, 2, -30.0).expect("a valid setup"));
            let mut output = (matrix.is_none() && ears.is_none()).then(|| OutputStage::new(&setup, rate, 2).expect("a valid setup"));
            let made = begun.elapsed().as_secs_f64() * 1e3;
            let delay = matrix.as_ref().map_or(0, |m| m.delay()) + output.as_ref().map_or(0, |o| o.delay()) + ears.as_ref().map_or(0, |e| e.delay());
            let n = (4 * delay).max(1 << 17);
            let mut best = f64::MAX;
            for _ in 0..9 {
                let mut x: Vec<f64> = (0..n).map(|i| 0.1 * ((i * i % 977) as f64 / 488.0 - 1.0)).collect();
                let mut y = x.clone();
                let begun = Instant::now();
                for (a, b) in x.chunks_mut(2048).zip(y.chunks_mut(2048)) {
                    if let Some(m) = &mut matrix {
                        m.process_in_place(&mut [&mut *a, &mut *b]);
                    }
                    if let Some(e) = &mut ears {
                        e.process(&mut [&mut *a, &mut *b]);
                    }
                    if let Some(o) = &mut output {
                        o.process(&mut [a, b]);
                    }
                }
                best = best.min(begun.elapsed().as_secs_f64() * 1e9 / (2 * n) as f64);
            }
            print!("{:>22}", format!("{best:.1}; {:.0} ms; {made:.0} ms", delay as f64 * 1e3 / rate as f64));
        }
        println!();
    }
    let _ = std::fs::remove_dir_all(&dir);
}
