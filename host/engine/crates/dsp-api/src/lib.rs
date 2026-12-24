// SPDX-License-Identifier: MIT
//! What the host's DSP parts agree on.
//!
//! [`api`] holds the shared types. [`registry`] holds the list of parts a program has, each under the name its config file
//! uses. A new filter, dither, modulator or process is a crate of its own that depends on this one and has a function
//! `register(&mut Registry)`; the host program calls it, and nothing else changes.
//!
//! Conventions: a sample value of +-1.0 is digital full scale. Audio is `f64`, one object per channel. Rates are whole Hz.
//! DSD is 1 bit per sample, packed 8 to a byte, first sample in the highest bit; a 1 is +1, a 0 is -1. A PCM level of
//! 0 dBFS becomes 50 % modulation in DSD.

pub mod api;
pub mod registry;

pub use api::*;
pub use registry::{About, Cost, Group, Kind, Registry, Setup, Sources, UnknownPart};
