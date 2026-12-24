// SPDX-License-Identifier: MIT
//! Loudness control: the softer the volume, the more bass and treble the ear needs. A set of shelves (or peaks) whose
//! level, and nothing else, follows the volume setting.

use dsp_api::Process;
use crate::biquad::{tidy, Biquad, TIDY_EVERY};
use crate::section::{Curve, Kind, Section, Shape, Width, peak_gain_db};
use crate::{clean, ease, err, Result};

pub const MOST: usize = 4;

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
        // Gain and volume both run in straight lines, so the two ends decide.
        // SOURCE: own | docs/dsp/tone-notes.md "Loudness"
        let full = peak_gain_db(&self.sections);
        if self.to_db > 0.0 || self.from_db + full > 1e-6 {
            return err(format!("loudness: at a volume of {} dB the boost of {full:.1} dB would go over full scale; lower `from`, or the gains, and keep `to` at 0 dB or less", self.from_db));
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

fn scaled(s: &Section, part: f64) -> Section {
    let mut s = *s;
    if let Shape::Standard { gain_db, .. } = &mut s.shape {
        *gain_db *= part;
    }
    s
}

type Bank = [(Biquad, [f64; 2]); 2 * MOST];

/// One channel. A new volume is taken up by a cross-fade between two sets of filters, the new one starting from the
/// state of the old one; further changes wait until the fade is over.
// SOURCE: common | cross-fade between two filters
// SOURCE: own | starting from the old state, tests/headphone.rs `loudness_moves_without_clicks`, docs/dsp/tone-notes.md "Loudness"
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
        if part == 0.0 { f64::INFINITY } else { self.spec.to_db - part * (self.spec.to_db - self.spec.from_db) }
    }

    fn bank(&self, part: f64) -> Bank {
        let mut bank = [(Biquad::IDENTITY, [0.0; 2]); 2 * MOST];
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
        self.next = self.bank(self.part);
        for (new, old) in self.next.iter_mut().zip(&self.now) {
            new.1 = old.1;
        }
        self.at = Some(0);
    }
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
                    *x += (*y - *x) * ease((at + i + 1) as f64 / self.fade as f64);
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
