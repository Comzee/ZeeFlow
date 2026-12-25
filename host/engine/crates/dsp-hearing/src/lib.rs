// SPDX-License-Identifier: MIT
//! Two versions of the same music, finished words as the DAC gets them: is there a difference an ear could hear, where, and how
//! far from the threshold? And which gain makes them equally loud?
//!
//! The page is `docs/dsp/listening-test.md`, section "The hearing model"; the same formulas, written a second time and slowly, are in
//! `design/ear_reference.py`, and `tests/reference.rs` compares the two.
//!
//! **Three views, and the worst of them counts** ([`Heard::worst_db`]), because each is blind to something:
//!
//! | view | asks | blind to |
//! | --- | --- | --- |
//! | difference, long ([`Heard::noise`]) | would B - A be heard as a sound of its own beside the music? | nothing; but it takes a delay or a turn of phase for noise |
//! | difference, short ([`Heard::burst`]) | the same within 6 ms: a ring ahead of a drum beat | below 2 kHz |
//! | level ([`Heard::level`]) | does any band, or all of them together, get louder or softer? | phase |
//!
//! All of them lean to "could be heard": the threshold in quiet is 10 dB under the median of young ears, the music masks only what is
//! 25 dB under it in the same band, and the level view is a listener who tells 0.2 dB apart.

pub mod check;
mod ear;
pub use ear::{Ear, Heard, Spot};
