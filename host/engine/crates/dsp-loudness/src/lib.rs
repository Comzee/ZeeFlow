// SPDX-License-Identifier: MIT
//! A volume that keeps the balance of music when it is turned down.
//!
//! Played softer than it was mixed, music loses its bass first and then its top: the ear needs more level there to hear
//! anything. This stage takes the place of the volume and gives back what is lost, no more than that, below one volume
//! that the listener has called right (the *reference*). At and above it, it is the plain volume, bit for bit.
//!
//! ```text
//! x -+---------------------- x g --+--> out        g    the volume
//!    +- low-pass 30 Hz ----- x l --+               l, h follow from the volume alone
//!    +- high-pass 8 kHz ----- x h --+               g, l, h move together, sample by sample
//! ```
//!
//! **It cannot be too loud.** The filters never change, only the three gains do. The absolute sums of the impulse responses of
//! the three ways are 1, 1 and at most 2.622. So no sample is larger than `g + l + 2.622 h` times the largest input, for any
//! signal and at any moment, and [`Curve::gains`] keeps that sum under the ceiling at every volume. A change goes from one
//! set of gains to another along a line, and on a line between two points under a plane every point is under it.
//!
//! ```
//! use dsp_api::{Level, VolumeStage};
//! let mut volume = dsp_loudness::Stage::new(48_000);
//! volume.jump(Level { volume_db: -35.0, reference_db: Some(-15.0), ceiling_db: 0.0 });
//! let mut block = vec![0.25; 4800];
//! volume.process(&mut block);
//! volume.set(Level { volume_db: 0.0, reference_db: Some(-15.0), ceiling_db: 0.0 }); // the boost leaves as the volume comes
//! volume.process(&mut block);
//! ```
//!
//! What it does for music, and for whom it is wrong: docs/dsp/loudness.md.

mod curve;
mod stage;

pub use curve::Curve;
pub use stage::Stage;

use dsp_api::{Registry, VolumeStage};
use std::sync::Arc;

pub fn register(registry: &mut Registry) {
    registry.set_volume_stage(Arc::new(|s| (s.rate_hz >= MIN_RATE_HZ).then(|| (0..s.channels).map(|_| Box::new(Stage::new(s.rate_hz)) as Box<dyn VolumeStage>).collect())));
}

/// Below this rate the upper filter has no room.
pub const MIN_RATE_HZ: u32 = 32_000;
