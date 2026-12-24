// SPDX-License-Identifier: MIT
//! Helper threads sleep while no music is fed: a pause costs no processor time. In a file of its own, because it reads the
//! processor time of the whole process.
#![cfg(target_os = "linux")]

use dsp_api::{Fir, Phase};
use dsp_fast_fir::{Settings, convolver};
use std::time::Duration;

/// Processor time of all threads so far, in seconds.
// SOURCE: public | proc(5): the first number of /proc/PID/task/TID/schedstat is the time on the processor in ns
fn processor_time() -> f64 {
    let tasks = std::fs::read_dir("/proc/self/task").unwrap();
    let times = tasks.filter_map(|t| std::fs::read_to_string(t.ok()?.path().join("schedstat")).ok());
    times.map(|t| t.split(' ').next().unwrap().parse::<f64>().unwrap() * 1e-9).sum()
}

#[test]
fn helpers_sleep_during_a_pause() {
    let taps: Vec<f64> = (0..20_000).map(|i| 1.0 / (1.0 + i as f64)).collect();
    let fir = Fir { name: "test", up: 4, down: 1, taps, centre: 0.0, phase: Phase::Minimum };
    let settings = Settings { plan: Some("save:1024:512:1".parse().unwrap()), threads: 3, ..Settings::default() };
    let mut channel = convolver(settings)(&fir, 1).unwrap().pop().unwrap();
    let mut output = Vec::new();
    channel.process(&[0.1; 40_960], &mut output);
    assert!(!output.is_empty());
    std::thread::sleep(Duration::from_millis(50));
    let before = processor_time();
    assert!(before > 0.0, "no processor time can be read here");
    std::thread::sleep(Duration::from_millis(500));
    let used = processor_time() - before;
    println!("processor time in a pause of 500 ms: {:.2} ms", used * 1e3);
    assert!(used < 0.05, "{used} s of processor time in a pause of 0.5 s");
}
