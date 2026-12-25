// SPDX-License-Identifier: MIT
//! Gives back what clipping took from a master. What it does, its price and how it works: `docs/dsp/rebuild-peaks.md`; measurements, studies and what
//! was tried: `docs/dsp/rebuild-peaks-notes.md`.
//!
//! [`stream::RebuildPeaks`] is the process. [`tops`] finds what was cut, [`curve`] what was rounded, [`frame`] says what the music was like there, and
//! [`choice`] which of two models of it to believe.

pub mod choice;
pub mod curve;
mod dense;
pub mod frame;
mod normal;
pub mod stream;
pub mod tops;

pub use stream::{Evidence, RebuildPeaks, Tally};

use dsp_api::{About, Cost, Kind, Process, Registry};
use std::sync::Arc;

/// Registers `rebuild-peaks`. It must see the samples of the file, never those behind a filter: there no top is flat any more. In the single bits of DSD
/// there is nothing it could look for.
pub fn register(registry: &mut Registry) {
    registry.add_process("rebuild-peaks", Arc::new(|s| RebuildPeaks::supports(s.rate_hz).then(|| (0..s.channels).map(|_| Box::new(RebuildPeaks::new(s.rate_hz)) as Box<dyn Process>).collect())));
    registry.describe(
        Kind::Process,
        "rebuild-peaks",
        About::new(
            "Rebuild cut and rounded peaks",
            "For masters that were clipped, hard or rounded, also when turned down or equalised afterwards: the repair to try first. Costs much work and a wait of 1.7 s, and peaks rise up to 6 dB over full scale: turn the volume down that much. May also change a distorted guitar, synthesizer or tube organ that plays alone.",
            Cost::High,
        )
        .offers(|_, hz| RebuildPeaks::supports(hz))
        .source_only()
        .idle_elsewhere()
        .measured_ns(5000.0), // the hardest music, at 44.1 kHz; fewer at higher rates: a file of twice the rate takes about as much time a second
    );
}
