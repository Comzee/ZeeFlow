// SPDX-License-Identifier: MIT
//! Everything a player does on purpose to the tone and the routing of its channels: equaliser, room and headphone
//! correction, channel matrix, cross-feed, loudness. A short text describes it ([`setup`]); what to choose and why:
//! `docs/dsp/tone.md`.
//!
//! Three safety rules hold everywhere: a filter that cannot come to rest is refused; no steady tone leaves a stage louder than
//! full scale unless the user says `trim=off`, and how much was taken off is told; every change while music runs is a fade.
//!
//! [`register`] puts setups into the host's list of processes.
//!
//! * [`section`]: parametric EQ sections designed from their analog curves.
//! * [`biquad`]: the running filter, accurate at 20 Hz and 49 MHz alike.
//! * [`phase`]: turns sections into FIR filters of minimum or linear phase, with a limit on pre-ringing.
//! * [`ir`], [`wav`]: impulse responses from files, moved to any rate, with or without extension above their own band.
//! * [`setup`]: the text format; [`matrix`]: the engine it describes; [`output`]: what runs at the output rate.
//! * [`ears`]: the way to a headphone, with [`stage`] (as if from loudspeakers), [`headphone`] (its correction) and [`alike`] (equal loudness).
//! * [`timed`]: another stage, nearer in time and with more colour at the sides, and a correction that keeps the level.
//! * [`crossfeed`], [`loudness`], [`correction`], [`delay`], [`eqfile`], [`testtone`]: one job each.

pub mod alike;
pub mod biquad;
pub mod correction;
pub mod crossfeed;
pub mod delay;
pub mod ears;
pub mod eqfile;
mod fft;
pub mod headphone;
mod host;
pub mod ir;
pub mod loudness;
pub mod matrix;
pub mod output;
pub mod phase;
pub mod section;
pub mod setup;
pub mod stage;
pub mod testtone;
pub mod timed;
pub mod wav;

pub use host::{AllChannels, ChannelStage, all_channels, channels, register, register_stages};

/// What went wrong, in words meant for the user.
#[derive(Clone, Debug, PartialEq)]
pub struct Error(pub String);
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;
pub(crate) fn err<T>(message: impl Into<String>) -> Result<T> {
    Err(Error(message.into()))
}

/// A text file from any program: UTF-8, or UTF-16 if it says so by its first two bytes.
// SOURCE: common | byte order marks FF FE, FE FF and EF BB BF (The Unicode Standard)
pub(crate) fn read_text(path: &std::path::Path) -> Result<String> {
    let bytes = std::fs::read(path).or_else(|e| err(format!("{}: {e}", path.display())))?;
    let wide = |unit: fn([u8; 2]) -> u16| String::from_utf16_lossy(&bytes.chunks_exact(2).map(|b| unit([b[0], b[1]])).collect::<Vec<_>>());
    Ok(match bytes[..] {
        [0xFF, 0xFE, ..] => wide(u16::from_le_bytes),
        [0xFE, 0xFF, ..] => wide(u16::from_be_bytes),
        _ => String::from_utf8_lossy(&bytes).into_owned(),
    })
}
/// The text without the byte order mark that Windows programs put in front of its first word.
pub(crate) fn unmarked(text: &str) -> &str {
    text.trim_start_matches('\u{feff}')
}

/// Decibels to a factor.
pub fn from_db(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}
/// A factor to decibels.
pub fn to_db(x: f64) -> f64 {
    20.0 * x.log10()
}

/// The largest sample taken seriously: +120 dBFS. NaN, infinity and anything larger become silence, so that no
/// filter state can ever be poisoned. So does what is too small to be anything (-4000 dBFS): numbers without their full
/// precision make a processor up to a hundred times slower.
// SOURCE: own | docs/dsp/tone-notes.md "Safety while running" (the values only have to be far above any real signal and far below overflow)
pub const SAMPLE_LIMIT: f64 = 1e6;
pub(crate) const NOTHING: f64 = 1e-200;
#[inline(always)]
pub(crate) fn clean(x: f64) -> f64 {
    if (NOTHING..=SAMPLE_LIMIT).contains(&x.abs()) {
        x
    } else {
        0.0
    }
}

/// A fade from 0 to 1 for t from 0 to 1 without a corner or a jump in curvature at either end.
// SOURCE: common | quintic "smootherstep" 10 t^3 - 15 t^4 + 6 t^5 (K. Perlin's noise function)
// SOURCE: own | chosen over a straight line and the cubic: residue of a fast volume change in docs/dsp/tone-notes.md "Loudness"
fn ease(t: f64) -> f64 {
    t * t * t * (10.0 + t * (6.0 * t - 15.0))
}

/// A FIR filter as a running process, by the engine's convolver. Its delay is the filter's own `lead` and the time a
/// transform needs to collect its block.
pub(crate) fn convolver(h: &ir::Ir) -> Result<Box<dyn dsp_api::Process>> {
    // SOURCE: own | 0.2 s at most: what the user switches is heard that much later; docs/dsp/tone-notes.md "Speed"
    convolver_in_blocks(h, h.rate as usize / 5)
}
pub(crate) fn convolver_in_blocks(h: &ir::Ir, most: usize) -> Result<Box<dyn dsp_api::Process>> {
    let fir = dsp_api::Fir { name: "tone", up: 1, down: 1, centre: h.lead as f64, taps: h.taps.clone(), phase: dsp_api::Phase::Intermediate };
    let options = dsp_convolver::Options { max_block: Some(most.max(64)), ..Default::default() };
    dsp_convolver::processes(&fir, 1, &options).and_then(|mut p| p.pop()).ok_or(Error("a filter came out with values that are not numbers".into()))
}

/// The most that is taken off to keep a setup below full scale. Whoever needs more has made a mistake.
// SOURCE: own | docs/dsp/tone-notes.md "The matrix and its headroom"
pub(crate) const MOST_TRIM_DB: f64 = 60.0;
/// The gain in dB, 0 or less, that brings a peak of `need_db` down to full scale.
pub(crate) fn trim_for(need_db: f64) -> Result<f64> {
    // SOURCE: own | under a thousandth of a dB nothing is touched, so that a plain copy stays a copy, bit for bit
    if need_db < 1e-3 {
        Ok(0.0)
    } else if need_db <= MOST_TRIM_DB {
        Ok(-need_db)
    } else {
        err(format!("the filters and gains raise a tone by {need_db:.0} dB; that cannot be meant"))
    }
}
