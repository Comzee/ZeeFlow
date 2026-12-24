// SPDX-License-Identifier: MIT
//! What is known about the level of a track and its album, from its tags or from `analysis`.

use crate::units::gain_to_db;

/// Highest peak in dB re full scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Peak {
    /// Of the samples as stored; what most tags hold.
    Sample(f64),
    /// Of the waveform, between the samples too.
    True(f64),
}

/// Room left above a true peak. Two good filters can give the same track peaks that differ by this much; only a scan
/// through the filter in use (`analysis::Analyser::through`) knows better.
pub const TRUE_PEAK_MARGIN_DB: f64 = 0.3;

/// A sample peak says less: between the samples, 99 of 100 tracks go at most this much higher.
pub const SAMPLE_PEAK_MARGIN_DB: f64 = 3.0;

impl Peak {
    /// How far to turn down so that the waveform stays inside full scale; negative when there is room to spare.
    pub fn room_db(&self) -> f64 {
        match *self {
            Peak::Sample(db) => db + SAMPLE_PEAK_MARGIN_DB,
            Peak::True(db) => db + TRUE_PEAK_MARGIN_DB,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level { pub loudness_lufs: Option<f64>, pub peak: Option<Peak> }

/// Either half may be missing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TrackLevel { pub track: Option<Level>, pub album: Option<Level> }

/// ReplayGain 2 gains are relative to this loudness. ReplayGain 1 was set so that the two agree on average.
const REPLAYGAIN_LUFS: f64 = -18.0;

/// Opus gains are relative to EBU R 128's level, in steps of 1/256 dB.
const OPUS_LUFS: f64 = -23.0;

impl TrackLevel {
    /// Reads ReplayGain 1 and 2 and Opus R128 tags from any `key, value` list. What cannot be read is as good as absent.
    pub fn from_tags<'a>(tags: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let (mut gain, mut opus, mut peak) = ([None; 2], [None; 2], [None; 2]);
        let mut reference = REPLAYGAIN_LUFS;
        for (key, value) in tags {
            match key.trim().to_ascii_uppercase().as_str() {
                "REPLAYGAIN_TRACK_GAIN" => gain[0] = number(value, "DB"),
                "REPLAYGAIN_ALBUM_GAIN" => gain[1] = number(value, "DB"),
                "REPLAYGAIN_TRACK_PEAK" => peak[0] = peak_db(value),
                "REPLAYGAIN_ALBUM_PEAK" => peak[1] = peak_db(value),
                "REPLAYGAIN_REFERENCE_LOUDNESS" => reference = number(value, "LUFS").unwrap_or(REPLAYGAIN_LUFS),
                "R128_TRACK_GAIN" => opus[0] = value.parse::<i16>().ok(),
                "R128_ALBUM_GAIN" => opus[1] = value.parse::<i16>().ok(),
                _ => {}
            }
        }
        let level = |i: usize| {
            let loudness_lufs = gain[i].map(|g: f64| reference - g).or(opus[i].map(|g: i16| OPUS_LUFS - g as f64 / 256.0));
            (loudness_lufs.is_some() || peak[i].is_some()).then_some(Level { loudness_lufs, peak: peak[i] })
        };
        TrackLevel { track: level(0), album: level(1) }
    }
}

/// No honest gain or loudness is outside +-100 dB, so anything beyond is a damaged tag.
fn number(text: &str, unit: &str) -> Option<f64> {
    let text = text.trim().to_ascii_uppercase();
    let value: f64 = text.strip_suffix(unit).unwrap_or(&text).trim().parse().ok()?;
    (value.abs() <= 100.0).then_some(value)
}

fn peak_db(text: &str) -> Option<Peak> {
    let db = gain_to_db(text.trim().parse::<f64>().ok()?);
    (db.abs() <= 100.0).then_some(Peak::Sample(db))
}
