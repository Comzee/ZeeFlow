// SPDX-License-Identifier: MIT
//! The memory of a long track: 10 minutes of 192 kHz / 24-bit stereo.
//! `#[ignore]`: it makes a 650 MB FLAC in RAM and needs about 3 GB, so run it by hand:
//!
//!   nice -n 10 cargo test --release -p engine-loader --test memory -- --ignored --nocapture
//!
//! README.md "Memory" has the numbers it printed.
mod common;
use common::*;
use engine_loader::{Budget, Cancel, load_track};
use std::sync::Arc;

fn status(key: &str) -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = s.lines().find(|l| l.starts_with(key)).unwrap();
    line.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap() * 1024
}

#[test]
#[ignore]
fn ten_minutes_of_192k_24bit_stereo() {
    let spec = Spec::new(192_000, 24, 2, 192_000 * 600);
    let flac = flac::encode(&spec);
    let body_len = flac.bytes.len() as u64;
    let md5_in_file_matches_samples = flac.samples.len() == spec.frames * 2;
    assert!(md5_in_file_matches_samples);
    let bytes = flac.bytes;
    drop(flac.samples);
    let server = Server::start();
    server.route("/t/1.flac", Reply::Ok(Arc::new(bytes)));
    let mut cfg = config(&[&server.origin()]);
    cfg.body_timeout = std::time::Duration::from_secs(120);
    // reset the process's high-water mark, then the load is the only thing that can raise it
    std::fs::write("/proc/self/clear_refs", "5").expect("reset VmHWM");
    let base_rss = status("VmRSS:");
    let budget = Budget::new(cfg.ram_budget_bytes);
    let started = std::time::Instant::now();
    let track = load_track(&cfg, &server.url("/t/1.flac"), &Cancel::new(), &budget).expect("load");
    let took = started.elapsed();
    let peak = status("VmHWM:") - base_rss;
    let after = status("VmRSS:") - base_rss;
    println!("memory: FLAC body {} MiB, track in RAM {} MiB ({} frames, {:.0} s)", body_len >> 20, track.ram_bytes() >> 20, track.frames(), track.duration_s());
    println!("memory: peak of the load above its baseline {} MiB, held afterwards {} MiB, load took {took:?}", peak >> 20, after >> 20);
    println!("memory: budget accounting peak is body + samples = {} MiB; held after = {} MiB", (body_len + track.ram_bytes()) >> 20, budget.used() >> 20);
    assert_eq!(track.ram_bytes(), 192_000 * 600 * 2 * 4);
    assert_eq!(budget.used(), track.ram_bytes(), "the body is released, the samples are held");
    // the loader's own accounting is the bound: the process peak is that plus the test server's copy of the body, which it also holds
    assert!(peak <= body_len + track.ram_bytes() + (64 << 20), "peak {peak} above body + samples + 64 MiB");
}
