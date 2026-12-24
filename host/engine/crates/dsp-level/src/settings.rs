// SPDX-License-Identifier: MIT
//! From what the user sets, and what is known about the track, to one gain factor.

use crate::loudness::TrackLevel;
use crate::units::db_to_gain;

/// What the output runs. The levels of the two differ in most converters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Output { Pcm, Dsd }

/// How the volume is set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VolumeMode {
    /// A knob between two ends. Equal ends make a fixed volume.
    Range { min_db: f64, max_db: f64 },
    /// A fixed volume about 3 dB down: room for the peaks between the samples of most music.
    FixedUsual,
    /// About 6 dB down, for heavily clipped music.
    FixedExtra,
    /// No level stage at all: gain exactly 1, whatever else is set. Only mute still works.
    Bypass,
}

/// Peaks between the samples of a 16 times oversampled output, which a converter may still find.
const BETWEEN_OUTPUT_SAMPLES_DB: f64 = 0.042;

impl VolumeMode {
    /// The usual pair of settings boxes: both ends 0 means bypass.
    pub fn from_ends(min_db: f64, max_db: f64) -> Self {
        // SOURCE: own | docs/dsp/level-notes.md "Incomplete tags". Preserve a broken endpoint until the gain check.
        if min_db == 0.0 && max_db == 0.0 {
            VolumeMode::Bypass
        } else if min_db > max_db {
            VolumeMode::Range { min_db: max_db, max_db: min_db }
        } else {
            VolumeMode::Range { min_db, max_db }
        }
    }

    /// The volume in force when the knob stands at `asked_db`.
    pub fn db(&self, asked_db: f64) -> f64 {
        match *self {
            // SOURCE: own | docs/dsp/level-notes.md "Incomplete tags". A damaged range must not select full volume.
            VolumeMode::Range { min_db, max_db } if !min_db.is_finite() || !max_db.is_finite() => f64::NEG_INFINITY,
            VolumeMode::Range { min_db, max_db } => asked_db.max(min_db).min(max_db),
            // The tone at a quarter of the sample rate, the classic worst case, peaks at sqrt(2) times its samples.
            VolumeMode::FixedUsual => -10.0 * 2f64.log10() - BETWEEN_OUTPUT_SAMPLES_DB,
            VolumeMode::FixedExtra => -20.0 * 2f64.log10() - BETWEEN_OUTPUT_SAMPLES_DB,
            VolumeMode::Bypass => 0.0,
        }
    }
}

/// Which loudness figure steers the gain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Adaptive {
    Off,
    /// Every track equally loud.
    Track,
    /// Every album equally loud; tracks keep their places in it.
    Album,
}

/// The most a quiet track is turned up. No more is needed for music at -30 LUFS, and a damaged tag may ask for 100 dB.
pub const MOST_RAISE_DB: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LevelSettings {
    pub mode: VolumeMode,
    pub volume_db: f64,
    pub mute: bool,
    pub invert: bool,
    /// Added when the output is PCM, so that PCM and DSD play equally loud. See `DAC_COMPENSATION`.
    pub pcm_compensation_db: f64,
    pub adaptive: Adaptive,
    pub target_lufs: f64,
    /// Gain for a track of unknown loudness while `adaptive` is on.
    pub unknown_db: f64,
    /// Turn a track down, and no further than needed, when its known peak would pass full scale. The number is
    /// extra room in dB for what the chain does to peaks (`advice::Chain::extra_db`). None: leave it to the limiter.
    pub guard_extra_db: Option<f64>,
}

impl Default for LevelSettings {
    fn default() -> Self {
        LevelSettings {
            mode: VolumeMode::Range { min_db: -60.0, max_db: 0.0 },
            volume_db: -3.0,
            mute: false,
            invert: false,
            pcm_compensation_db: 0.0,
            adaptive: Adaptive::Off,
            target_lufs: -18.0,
            // The gain the median track needs, so that an unknown one does not stand out.
            unknown_db: -6.3,
            guard_extra_db: Some(0.0),
        }
    }
}

impl LevelSettings {
    /// The factor for `volume::Volume::set_gain`: always finite, negative when polarity is inverted.
    pub fn gain(&self, output: Output, track: &TrackLevel) -> f64 {
        if self.mute { return 0.0; }
        if self.mode == VolumeMode::Bypass { return 1.0; }

        // SOURCE: own | docs/dsp/level-notes.md "Incomplete tags". A peak-only tag cannot supply a loudness.
        let (first, other) = match self.adaptive {
            Adaptive::Track => (track.track, track.album),
            Adaptive::Album | Adaptive::Off => (track.album, track.track),
        };
        let loudness = first.and_then(|l| l.loudness_lufs).or_else(|| other.and_then(|l| l.loudness_lufs));
        let peak = first.and_then(|l| l.peak).or_else(|| other.and_then(|l| l.peak));

        let mut db = self.mode.db(self.volume_db);
        if output == Output::Pcm { db += self.pcm_compensation_db; }
        if self.adaptive != Adaptive::Off {
            let change = loudness.map_or(self.unknown_db, |l| self.target_lufs - l);
            // SOURCE: own | docs/dsp/level-notes.md "Incomplete tags". Reject infinities before capping boosts.
            if !change.is_finite() { return 0.0; }
            db += change.min(MOST_RAISE_DB);
        }
        // A setting or a figure that is no number: silence, also when the guard below would find a gain.
        if !db.is_finite() { return 0.0; }

        if let Some(extra) = self.guard_extra_db {
            if let Some(peak) = peak {
                // SOURCE: own | docs/dsp/level-notes.md "Incomplete tags". Extra headroom can only add protection.
                if !extra.is_finite() || !peak.room_db().is_finite() { return 0.0; }
                db = db.min(-peak.room_db() - extra.max(0.0));
            }
        }
        let gain = db_to_gain(db);
        let gain = if gain.is_finite() { gain } else { 0.0 };
        if self.invert { -gain } else { gain }
    }
}

/// Published differences between DSD and PCM level: family, then the compensation in dB, or the two ends of its range
/// where it depends on the chip's settings. Texas Instruments / Burr-Brown chips are not listed because it depends on the analogue
/// filter chosen. Anything can be measured: play a 0 dBFS PCM sine, then the same sine as DSD at 50 % modulation,
/// and enter the DSD level minus the PCM level.
pub const DAC_COMPENSATION: &[(&str, f64, f64)] = &[
    ("AKM AK4490", -3.5, -3.5),
    ("AKM AK4493", -3.5, -1.0),
    ("AKM AK4499", -4.1, -4.1),
    ("AKM AK4499EX", -3.0, -3.0),
    ("Cirrus Logic", -3.0, -3.0),
    ("ESS Sabre", 0.0, 0.0),
    ("ROHM BD34352", -5.25, -5.25),
    ("Holo Audio", -6.0, -6.0),
    ("Denafrips", -3.2, -3.2),
    ("Merging Hapi", -0.6, -0.6),
];
