// SPDX-License-Identifier: MIT
//! Library analysis: everything about a track in one pass, and albums from their tracks.

use crate::band::{LongSpectrum, Top};
use crate::cleanup::CleanupFilter;
use crate::clip::{ClipFinder, Limiting, PileUp};
use crate::dsp::{db, db_power, sane};
use crate::edge::{EdgeCounter, NEEDS_APODIZING};
use crate::loudness::Loudness;
use crate::truepeak::TruePeak;

/// What the scan of one track found. Levels in dBFS, None for silence or too short a track.
#[derive(Clone, Debug)]
pub struct Report {
    pub rate: u32,
    pub channels: usize,
    pub frames: u64,
    pub true_peak_db: f64,
    pub sample_peak_db: f64,
    /// RMS of the whole track, loudest channel; a full-scale sine reads -3.01.
    pub rms_db: f64,
    /// RMS of the loudest 50 ms.
    pub peak_rms_db: f64,
    pub integrated_lufs: Option<f64>,
    pub range_lu: Option<f64>,
    pub max_momentary_lufs: f64,
    pub max_short_term_lufs: f64,
    /// Incidents at the band edge, busiest channel and edge. Over 10: use an apodizing filter.
    pub incidents: u64,
    /// The edge they were found at, Hz.
    pub incident_edge_hz: f64,
    pub top: Top,
    pub rising_noise: bool,
    /// Cut-off tops and the samples in them, all channels.
    pub clipped_runs: u64,
    pub clipped_samples: u64,
    pub limiting: Option<Limiting>,
    /// Shortest whole-number word that holds every sample; None if only floating point does.
    pub word_bits: Option<u32>,
    /// Largest mean value of a channel: a converter's DC offset.
    pub dc: f64,
    /// Samples that were not numbers, or absurd. They are read as silence.
    pub bad_samples: u64,
}

impl Report {
    pub fn needs_apodizing(&self) -> bool {
        self.incidents > NEEDS_APODIZING
    }

    /// The edge at which [`crate::edge_repair::EdgeRepair`] has something to remove. None if the band ends with the
    /// notch of a filter that folds nothing: what lies up there is music. For an upsampled file the notch of the old
    /// edge is not examined, so the repair is not proposed. SOURCE: own | docs/dsp/source-care-notes.md "Edge repair"
    pub fn folded_edge(&self) -> Option<f64> {
        (self.top == Top::Open).then_some(self.incident_edge_hz)
    }

    /// Gain in dB that brings the track to a loudness without letting its true peak pass a ceiling.
    /// SOURCE: public | ReplayGain 2.0 as in rsgain (-18 LUFS), https://github.com/complexlogic/rsgain
    pub fn gain_db(&self, target_lufs: f64, ceiling_dbtp: f64) -> Option<f64> {
        self.integrated_lufs.map(|l| (target_lufs - l).min(ceiling_dbtp - self.true_peak_db))
    }

    /// A clean-up filter worth trying, and only then: a suggestion for the listener, never a silent change.
    pub fn suggested_cleanup(&self) -> Option<CleanupFilter> {
        match self.top {
            Top::Upsampled { from_hz } if from_hz <= 48_000.0 => Some(CleanupFilter::Edge20Linear),
            Top::Upsampled { from_hz } if from_hz <= 96_000.0 => Some(CleanupFilter::Band2x),
            Top::Upsampled { from_hz } if from_hz <= 192_000.0 => Some(CleanupFilter::Band4x),
            Top::Upsampled { .. } => Some(CleanupFilter::Band8x),
            _ if self.rising_noise => Some(CleanupFilter::Soft50),
            _ => None,
        }
    }
}

struct Channel {
    true_peak: TruePeak,
    edge: EdgeCounter,
    clip: ClipFinder,
    pile: PileUp,
    square: f64,
    sum: f64,
    squares: Vec<f64>,
    window_square: f64,
    window_fill: usize,
    peak_window: f64,
}

/// Feed a track in blocks of any size, then [`Scan::finish`].
pub struct Scan {
    rate: u32,
    channels: Vec<Channel>,
    loudness: Loudness,
    spectrum: LongSpectrum,
    window: usize,
    frames: u64,
    word: usize,
    bad: u64,
}

const WORDS: [Option<u32>; 5] = [Some(16), Some(20), Some(24), Some(32), None];

impl Scan {
    pub fn new(rate: u32, channels: usize) -> Self {
        // SOURCE: own | docs/dsp/source-care-notes.md "Meter boundaries". One sliding 50 ms window per channel.
        let window = (rate as usize / 20).max(1);
        let channel = || Channel {
            true_peak: TruePeak::new(),
            edge: EdgeCounter::new(rate),
            clip: ClipFinder::new(rate),
            pile: PileUp::new(rate),
            square: 0.0,
            sum: 0.0,
            squares: vec![0.0; window],
            window_square: 0.0,
            window_fill: 0,
            peak_window: 0.0,
        };
        Scan {
            rate,
            channels: (0..channels).map(|_| channel()).collect(),
            loudness: Loudness::new(rate, &Loudness::weights(channels)),
            spectrum: LongSpectrum::new(rate, channels),
            // "true peak RMS" read as the loudest 50 ms. SOURCE: own | docs/dsp/source-care-notes.md "Levels and displays"
            window,
            frames: 0,
            word: 0,
            bad: 0,
        }
    }

    /// One slice per channel, all of one length.
    pub fn push(&mut self, block: &[&[f64]]) {
        self.frames += block.first().map_or(0, |b| b.len()) as u64;
        self.loudness.push(block);
        self.spectrum.push(block);
        for (c, x) in self.channels.iter_mut().zip(block) {
            c.true_peak.push(x);
            c.edge.push(x, |_| {});
            c.clip.push(x, |_| {});
            c.pile.push(x);
            for &raw in x.iter() {
                let v = sane(raw);
                self.bad += (v != raw) as u64;
                while WORDS[self.word].is_some_and(|b| (v * 2f64.powi(b as i32 - 1)).fract() != 0.0) {
                    self.word += 1;
                }
                c.square += v * v;
                c.sum += v;
                // SOURCE: own | docs/dsp/source-care-notes.md "Meter boundaries". Sum two disjoint prefixes, no subtraction.
                c.squares[c.window_fill] = v * v;
                c.window_square += v * v;
                c.window_fill += 1;
                let rest = c.squares.get(c.window_fill).copied().unwrap_or(0.0);
                c.peak_window = c.peak_window.max(c.window_square + rest);
                if c.window_fill == self.window {
                    let mut suffix = 0.0;
                    for v in c.squares.iter_mut().rev() {
                        suffix += *v;
                        *v = suffix;
                    }
                    (c.window_fill, c.window_square) = (0, 0.0);
                }
            }
        }
    }

    /// Per-channel indications summed at the busiest edge. Two identical channels
    /// each contribute a count. The report keeps the busiest single-channel count.
    // SOURCE: own | docs/dsp/source-care-notes.md "Counter inputs". Two ways to count simultaneous occasions.
    pub fn channel_incidents(&self) -> u64 {
        let Some(first) = self.channels.first() else { return 0 };
        first.edge.counts().enumerate().map(|(i, _)| {
            self.channels.iter().filter_map(|c| c.edge.counts().nth(i)).map(|(_, n)| n).sum()
        }).max().unwrap_or(0)
    }

    pub fn finish(mut self) -> (Report, Loudness) {
        self.channels.iter_mut().for_each(|c| c.true_peak.finish());
        let most = |f: &dyn Fn(&Channel) -> f64| self.channels.iter().map(f).fold(0.0, f64::max);
        let n = self.frames.max(1) as f64;
        let busiest = self.channels.iter().flat_map(|c| c.edge.counts()).fold((self.rate as f64 / 2.0, 0), |a, b| if b.1 > a.1 { b } else { a });
        // Full to the edge, yet hardly a sudden sound gets there: that is steady noise, and it tells nothing of a filter.
        // SOURCE: own | docs/dsp/source-care-notes.md "The counter"
        let top = match self.spectrum.top() {
            Top::Open if busiest.1 <= NEEDS_APODIZING => Top::Unknown,
            top => top,
        };
        // Clipping crowds the peaks at one level too; there the cut-off tops say more, and `Declip` is the remedy.
        // A limiter has one ceiling for all channels, and the quieter channel may not reach it: take the highest.
        // SOURCE: own | docs/dsp/source-care-notes.md "Limited masters"
        let limited = self.channels.iter().filter(|c| !c.clip.is_proven()).filter_map(|c| c.pile.limiting());
        let limiting = limited.max_by(|a, b| a.ceiling.total_cmp(&b.ceiling));
        let report = Report {
            rate: self.rate,
            channels: self.channels.len(),
            frames: self.frames,
            true_peak_db: db(most(&|c| c.true_peak.peak())),
            sample_peak_db: db(most(&|c| c.true_peak.sample_peak())),
            rms_db: db_power(most(&|c| c.square) / n),
            peak_rms_db: db_power(most(&|c| c.peak_window) / n.min(self.window as f64)),
            integrated_lufs: self.loudness.integrated(),
            range_lu: self.loudness.range(),
            max_momentary_lufs: self.loudness.max_momentary(),
            max_short_term_lufs: self.loudness.max_short_term(),
            incidents: busiest.1,
            incident_edge_hz: busiest.0,
            top,
            rising_noise: self.spectrum.rising_noise(),
            clipped_runs: self.channels.iter().map(|c| c.clip.runs()).sum(),
            clipped_samples: self.channels.iter().map(|c| c.clip.samples()).sum(),
            limiting,
            word_bits: WORDS[self.word],
            dc: most(&|c| c.sum.abs()) / n,
            bad_samples: self.bad,
        };
        (report, self.loudness)
    }
}

/// An album from its tracks. Loudness is that of the tracks in a row; peaks are the highest of any track; the
/// incident count is the highest of any track, since the rule of ten is per track.
#[derive(Default)]
pub struct Album {
    loudness: Option<Loudness>,
    pub true_peak_db: Option<f64>,
    pub peak_rms_db: Option<f64>,
    pub incidents: u64,
}

impl Album {
    pub fn add(&mut self, report: &Report, loudness: &Loudness) {
        match &mut self.loudness {
            Some(all) => all.merge(loudness),
            none => *none = Some(loudness.clone()),
        }
        let max = |old: Option<f64>, new: f64| Some(old.map_or(new, |o| o.max(new)));
        self.true_peak_db = max(self.true_peak_db, report.true_peak_db);
        self.peak_rms_db = max(self.peak_rms_db, report.peak_rms_db);
        self.incidents = self.incidents.max(report.incidents);
    }

    pub fn integrated_lufs(&self) -> Option<f64> {
        self.loudness.as_ref()?.integrated()
    }

    pub fn range_lu(&self) -> Option<f64> {
        self.loudness.as_ref()?.range()
    }
}
