// SPDX-License-Identifier: MIT
//! Pink noise in place of the music, to set the levels of loudspeakers by ear or with a sound level meter.
//!
//! It is made behind the volume control, which cannot turn it down: so its level must be given, and it comes up slowly.

use crate::biquad::Cascade;
use crate::section::{BUTTERWORTH_Q, Curve, Kind, Section, Shape, Width};
use crate::{Result, ease, err, from_db};
use dsp_api::Process;
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TestTone {
    /// Level as a mean over time (rms), dB re full scale.
    pub level_db: f64,
    /// Seconds for each output in turn; without, all outputs sound at once, with the same noise.
    pub each: Option<f64>,
}

/// The loudest that is let through. Peaks of the noise are 12 to 14 dB higher.
// SOURCE: own | docs/dsp/tone-notes.md "The test tone"
pub const LOUDEST_DB: f64 = -20.0;

impl TestTone {
    pub fn check(&self) -> Result<()> {
        if !(-120.0..=LOUDEST_DB).contains(&self.level_db) {
            return err(format!("the test tone can have a level of -120 to {LOUDEST_DB} dB; the volume control does not turn it down"));
        }
        if self.each.is_some_and(|t| !(0.1..=60.0).contains(&t)) {
            return err("each output can sound for 0.1 to 60 s");
        }
        Ok(())
    }
}

/// White noise to pink, 3 dB per octave down, and the band of 20 Hz to 20 kHz cut out.
// SOURCE: common | -3 dB per octave by real poles and zeros taking turns at even distances on the log frequency axis
// SOURCE: own | ten pairs from 2 Hz to 200 kHz, 0.02 dB from the straight line: design/testtone_study.py, docs/dsp/tone-notes.md "The test tone"
fn colour() -> Vec<Section> {
    const PAIRS: i32 = 10;
    let hz = |i: f64| 2.0 * 1e5f64.powf(i / PAIRS as f64);
    let quadratic = |a: f64, b: f64, unit: f64| [unit * unit / (a * b), unit / a + unit / b, 1.0];
    let pair = |i: i32| {
        let (at, unit) = (i as f64, hz(i as f64));
        Section { shape: Shape::Analog { num: quadratic(hz(at + 0.75), hz(at + 1.75), unit), den: quadratic(hz(at + 0.25), hz(at + 1.25), unit), hz: unit }, keep_phase: false }
    };
    let edge = |kind, hz| Section::new(kind, hz, Width::Q(BUTTERWORTH_Q), 0.0).expect("valid constants");
    (0..PAIRS).step_by(2).map(pair).chain([edge(Kind::HighPass, 20.0), edge(Kind::LowPass, 20_000.0)]).collect()
}

/// The noise of one output.
pub(crate) struct Source {
    white: u64,
    gain: f64,
    colour: Cascade,
    at: u64,
    /// Samples of a turn, this output, all outputs.
    turn: Option<(u64, u64, u64)>,
    fade: u64,
}

const SEED: u64 = 0x9E37_79B9_7F4A_7C15;

impl Source {
    pub(crate) fn new(tone: &TestTone, rate: u32, output: usize, outputs: usize) -> Result<Source> {
        tone.check()?;
        let sections = colour().iter().map(|s| s.design(rate as f64, Curve::Analog)).collect::<Result<Vec<_>>>()?;
        let colour = Cascade::new(sections.into_iter().flatten());
        // SOURCE: common | power behind a filter: the mean of |H|^2 over the band; even noise between -1 and 1 has a power of 1/3
        const POINTS: usize = 1 << 14;
        let half = 0.5 * rate as f64;
        let edge = |i: usize| (half + 1.0).powf(i as f64 / POINTS as f64) - 1.0;
        let power = (0..POINTS).map(|i| (edge(i + 1) - edge(i)) / half * colour.response(TAU * 0.5 * (edge(i) + edge(i + 1)) / rate as f64).norm_sqr()).sum::<f64>() / 3.0;
        Ok(Source {
            white: SEED,
            gain: from_db(tone.level_db) / power.sqrt(),
            colour,
            at: 0,
            turn: tone.each.map(|t| ((t * rate as f64) as u64, output as u64, outputs as u64)),
            fade: (rate as u64 / 100).max(1),
        })
    }

    pub(crate) fn fill(&mut self, block: &mut [f64]) {
        for x in block.iter_mut() {
            // SOURCE: public | xorshift64: G. Marsaglia, "Xorshift RNGs", Journal of Statistical Software 8(14), 2003, section 3
            self.white ^= self.white << 13;
            self.white ^= self.white >> 7;
            self.white ^= self.white << 17;
            *x = ((self.white >> 11) as f64 / (1u64 << 52) as f64 - 1.0) * self.gain;
        }
        self.colour.process(block);
        for x in block {
            // Comes up over a second; each turn begins and ends with a fade of 10 ms.
            let mut open = ease((self.at as f64 / (100 * self.fade) as f64).min(1.0));
            if let Some((len, own, all)) = self.turn {
                let (turn, at) = (self.at / len % all, self.at % len);
                open *= if turn == own { ease((at.min(len - 1 - at) as f64 / self.fade as f64).min(1.0)) } else { 0.0 };
            }
            *x *= open;
            self.at += 1;
        }
    }

    pub(crate) fn reset(&mut self) {
        (self.white, self.at) = (SEED, 0);
        self.colour.reset();
    }
}
