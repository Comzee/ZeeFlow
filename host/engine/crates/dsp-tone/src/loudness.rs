// SPDX-License-Identifier: MIT
//! Loudness control: the softer the volume, the more bass and treble the ear needs. A set of shelves (or peaks) whose
//! level, and nothing else, follows the volume setting.

use dsp_api::Process;
use crate::biquad::{tidy, Biquad, TIDY_EVERY};
use crate::section::{Curve, Kind, Section, Shape, Width, peak_gain_db};
use crate::{clean, err, Result};

pub const MOST: usize = 4;
/// Volumes looked at between `from` and `to`.
// SOURCE: own | less than 0.01 dB is missed between two of them: tests/headphone.rs `a_boost_never_passes_what_the_volume_takes_away`
const STEPS: usize = 40;

#[derive(Clone, Debug, PartialEq)]
pub struct LoudnessSpec {
    /// At this volume (dB) and below, the sections have their full gain.
    pub from_db: f64,
    /// At this volume and above, they do nothing.
    pub to_db: f64,
    /// At most four sections with a gain.
    pub sections: Vec<Section>,
}

impl Default for LoudnessSpec {
    /// Follows the equal-loudness contours within 0.3 dB rms per 10 dB of volume, from 20 Hz to 12.5 kHz.
    // SOURCE: public | ISO 226:2003 contours by way of iso226.m, IoSR Matlab Toolbox, Univ. of Surrey, 2016, MIT,
    // https://github.com/IoSR-Surrey/MatlabToolbox
    // SOURCE: own | the shelves fitted to them, reference 80 phon: design/loudness_fit.py, docs/dsp/tone-notes.md "Loudness"
    fn default() -> Self {
        let shelf = |kind, hz, q, g| Section::new(kind, hz, Width::Q(q), g).expect("valid constants");
        LoudnessSpec { from_db: -50.0, to_db: -10.0, sections: vec![shelf(Kind::LowShelf, 110.0, 0.4, 22.0), shelf(Kind::HighShelf, 10_000.0, 0.7, 6.0)] }
    }
}

impl LoudnessSpec {
    pub fn check(&self) -> Result<()> {
        let gainful = |s: &Section| matches!(s.shape, Shape::Standard { kind: Kind::LowShelf | Kind::HighShelf | Kind::Peak, .. });
        if self.sections.is_empty() || self.sections.len() > MOST || !self.sections.iter().all(gainful) {
            return err("loudness takes one to four sections of the kinds lshelf, hshelf and peak");
        }
        if !(self.from_db < self.to_db && self.from_db.is_finite() && self.to_db.is_finite()) {
            return err("loudness: `from` (full effect) must be a lower volume than `to` (no effect)");
        }
        // The sections' gains follow the volume in straight lines, but the peak of all of them together does not.
        // SOURCE: own | looking at the two ends alone let setups through that pass full scale by up to 5.4 dB in between: docs/dsp/tone-notes.md "Loudness"
        for i in 0..=STEPS {
            let volume = self.from_db + (self.to_db - self.from_db) * i as f64 / STEPS as f64;
            let boost = peak_gain_db(&self.at(volume).collect::<Vec<_>>());
            if volume + boost > 1e-6 {
                return err(format!("loudness: at a volume of {volume:.1} dB the boost of {boost:.1} dB would go over full scale; lower `from`, or the gains, and keep `to` at 0 dB or less"));
            }
        }
        Ok(())
    }
    /// Part of the full gain, in dB, at a volume setting.
    // SOURCE: own | straight line in dB: the contours differ in proportion to the level, design/loudness_fit.py, docs/dsp/tone-notes.md "Loudness"
    pub fn part(&self, volume_db: f64) -> f64 {
        ((self.to_db - volume_db) / (self.to_db - self.from_db)).clamp(0.0, 1.0)
    }
    /// The sections as they are at a volume setting.
    pub fn at(&self, volume_db: f64) -> impl Iterator<Item = Section> + '_ {
        let part = self.part(volume_db);
        self.sections.iter().map(move |s| scaled(s, part))
    }
}

/// The section with part of its gain in dB. A shelf that was given a slope keeps the slope, one that was given a Q keeps the Q.
// SOURCE: public | only the level of the shelves follows the volume, not their steepness: J. Laako,
// https://community.roonlabs.com/t/167036/5, 2021-07-31
fn scaled(s: &Section, part: f64) -> Section {
    match s.shape {
        Shape::Standard { kind, hz, gain_db, width, .. } => Section::new(kind, hz, width, gain_db * part).unwrap_or(*s),
        _ => *s,
    }
}

type Bank = [(Biquad, [f64; 2]); 2 * MOST];

/// One channel. A new volume is taken up by a cross-fade between two sets of filters, the new one starting at rest;
/// further changes wait until the fade is over.
// SOURCE: common | cross-fade between two filters
// SOURCE: own | starting at rest, tests/headphone.rs `loudness_moves_without_clicks`, docs/dsp/tone-notes.md "Loudness"
pub struct Loudness {
    spec: LoudnessSpec,
    rate: f64,
    now: Bank,
    next: Bank,
    part: f64,
    last: f64, // the part before the fade that runs
    wanted: f64,
    fade: usize,
    at: Option<usize>, // position in the running fade
    count: usize,
}

impl Loudness {
    pub fn new(spec: LoudnessSpec, rate: u32, volume_db: f64) -> Result<Loudness> {
        spec.check()?;
        for s in &spec.sections {
            s.design(rate as f64, Curve::Analog)?;
        }
        let part = spec.part(volume_db);
        let mut l = Loudness {
            rate: rate as f64,
            now: [(Biquad::IDENTITY, [0.0; 2]); 2 * MOST],
            next: [(Biquad::IDENTITY, [0.0; 2]); 2 * MOST],
            part,
            last: part,
            wanted: part,
            // SOURCE: own | 50 ms, longer than the shelves' own response; docs/dsp/tone-notes.md "Loudness"
            fade: (rate as usize / 20).max(1),
            at: None,
            count: 0,
            spec,
        };
        l.now = l.bank(part);
        Ok(l)
    }

    /// May be called between blocks of a running stream.
    pub fn set_volume(&mut self, volume_db: f64) {
        if volume_db.is_finite() {
            self.wanted = self.spec.part(volume_db);
        }
    }

    /// The highest volume that is safe with what plays now. **Whoever turns the volume up must not go beyond this**, block
    /// by block: the boost of a low volume needs 50 to 100 ms to leave, and a volume that jumps ahead of it sends the boosted
    /// bass out at full level.
    // SOURCE: own | docs/dsp/tone-notes.md "Loudness"
    pub fn safe_volume_db(&self) -> f64 {
        // While a fade runs, the larger of both ends of it counts.
        let part = if self.at.is_some() { self.part.max(self.last) } else { self.part };
        // A change that waits can begin within the next block.
        let part = part.max(self.wanted);
        if part == 0.0 { f64::INFINITY } else { self.spec.to_db - part * (self.spec.to_db - self.spec.from_db) }
    }

    fn bank(&self, part: f64) -> Bank {
        let mut bank = [(Biquad::IDENTITY, [0.0; 2]); 2 * MOST];
        if part == 0.0 {
            return bank; // no boost: a plain wire
        }
        for (slot, s) in bank.chunks_exact_mut(2).zip(&self.spec.sections) {
            if let Ok([core, rest]) = scaled(s, part).design(self.rate, Curve::Analog) {
                (slot[0].0, slot[1].0) = (core, rest);
            }
        }
        bank
    }

    fn start_fade(&mut self) {
        self.last = self.part;
        self.part = self.wanted;
        // At rest: the state of a narrow, strongly boosted band would ring on in the new filters, over full scale.
        // SOURCE: own | docs/dsp/tone-notes.md "Loudness"
        self.next = self.bank(self.part);
        self.at = Some(0);
    }
}

/// A fade from 0 to 1 whose first four derivatives vanish at both ends: it hides the start of filters at rest.
// SOURCE: own | the integral of t^4 (1 - t)^4, scaled to 1: docs/dsp/tone-notes.md "Loudness"
fn fade_weight(t: f64) -> f64 {
    let x = t.min(1.0 - t);
    let y = x.powi(5) * (126.0 + x * (-420.0 + x * (540.0 + x * (-315.0 + x * 70.0))));
    if t < 0.5 { y } else { 1.0 - y }
}

fn run(bank: &mut Bank, block: &mut [f64], end: bool) {
    for (section, state) in bank {
        if *section != Biquad::IDENTITY {
            section.run(state, block);
            if end {
                tidy(state);
            }
        }
    }
}

impl Process for Loudness {
    fn process(&mut self, block: &mut [f64]) {
        let mut rest = block;
        while !rest.is_empty() {
            if self.at.is_none() && self.wanted != self.part {
                self.start_fade();
            }
            let mut n = rest.len().min(TIDY_EVERY - self.count);
            if let Some(at) = self.at {
                n = n.min(self.fade - at);
            }
            let (head, tail) = rest.split_at_mut(n);
            head.iter_mut().for_each(|x| *x = clean(*x));
            self.count = (self.count + n) % TIDY_EVERY;
            let end = self.count == 0;
            if let Some(at) = self.at {
                let mut new = [0.0; TIDY_EVERY];
                let new = &mut new[..n];
                new.copy_from_slice(head);
                run(&mut self.next, new, end);
                run(&mut self.now, head, end);
                for (i, (x, y)) in head.iter_mut().zip(new).enumerate() {
                    *x += (*y - *x) * fade_weight((at + i + 1) as f64 / self.fade as f64);
                }
                self.at = Some(at + n);
                if at + n == self.fade {
                    self.now = self.next;
                    self.at = None;
                }
            } else {
                run(&mut self.now, head, end);
            }
            rest = tail;
        }
    }
    fn reset(&mut self) {
        self.at = None;
        self.part = self.wanted;
        self.now = self.bank(self.part);
        self.count = 0;
    }
}
