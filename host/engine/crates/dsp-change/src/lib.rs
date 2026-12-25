// SPDX-License-Identifier: MIT
//! Changes without a sound of their own.
//!
//! Whatever a listener changes (level, pause, place, track, filter), there is an old signal and a new one, and the player goes from the one to the
//! other. [`cross`] does that along one curve, [`way`]; [`Ear`] says how long it must take for the music at hand; [`Lead`] makes a way through the silence
//! beside music that begins or ends in the middle of a sound.
//!
//! **Never louder.** What [`cross`] gives lies between the old and the new sample, always. So two signals that keep to full scale give a third that does,
//! and a crossing that begins inside another crossing keeps to it too.
// SOURCE: own | figures and derivations: docs/dsp/quiet-changes.md, design/

mod curve;
mod edge;
mod length;

pub use curve::{cross, way};
pub use edge::Lead;
pub use length::{left_of, Ear, LONGEST_S};
