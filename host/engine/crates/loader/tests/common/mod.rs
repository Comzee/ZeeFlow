// SPDX-License-Identifier: MIT
#![allow(dead_code, unused_imports)]
pub mod flac;
pub mod server;

pub use flac::{Flac, Lies, Spec};
pub use server::{Gate, Reply, Server};

use engine_loader::{Budget, Cancel, Config, LoadError, Track, load_track};
use std::sync::Arc;
use std::time::Duration;

/// A config allowing exactly `origins`, with deadlines short enough for tests that wait for them.
pub fn config(origins: &[&str]) -> Config {
    let mut c = Config::new(origins).unwrap();
    c.connect_timeout = Duration::from_millis(500);
    c.header_timeout = Duration::from_millis(400);
    c.body_timeout = Duration::from_millis(600);
    c
}

pub fn load(cfg: &Config, uri: &str) -> Result<Track, LoadError> {
    load_track(cfg, uri, &Cancel::new(), &Budget::new(cfg.ram_budget_bytes))
}

/// The track's samples, interleaved, read through the consumer's own call.
pub fn read_all(t: &Track) -> Vec<i32> {
    let ch = t.format().channels as usize;
    let mut out = vec![0i32; t.frames() as usize * ch];
    let mut at = 0u64;
    // in odd-sized pieces, as a consumer would
    while (at as usize) < t.frames() as usize {
        let n = t.read(at, &mut out[at as usize * ch..(at as usize * ch + 1000 * ch).min(t.frames() as usize * ch)]);
        assert!(n > 0, "read stopped at frame {at}");
        at += n as u64;
    }
    out
}

pub fn arc(b: &[u8]) -> Arc<Vec<u8>> {
    Arc::new(b.to_vec())
}
