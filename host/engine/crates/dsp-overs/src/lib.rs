// SPDX-License-Identifier: MIT
//! A limiter for loud masters: what passes full scale is moved above 20 kHz as far as it fits there, and only the rest turns the music down.
//! What to choose and why: `docs/dsp/overs.md`.
//!
//! ```
//! use dsp_overs::limiter::{Settings, UltrasonicLimiter};
//! let mut limiter = UltrasonicLimiter::new(705_600, 2, Settings::PCM);
//! let (mut left, mut right) = (vec![1.3; 8192], vec![0.2; 8192]);
//! limiter.process(&mut [&mut left, &mut right]);
//! assert!(left.iter().all(|x| *x <= 1.0));
//! ```
#![forbid(unsafe_code)]

mod finer;
mod level;
pub mod limiter;
pub mod pulse;
mod relief;

use dsp_api::{About, Cost, Kind, LinkedProcess, Registry};
use std::sync::Arc;

/// Puts `limiter-ultrasonic` into the registry.
pub fn register(registry: &mut Registry) {
    use limiter::{Settings, UltrasonicLimiter};
    registry.add_linked_process("limiter-ultrasonic", Arc::new(|s| Some(Box::new(UltrasonicLimiter::new(s.rate_hz, s.channels, Settings::PCM)) as Box<dyn LinkedProcess>)));
    registry.describe(Kind::Process, "limiter-ultrasonic",
        About::new("Limiter above hearing", "Keeps the most level of loud music: 0.3 dB lost on average. Adds ultrasound; hard bass hits can distort briefly. From 88.2 kHz up.", Cost::Low).measured_ns(10.0));
}
