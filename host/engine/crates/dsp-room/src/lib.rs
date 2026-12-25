// SPDX-License-Identifier: MIT
//! Room correction from measurements, by the player itself. Give it a folder with impulse responses or recorded sweeps of both
//! loudspeakers at 3 to 12 places around the seat; it gives back a tone setup (`docs/dsp/tone-setups.md`) that the host loads, and
//! a report of what it did and what it left alone. What to choose and why: `docs/dsp/room.md`.
//!
//! It corrects the bass only, and there what is the same at every place: resonances by their poles, so that they stop ringing, and
//! the broad shape of the level. It works while nothing plays and never touches the audio path; the filters are ordinary bands.
//!
//! * [`sweep`]: the test file, and how a recording of it becomes a response.
//! * [`measure`]: reads a folder and doubts what is in it.
//! * [`spectrum`], [`poles`]: the bass on one grid, and the resonances in it.
//! * [`target`], [`solve`]: what a good correction is, and how it is found.
//! * [`design`]: all of it together, with a check at places that were kept back.

pub mod algebra;
mod design;
pub mod measure;
pub mod poles;
mod report;
pub mod solve;
pub mod spectrum;
pub mod sweep;
pub mod target;

pub use design::{Checked, Correction, design};
use std::path::{Path, PathBuf};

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

/// Whether the files of left and right count time from the same moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Timing {
    #[default]
    Auto,
    Same,
    Unknown,
}

#[derive(Clone, Debug)]
pub struct Options {
    /// Where the loudspeakers end, in Hz (their data sheet's -3 dB point). Without it the curves are asked, which is less sure.
    pub low: Option<f64>,
    /// Nothing above this many hertz is corrected.
    pub high: f64,
    /// The most that is added anywhere, in dB. 0: cuts only.
    pub boost: f64,
    /// Wanted extra bass in dB, as a gentle shelf.
    pub bass: f64,
    /// Wanted curve: lines of Hz and dB.
    pub target: Option<PathBuf>,
    pub microphone: Option<PathBuf>,
    pub timing: Timing,
    /// Free bands for each loudspeaker, besides those for resonances.
    pub bands: usize,
    /// Even out a slope of the direct sound from 1 to 8 kHz with one shelf.
    pub tilt: bool,
}
impl Default for Options {
    fn default() -> Options {
        Options { low: None, high: 285.0, boost: 3.0, bass: 0.0, target: None, microphone: None, timing: Timing::Auto, bands: 6, tilt: false }
    }
}

impl Options {
    /// Takes settings written as `low=45`, `boost=0`; file names count from `folder`.
    pub fn parse<S: AsRef<str>>(words: &[S], folder: &Path) -> Result<Options> {
        let mut o = Options::default();
        for word in words {
            let word = word.as_ref();
            let Some((key, value)) = word.split_once('=') else { return err(format!("\"{word}\": settings are written as low=45")) };
            let number = |lo: f64, hi: f64| match value.trim_end_matches("Hz").trim_end_matches("dB").parse::<f64>() {
                Ok(v) if (lo..=hi).contains(&v) => Ok(v),
                _ => err(format!("{word}: a number from {lo} to {hi} is needed")),
            };
            match key {
                "low" => o.low = Some(number(10.0, 120.0)?),
                "high" => o.high = number(80.0, 300.0)?,
                "boost" => o.boost = number(0.0, 6.0)?,
                "bass" => o.bass = number(0.0, 6.0)?,
                "bands" => o.bands = number(2.0, 16.0)? as usize,
                "target" => o.target = Some(folder.join(value)),
                "mic" => o.microphone = Some(folder.join(value)),
                "timing" => o.timing = match value {
                    "auto" => Timing::Auto,
                    "same" => Timing::Same,
                    "unknown" => Timing::Unknown,
                    _ => return err(format!("{word}: auto, same or unknown are possible")),
                },
                "tilt" => o.tilt = match value {
                    "yes" => true,
                    "no" => false,
                    _ => return err(format!("{word}: yes or no are possible")),
                },
                _ => return err(format!("{word}: there is no such setting; low, high, boost, bass, bands, target, mic, timing and tilt are possible")),
            }
        }
        Ok(o)
    }
}

/// Reads the folder and makes the correction.
pub fn correct(folder: &Path, options: &Options) -> Result<Correction> {
    design(&measure::read(folder, options)?, options)
}

/// The same with settings as words, and the result written into the folder: `room.tone` and `room-report.txt`. A setup that is
/// already there is kept as `room.old.tone`.
pub fn correct_folder<S: AsRef<str>>(folder: &Path, settings: &[S]) -> Result<Correction> {
    let made = correct(folder, &Options::parse(settings, folder)?)?;
    let named = |f: &str| folder.join(f);
    let io = |e: std::io::Error| Error(format!("{}: {e}", folder.display()));
    if named("room.tone").exists() {
        std::fs::rename(named("room.tone"), named("room.old.tone")).map_err(io)?;
    }
    std::fs::write(named("room.tone"), &made.tone).map_err(io)?;
    std::fs::write(named("room-report.txt"), &made.report).map_err(io)?;
    Ok(made)
}
